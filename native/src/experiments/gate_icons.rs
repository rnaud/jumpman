//! Hold the Gate tower icons: one small pixel picture per tower kind, drawn in code (original project art, 12x12 glyphs in
//! a 16x16 frame tinted with the tower's colour, no image files), so the build bar and the tower card show what a tower
//! looks like and not only a colour swatch. Nearest-sampled, so they stay crisp at any size.
use super::gate_view::TOWER_TINTS;
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

pub const SIZE: usize = 16;
const GLYPH: usize = 12;

/// Bombard (cannon), Slab (stone block), Bloom (biting plant), Eye (sparking orb), Prism (star), Spout (coin fountain).
const GLYPHS: [[&str; GLYPH]; 6] = [
    [
        "............",
        "........kkk.",
        ".......kkkkk",
        "......kkkkkk",
        ".....kkkkkk.",
        "....kkkkkk..",
        "...kkkkkk...",
        "..wkkkkk....",
        ".bbbbbbbb...",
        "bbbbbbbbbb..",
        "bkbb..bbkb..",
        ".kk....kk...",
    ],
    [
        ".gggggggggg.",
        "gggggggggggg",
        "gg.gggggg.gg",
        "ggwwkggkwwgg",
        "ggwkkggkkwgg",
        "gggggggggggg",
        "ggkkkkkkkkgg",
        "ggkwkwkwkwgg",
        "ggkkkkkkkkgg",
        "gggggggggggg",
        "gg.gggggg.gg",
        ".gggggggggg.",
    ],
    [
        "...rrrrrr...",
        "..rrwrrrwr..",
        ".rrrrrrrrrr.",
        ".rwwwwwwwwr.",
        "..w.w.w.w...",
        ".rwwwwwwwwr.",
        "..rrrrrrrr..",
        ".....ee.....",
        "..ee.ee.ee..",
        ".eeeeeeeeee.",
        "..eeeeeeee..",
        ".....ee.....",
    ],
    [
        "l....ll....l",
        ".l..kkkk..l.",
        "...kkkkkk...",
        "..kkkkkkkk..",
        ".kkwwkkwwkk.",
        "lkkwkkkkwkkl",
        "lkkkkkkkkkkl",
        ".kkkkkkkkkk.",
        "..kkkkkkkk..",
        "...kkkkkk...",
        ".l..kkkk..l.",
        "l....ll....l",
    ],
    [
        ".....yy.....",
        ".....yy.....",
        "....yyyy....",
        "yyyyyyyyyyyy",
        ".yyykyykyyy.",
        "..yykyykyy..",
        "...yyyyyy...",
        "...yyyyyy...",
        "..yyyyyyyy..",
        "..yyy..yyy..",
        ".yyy....yyy.",
        ".yy......yy.",
    ],
    [
        "...yyyyyy...",
        "..yyyyyyyy..",
        ".yyooooooyy.",
        ".yoyyyyyyoy.",
        "yyoyyooyyoyy",
        "yyoyyooyyoyy",
        "yyoyyooyyoyy",
        "yyoyyooyyoyy",
        ".yoyyyyyyoy.",
        ".yyooooooyy.",
        "..yyyyyyyy..",
        "...yyyyyy...",
    ],
];

fn rgb(c: u32) -> [f32; 3] {
    [((c >> 16) & 0xff) as f32 / 255.0, ((c >> 8) & 0xff) as f32 / 255.0, (c & 0xff) as f32 / 255.0]
}

/// RGBA8 pixels of tower kind `k` (0..6), row-major, `SIZE` x `SIZE`.
pub fn pixels(k: usize) -> Vec<u8> {
    let frame = TOWER_TINTS[k % 6];
    let back = [0.05 + frame[0] * 0.12, 0.06 + frame[1] * 0.12, 0.16 + frame[2] * 0.12];
    let mut px = vec![[0.0f32; 4]; SIZE * SIZE];
    for y in 0..SIZE {
        for x in 0..SIZE {
            let edge = x == 0 || y == 0 || x == SIZE - 1 || y == SIZE - 1;
            let ring = x == 1 || y == 1 || x == SIZE - 2 || y == SIZE - 2;
            let corner = (x == 0 || x == SIZE - 1) && (y == 0 || y == SIZE - 1);
            px[y * SIZE + x] = if corner {
                [0.0; 4]
            } else if edge {
                [0.02, 0.02, 0.06, 1.0]
            } else if ring {
                let lit = if x == 1 || y == 1 { 1.2 } else { 0.7 };
                [frame[0] * lit, frame[1] * lit, frame[2] * lit, 1.0]
            } else {
                [back[0], back[1], back[2], 1.0]
            };
        }
    }
    for (gy, row) in GLYPHS[k % 6].iter().enumerate() {
        for (gx, ch) in row.bytes().enumerate() {
            let c = match ch {
                b'k' => rgb(0x1a1a24),
                b'w' => rgb(0xf6f6ff),
                b'g' => rgb(0x9a9cab),
                b'b' => rgb(0x8a5a2b),
                b'r' => rgb(0xe03828),
                b'e' => rgb(0x3cae3c),
                b'l' => rgb(0x7ad8ff),
                b'y' => rgb(0xf8d038),
                b'o' => rgb(0xc08a10),
                _ => continue,
            };
            px[(gy + 2) * SIZE + gx + 2] = [c[0], c[1], c[2], 1.0];
        }
    }
    px.iter().flat_map(|p| p.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)).collect()
}

/// The six icon images, made at startup.
#[derive(Resource, Default)]
pub struct GateIcons(pub Vec<Handle<Image>>);

impl GateIcons {
    pub fn get(&self, k: usize) -> Option<Handle<Image>> {
        self.0.get(k).cloned()
    }
}

pub fn make_icons(mut icons: ResMut<GateIcons>, mut images: ResMut<Assets<Image>>) {
    if !icons.0.is_empty() {
        return;
    }
    for k in 0..6 {
        let mut img = Image::new(Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 }, TextureDimension::D2, pixels(k), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD);
        img.sampler = ImageSampler::nearest();
        icons.0.push(images.add(img));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tower_has_a_full_glyph_and_a_distinct_picture() {
        for g in GLYPHS {
            assert!(g.iter().all(|r| r.len() == GLYPH));
        }
        let all: Vec<Vec<u8>> = (0..6).map(pixels).collect();
        for i in 0..6 {
            assert_eq!(all[i].len(), SIZE * SIZE * 4);
            for j in i + 1..6 {
                assert_ne!(all[i], all[j], "towers {i} and {j} look the same");
            }
        }
    }
}
