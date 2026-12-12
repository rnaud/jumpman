//! Small original, palette-limited tiles for the city's procedural geometry.
//! Each is built once per scene, shared by every instance, and filtered down to 1x1.
use super::Mat;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::Image;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

const SIZE: usize = 64;
type Rgb = [u8; 3];

fn grain(x: i32, y: i32) -> i32 {
    let n = (x as u32).wrapping_mul(0x92d68ca3) ^ (y as u32).wrapping_mul(0x9e3779b9);
    ((n ^ (n >> 14)).wrapping_mul(0x85ebca6b) >> 28) as i32 - 8
}

// Four 64x16 shopfronts in a single tile. A five-row pixel alphabet stays legible at street scale.
fn shop_sign(x: i32, y: i32) -> Rgb {
    let row = y / 16;
    let word = ["CAFE", "HOTEL", "MARKET", "ARCADE"][row as usize];
    let start = 32 - (word.len() as i32 * 8 - 2) / 2;
    let u = (x - start).div_euclid(2);
    let v = (y % 16 - 3).div_euclid(2);
    let mut ink = false;
    if u >= 0 && u % 4 < 3 && (0..5).contains(&v) {
        if let Some(&letter) = word.as_bytes().get((u / 4) as usize) {
            let mask = match letter {
                b'A' => [2, 5, 7, 5, 5],
                b'C' => [7, 4, 4, 4, 7],
                b'D' => [6, 5, 5, 5, 6],
                b'E' => [7, 4, 7, 4, 7],
                b'F' => [7, 4, 7, 4, 4],
                b'H' => [5, 5, 7, 5, 5],
                b'K' => [5, 5, 6, 5, 5],
                b'L' => [4, 4, 4, 4, 7],
                b'M' => [5, 7, 7, 5, 5],
                b'O' => [7, 5, 5, 5, 7],
                b'R' => [6, 5, 6, 5, 5],
                b'T' => [7, 2, 2, 2, 2],
                _ => [0; 5],
            };
            ink = mask[v as usize] & (4 >> (u % 4)) != 0;
        }
    }
    if ink || ((x - 4).abs().min((x - 59).abs()) + (y % 16 - 8).abs() <= 2) {
        [34, 30, 56]
    } else if y % 16 == 0 || y % 16 == 15 {
        [143, 140, 155]
    } else {
        [255, 247, 228]
    }
}

fn pixel(mat: Mat, x: i32, y: i32) -> Rgb {
    let edge = |x: i32, y: i32, w: i32, h: i32| x.min(w - 1 - x).min(y).min(h - 1 - y);
    let grit = grain(x, y);
    let patch = grain(x / 4, y / 4);
    let gray = |v: i32| [v.clamp(0, 255) as u8; 3];
    let depth = edge(x, y, 64, 64);
    match mat {
        Mat::Sign => shop_sign(x, y),
        Mat::Pane => {
            // Skyline, diagonal glints and a dark sill, drawn into one pane.
            let roof = 32 + grain(x / 9, 4);
            let shine = match x * 2 + y {
                48..=53 | 128..=130 => 42,
                58..=75 => 67,
                _ => 0,
            };
            let tone = if y > roof { 99 + y / 2 } else { 214 - y * 2 };
            let v = (tone + shine + grit / 2).clamp(0, 255) as u8;
            match depth {
                0..=2 => [46, 52, 68],
                3..=4 => [164, 177, 189],
                _ if (30..=32).contains(&x) || (16..=18).contains(&y) => [70, 83, 92],
                _ => [v.saturating_sub(26), v, v.saturating_add(21)],
            }
        }
        Mat::Door => {
            // Inset wood panels, little brass latch and knob.
            if (x - 53).pow(2) + (y - 33).pow(2) <= 8 {
                return [255, 202, 80];
            }
            if (49..=56).contains(&x) && (29..=39).contains(&y) {
                return [79, 46, 34];
            }
            let panel = edge(x % 32, y % 32, 32, 32);
            let shade = match panel {
                4 => -52,
                5 => 32,
                6..=16 => -20,
                _ => 0,
            };
            let wood = if depth < 3 {
                84
            } else {
                168 + shade + grain(x, 2) * 2 + grain(x, y / 10)
            };
            [wood as u8, (wood * 2 / 3) as u8, (wood * 2 / 5) as u8]
        }
        Mat::Shutter => gray(if depth < 3 {
            84
        } else {
            match y % 6 {
                0 => 104,
                1 => 255,
                _ => 195 + grit,
            }
        }),
        Mat::Tread => {
            let (a, b) = (x % 8, y % 8);
            let k = if (x / 8 + y / 8) % 2 == 0 {
                a + b
            } else {
                a + 7 - b
            };
            gray(if depth < 1 {
                107
            } else if depth == 1 {
                246
            } else if (2..6).contains(&a) && (2..6).contains(&b) {
                match k {
                    6 | 7 => 255,
                    8 | 9 => 134,
                    _ => 210,
                }
            } else {
                211 + grit * 2
            })
        }
        Mat::Canvas => {
            let band = match x % 16 {
                0..=1 => -28,
                2..=4 => 20,
                5..=9 => 10,
                _ => 0,
            };
            gray(222 + band + grit + if y % 16 == 0 { -16 } else { 0 })
        }
        Mat::Plaster => {
            // Sun-bleached limewash with a few exposed courses of brick.
            let chip = (x - 20).pow(2) + 3 * (y - 38).pow(2) < 46 + 4 * grit
                || (x - 48).pow(2) + 2 * (y - 11).pow(2) < 24 + grit * 2;
            if chip {
                if y % 5 == 0 || (x + 6 * (y / 5)) % 13 == 0 {
                    [147, 111, 88]
                } else {
                    [194, 143, 105]
                }
            } else {
                let c = (226 + patch + grit * 2 + grain(x / 2, y / 2)).clamp(0, 255) as u8;
                [c, c - 14, c - 41]
            }
        }
        Mat::Walk | Mat::RoofFlat => {
            let e = edge(x % 32, y % 32, 32, 32);
            let v = match e {
                0 => 87,
                1 if x % 32 == 1 || y % 32 == 1 => 177,
                _ => 139 + grain(x / 32, y / 32) + grit + patch / 2,
            };
            gray(v)
        }
        Mat::Paint => gray(239 + grit + patch / 2 + grain(x / 8, y / 8)),
        // Fallback patterns modulate the material's own tint if the import lacks a tile.
        Mat::Wood | Mat::Planks | Mat::Siding => gray(if y % 16 == 0 {
            129
        } else {
            221 + grain(x / 12, y) * 3
        }),
        Mat::Glass | Mat::Panel | Mat::WinBrick => pixel(Mat::Pane, x, y),
        Mat::StoneBrick
        | Mat::WhiteBrick
        | Mat::RedBrick
        | Mat::Sandstone
        | Mat::Quay
        | Mat::Roof => {
            let u = (x + 16 * (y / 16)) % 32;
            gray(if u < 2 || y % 16 < 2 {
                129
            } else {
                219 + grain((x + 16 * (y / 16)) / 32, y / 16) * 2 + grit * 2
            })
        }
        _ => gray(229 + grit * 2 + patch + grain(x / 2, y / 2)),
    }
}

pub(super) fn tile(mat: Mat) -> Image {
    let mut data = Vec::with_capacity(SIZE * SIZE * 6);
    for y in 0..SIZE {
        for x in 0..SIZE {
            data.extend(pixel(mat, x as i32, y as i32));
            data.push(255);
        }
    }
    // Mip levels are packed largest first. Average in linear light to preserve highlights.
    let mut offset = 0;
    let mut side = SIZE;
    while side > 1 {
        let pitch = side * 4;
        for y in (0..side).step_by(2) {
            for x in (0..side).step_by(2) {
                for c in 0..3 {
                    let i = offset + y * pitch + x * 4 + c;
                    let mean = [i, i + 4, i + pitch, i + pitch + 4]
                        .map(|j| f32::from(data[j]).powi(2))
                        .iter()
                        .sum::<f32>()
                        * 0.25;
                    data.push(mean.sqrt().round() as u8);
                }
                data.push(255);
            }
        }
        offset += side * pitch;
        side /= 2;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: SIZE as u32,
            height: SIZE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = SIZE.ilog2() + 1;
    image.data = Some(data);
    let address = if mat.fitted() {
        ImageAddressMode::ClampToEdge
    } else {
        ImageAddressMode::Repeat
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        anisotropy_clamp: 4,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::experiments::courier_city_view::MATS;
    #[test]
    fn every_surface_has_patterned_fallback_and_complete_mip_chain() {
        for m in MATS {
            if matches!(m, Mat::Glow | Mat::Mark | Mat::Sign) {
                continue;
            }
            let img = tile(m);
            let data = img.data.unwrap();
            let texels: usize = (0..img.texture_descriptor.mip_level_count)
                .map(|i| (SIZE >> i).pow(2))
                .sum();
            assert_eq!(data.len(), texels * 4);
            let mut colors = std::collections::HashSet::new();
            for p in data[..SIZE * SIZE * 4].chunks_exact(4) {
                assert_eq!(p[3], 255);
                colors.insert(p);
            }
            assert!(colors.len() > 12, "{m:?} has only {} colors", colors.len());
        }
    }
}
