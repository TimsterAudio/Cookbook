//! Pictures of recipes: photos of the dish, or of the original handwritten
//! card. A picture is turned the right way up, made no bigger than it needs
//! to be on screen or paper, and kept as a JPEG with a small copy for the
//! list, so a cookbook of hundreds of photos stays a sensible size.

use std::io::Cursor;

use image::{
    codecs::jpeg::JpegEncoder, imageops::FilterType, DynamicImage, ImageDecoder, ImageReader,
};

use crate::error::{Error, Result};

/// The longest side of a kept picture, in pixels.
pub const FULL: u32 = 1600;
/// The longest side of the small copy shown in the list.
pub const THUMB: u32 = 360;

/// The kinds of file that can be added, by extension.
pub const EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

pub struct Prepared {
    pub image: Vec<u8>,
    pub thumb: Vec<u8>,
}

/// Read a picture file's bytes and make the copies to keep.
pub fn prepare(bytes: &[u8]) -> Result<Prepared> {
    let img = read(bytes)?;
    Ok(Prepared {
        image: jpeg(&shrink(&img, FULL), 85)?,
        thumb: jpeg(&shrink(&img, THUMB), 80)?,
    })
}

fn read(bytes: &[u8]) -> Result<DynamicImage> {
    let bad = |e: image::ImageError| Error::Picture(e.to_string());
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| Error::Picture(e.to_string()))?
        .into_decoder()
        .map_err(bad)?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder).map_err(bad)?;
    img.apply_orientation(orientation);
    Ok(img)
}

fn shrink(img: &DynamicImage, max: u32) -> DynamicImage {
    if img.width() <= max && img.height() <= max {
        img.clone()
    } else {
        img.resize(max, max, FilterType::Triangle)
    }
}

fn jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let rgb = img.to_rgb8();
    JpegEncoder::new_with_quality(&mut out, quality)
        .encode_image(&rgb)
        .map_err(|e| Error::Picture(e.to_string()))?;
    Ok(out)
}

/// A kept picture as RGBA pixels, to show: width, height and the pixels.
pub fn pixels(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(bytes).map_err(|e| Error::Picture(e.to_string()))?;
    let rgba = img.to_rgba8();
    Ok((rgba.width(), rgba.height(), rgba.into_raw()))
}

/// Is this file one that can be added as a picture?
pub fn is_picture(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbaImage::from_fn(w, h, |x, y| {
            image::Rgba([(x % 255) as u8, (y % 255) as u8, 90, 255])
        });
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn big_pictures_are_made_smaller() {
        let p = prepare(&png(2400, 1200)).unwrap();
        let (w, h, _) = pixels(&p.image).unwrap();
        assert_eq!((w, h), (1600, 800));
        let (w, h, _) = pixels(&p.thumb).unwrap();
        assert_eq!((w, h), (360, 180));
        assert_eq!(&p.image[..2], &[0xFF, 0xD8], "kept as JPEG");
    }

    #[test]
    fn small_pictures_stay_their_size() {
        let p = prepare(&png(300, 200)).unwrap();
        assert_eq!(pixels(&p.image).unwrap().0, 300);
    }

    #[test]
    fn not_a_picture() {
        assert!(prepare(b"just some text").is_err());
        assert!(is_picture(std::path::Path::new("Card.JPG")));
        assert!(!is_picture(std::path::Path::new("notes.txt")));
    }
}
