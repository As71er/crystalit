use image::ImageReader;
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;
use std::str::FromStr;
use std::time::UNIX_EPOCH;
use thiserror::Error;
use xxhash_rust::xxh3::xxh3_128;

#[derive(Debug, Error)]
pub enum ImageMetadataError {
    #[error("failed to read file")]
    Io(#[from] std::io::Error),
    #[error("failed to decode image")]
    Image(#[from] image::ImageError),
}

// Even though image crate already has a ImageExtension version
// this is just a non-dependecy way to manage from an external interface
#[derive(Debug, Serialize, Deserialize, Eq, PartialEq, Default)]
pub enum ImageExtension {
    Jpg,
    #[default]
    Png,
    Bmp,
    Webp,
}

impl ImageExtension {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Jpg => "jpg",
            Self::Png => "png",
            Self::Bmp => "bmp",
            Self::Webp => "webp",
        }
    }
}

impl Display for ImageExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ImageExtension {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            s if s.eq_ignore_ascii_case("jpg") || s.eq_ignore_ascii_case("jpeg") => Ok(Self::Jpg),
            s if s.eq_ignore_ascii_case("png") => Ok(Self::Png),
            s if s.eq_ignore_ascii_case("bmp") => Ok(Self::Bmp),
            s if s.eq_ignore_ascii_case("webp") => Ok(Self::Webp),
            _ => Err(()),
        }
    }
}

pub struct ImageMetadata {
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub created_at: i64, // fallback to modified
    pub content_hash: Vec<u8>,
}

impl ImageMetadata {
    pub fn extract_metadata<P: AsRef<Path>>(path: P) -> Result<Self, ImageMetadataError> {
        let fs_meta = std::fs::metadata(path.as_ref())?;
        let file_size = fs_meta.len(); // bytes
        let created_at = fs_meta
            .created()
            .or_else(|_| fs_meta.modified())?
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        let mut file = BufReader::new(File::open(path)?);
        let mut buf = Vec::with_capacity(file_size as usize);
        file.read_to_end(&mut buf)?;

        let reader = ImageReader::new(std::io::Cursor::new(&buf)).with_guessed_format()?;
        let format = reader
            .format()
            .and_then(|f| f.extensions_str().first())
            .map(|&ext| ext) // dereference
            .unwrap_or("unknown")
            .to_string();
        let (width, height) = reader.into_dimensions()?;

        let content_hash = Self::hash_content(&buf);

        Ok(Self {
            format,
            width,
            height,
            file_size,
            created_at,
            content_hash,
        })
    }

    pub fn hash_content(buf: &Vec<u8>) -> Vec<u8> {
        xxh3_128(&buf).to_le_bytes().to_vec()
    }
}
