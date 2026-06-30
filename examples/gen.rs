// Generates a small set of test images for smoke-testing imgimg.
// Usage: cargo run --example gen -- <dir>
use image::{ImageBuffer, Rgb, RgbImage};

fn gradient(w: u32, h: u32) -> RgbImage {
    ImageBuffer::from_fn(w, h, |x, y| {
        Rgb([(x * 255 / w) as u8, (y * 255 / h) as u8, 128])
    })
}

fn checker(w: u32, h: u32) -> RgbImage {
    ImageBuffer::from_fn(w, h, |x, y| {
        if (x / 20 + y / 20) % 2 == 0 {
            Rgb([20, 40, 200])
        } else {
            Rgb([230, 230, 230])
        }
    })
}

fn rings(w: u32, h: u32) -> RgbImage {
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    ImageBuffer::from_fn(w, h, |x, y| {
        let d = ((x as f32 - cx).powi(2) + (y as f32 - cy).powi(2)).sqrt();
        let v = ((d / 8.0).sin() * 127.0 + 128.0) as u8;
        Rgb([v, 200, v / 2])
    })
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage: gen <dir>");
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(dir.join("sub")).unwrap();

    let g = gradient(240, 240);

    // Duplicate group: same picture, different formats / sizes / location.
    g.save(dir.join("gradient.png")).unwrap();
    g.save(dir.join("gradient_copy.jpg")).unwrap();
    image::imageops::resize(&g, 120, 120, image::imageops::FilterType::Lanczos3)
        .save(dir.join("sub/gradient_small.png"))
        .unwrap();

    // Distinct images.
    checker(240, 240).save(dir.join("checker.png")).unwrap();
    rings(240, 240).save(dir.join("rings.png")).unwrap();

    println!("wrote test images to {}", dir.display());
}
