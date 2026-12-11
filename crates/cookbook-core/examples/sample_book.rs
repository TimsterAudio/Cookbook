//! Write the sample cookbook to a file, with made-up pictures drawn for a
//! few recipes, to try Cookbook with: `cargo run -p cookbook-core --example
//! sample_book -- Sample.cookbook`.

use std::io::Cursor;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("give a file name, such as Sample.cookbook");
    let path = std::path::PathBuf::from(path);
    let mut book = cookbook_core::sample::book(jiff::Zoned::now().date());
    let all = book.summaries().unwrap();
    let colours = [
        (214, 160, 70),
        (196, 92, 52),
        (120, 150, 80),
        (230, 190, 120),
    ];
    for (n, s) in all.iter().take(4).enumerate() {
        let (r, g, b) = colours[n];
        // A plate on a table: a disc on a plain background.
        let img = image::RgbImage::from_fn(1200, 900, |x, y| {
            let dx = x as f32 - 600.0;
            let dy = y as f32 - 450.0;
            let d = (dx * dx + dy * dy).sqrt();
            if d < 300.0 {
                let shade = 1.0 - d / 900.0;
                image::Rgb([
                    (r as f32 * shade) as u8,
                    (g as f32 * shade) as u8,
                    (b as f32 * shade) as u8,
                ])
            } else if d < 360.0 {
                image::Rgb([245, 242, 235])
            } else {
                let grain = ((x / 40 + y / 40) % 2) as u8 * 8;
                image::Rgb([120 + grain, 86 + grain, 60 + grain])
            }
        });
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        let pic = cookbook_core::picture::prepare(&bytes).unwrap();
        book.add_picture(s.id, &pic).unwrap();
    }
    book.save_as(&path).unwrap();
    println!("Wrote {}", path.display());
}
