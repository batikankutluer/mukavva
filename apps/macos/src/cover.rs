//! The cover image of a document. It is kept inside the document's metadata,
//! like the images in the text, so that backups are complete.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::io::Cursor;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder as _, ImageFormat, ImageReader};

use crate::document::Meta;

const KEY: &str = "cover";
/// Every version keeps the cover, so it must stay small.
const MAX_WIDTH: u32 = 1600;
const QUALITY: u8 = 82;
/// In pixels, enough for the sharpest screens.
const THUMBNAIL_SIZE: u32 = 120;
const CARD_SIZE: (u32, u32) = (840, 420);

pub fn cover_of(meta: &Meta) -> Option<&str> {
    meta.get(KEY)?.as_str()
}

pub fn set_cover(meta: &mut Meta, cover: Option<String>) {
    match cover {
        Some(cover) => meta.insert(KEY.into(), cover.into()),
        None => meta.shift_remove(KEY),
    };
}

/// The file for the small picture of `cover` in the list.
pub fn thumbnail_path(cover: &str, cache: &Path) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    cover.hash(&mut hasher);
    cache
        .join("thumbnails")
        .join(format!("{:016x}.png", hasher.finish()))
}

/// The file for the wide picture on the home page, next to the small one.
pub fn card_path(thumbnail: &Path) -> PathBuf {
    thumbnail.with_extension("card.png")
}

/// Draws the middle of `cover` as a small square to `path`, and as a wide
/// picture next to it. Takes a while.
pub fn write_thumbnail(cover: &str, path: &Path) -> Result<()> {
    let (_, data) = cover.split_once(";base64,").context("not a data URL")?;
    let image = image::load_from_memory(&STANDARD.decode(data)?)?;
    std::fs::create_dir_all(path.parent().context("no folder")?)?;
    let write = |width, height, path: &Path| -> Result<()> {
        let image = image.resize_to_fill(width, height, FilterType::Triangle);
        // Without its last step an interrupted write leaves no broken picture.
        let part = path.with_extension("part");
        image.to_rgb8().save_with_format(&part, ImageFormat::Png)?;
        Ok(std::fs::rename(part, path)?)
    };
    write(CARD_SIZE.0, CARD_SIZE.1, &card_path(path))?;
    write(THUMBNAIL_SIZE, THUMBNAIL_SIZE, path)
}

/// The cover as a wide banner: the middle of it if it is higher than that.
pub fn banner(cover: &str) -> Option<String> {
    let (_, data) = cover.split_once(";base64,")?;
    let image = image::load_from_memory(&STANDARD.decode(data).ok()?).ok()?;
    let height = image.width() * 2 / 5;
    if image.height() <= height {
        return None;
    }
    let top = (image.height() - height) / 2;
    data_url(&image.crop_imm(0, top, image.width(), height)).ok()
}

/// Reads an image file and returns it as a data URL, scaled down if needed.
pub fn read_image(path: &Path) -> Result<String> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()
        .context("Yalnızca JPEG, PNG ve WebP görselleri kullanılabilir.")?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    if image.width() > MAX_WIDTH {
        image = image.resize(MAX_WIDTH, u32::MAX, FilterType::Triangle);
    }
    data_url(&image)
}

fn data_url(image: &DynamicImage) -> Result<String> {
    let mut bytes = Cursor::new(Vec::new());
    JpegEncoder::new_with_quality(&mut bytes, QUALITY).encode_image(&image.to_rgb8())?;
    Ok(format!(
        "data:image/jpeg;base64,{}",
        STANDARD.encode(bytes.into_inner())
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_large_covers_down() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kapak.png");
        DynamicImage::new_rgba8(3200, 1000).save(&path).unwrap();
        let url = read_image(&path).unwrap();
        let data = url.strip_prefix("data:image/jpeg;base64,").unwrap();
        let image = image::load_from_memory(&STANDARD.decode(data).unwrap()).unwrap();
        assert_eq!((image.width(), image.height()), (1600, 500));
    }

    #[test]
    fn rejects_other_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("yazi.png");
        std::fs::write(&path, "metin").unwrap();
        assert!(read_image(&path).is_err());
    }

    #[test]
    fn removes_the_cover() {
        let mut meta = Meta::new();
        set_cover(&mut meta, Some("data:x".into()));
        assert_eq!(cover_of(&meta), Some("data:x"));
        set_cover(&mut meta, None);
        assert!(meta.is_empty());
    }

    #[test]
    fn covers_get_small_squares_and_wide_banners() {
        let folder = tempfile::tempdir().unwrap();
        let cover = data_url(&DynamicImage::new_rgb8(300, 200)).unwrap();
        let path = thumbnail_path(&cover, folder.path());
        write_thumbnail(&cover, &path).unwrap();
        assert_eq!(image::image_dimensions(&path).unwrap(), (120, 120));
        let card = card_path(&path);
        assert_eq!(image::image_dimensions(card).unwrap(), (840, 420));
        assert!(write_thumbnail("x", &path).is_err());
        assert!(banner(&cover).is_some());
        assert!(banner(&data_url(&DynamicImage::new_rgb8(500, 200)).unwrap()).is_none());
    }
}
