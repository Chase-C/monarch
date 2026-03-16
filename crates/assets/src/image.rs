//! CPU-side image data.

use std::borrow::Cow;

/// Pixel format of a raw image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    R8,
    R8G8,
    R8G8B8,
    R8G8B8A8,
}

impl PixelFormat {
    /// Bytes per pixel for this format.
    pub fn bytes_per_pixel(self) -> usize {
        match self {
            PixelFormat::R8 => 1,
            PixelFormat::R8G8 => 2,
            PixelFormat::R8G8B8 => 3,
            PixelFormat::R8G8B8A8 => 4,
        }
    }
}

/// Raw image data on the CPU. Not yet uploaded to GPU.
#[derive(Debug, Clone)]
pub struct RawImage {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
}

impl RawImage {
    /// Convert to RGBA8, expanding channels as needed.
    /// Returns `Cow` — avoids copy when already RGBA8.
    pub fn to_rgba8(&self) -> Cow<'_, [u8]> {
        match self.format {
            PixelFormat::R8G8B8A8 => Cow::Borrowed(&self.pixels),
            PixelFormat::R8G8B8 => {
                let rgba: Vec<u8> = self
                    .pixels
                    .chunks(3)
                    .flat_map(|rgb| [rgb[0], rgb[1], rgb[2], 255])
                    .collect();
                Cow::Owned(rgba)
            }
            PixelFormat::R8 => {
                let rgba: Vec<u8> = self
                    .pixels
                    .iter()
                    .flat_map(|&l| [l, l, l, 255])
                    .collect();
                Cow::Owned(rgba)
            }
            PixelFormat::R8G8 => {
                let rgba: Vec<u8> = self
                    .pixels
                    .chunks(2)
                    .flat_map(|la| [la[0], la[0], la[0], la[1]])
                    .collect();
                Cow::Owned(rgba)
            }
        }
    }
}
