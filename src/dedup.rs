use anyhow::Result;
use image_hasher::ImageHash;

use crate::db::ImageRecord;

/// A set of images judged to be perceptual duplicates of one another.
pub struct DupGroup {
    /// The image we keep (highest resolution, then largest file).
    pub keeper: ImageRecord,
    /// The images that will be moved out.
    pub duplicates: Vec<ImageRecord>,
}

impl DupGroup {
    /// Bytes occupied by the duplicate (non-keeper) files.
    pub fn reclaimable_bytes(&self) -> u64 {
        self.duplicates.iter().map(|r| r.file_size).sum()
    }
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        UnionFind {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, x: usize) -> usize {
        let mut root = x;
        while self.parent[root] != root {
            root = self.parent[root];
        }
        // Path compression.
        let mut cur = x;
        while self.parent[cur] != root {
            let next = self.parent[cur];
            self.parent[cur] = root;
            cur = next;
        }
        root
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[ra] = rb;
        }
    }
}

/// Higher value = better keeper. Prefers more pixels, then larger file.
fn keeper_score(r: &ImageRecord) -> (u64, u64) {
    (r.width as u64 * r.height as u64, r.file_size)
}

/// Group records whose hashes are within `threshold` Hamming distance.
/// Only groups containing more than one image are returned.
pub fn group(records: &[ImageRecord], threshold: u32) -> Result<Vec<DupGroup>> {
    let n = records.len();
    let hashes: Vec<ImageHash> = records
        .iter()
        .map(|r| {
            ImageHash::from_base64(&r.hash)
                .map_err(|e| anyhow::anyhow!("invalid stored hash for {}: {:?}", r.path, e))
        })
        .collect::<Result<_>>()?;

    let mut uf = UnionFind::new(n);
    for i in 0..n {
        for j in (i + 1)..n {
            if hashes[i].dist(&hashes[j]) <= threshold {
                uf.union(i, j);
            }
        }
    }

    // Bucket indices by their union-find root.
    use std::collections::HashMap;
    let mut buckets: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        let root = uf.find(i);
        buckets.entry(root).or_default().push(i);
    }

    let mut groups = Vec::new();
    for (_, mut idxs) in buckets {
        if idxs.len() < 2 {
            continue;
        }
        // Best keeper first.
        idxs.sort_by(|&a, &b| keeper_score(&records[b]).cmp(&keeper_score(&records[a])));
        let keeper = records[idxs[0]].clone();
        let duplicates = idxs[1..].iter().map(|&i| records[i].clone()).collect();
        groups.push(DupGroup { keeper, duplicates });
    }

    // Stable, useful ordering: biggest reclaimable groups first.
    groups.sort_by(|a, b| b.reclaimable_bytes().cmp(&a.reclaimable_bytes()));
    Ok(groups)
}
