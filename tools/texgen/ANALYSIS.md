# What makes an N64 texture look like an N64 texture

Measured on 6,040 unique textures pulled from the locally exported models of four games
(Banjo-Kazooie 2,637, Ocarina of Time 1,891, Super Mario 64 1,244, Mario Kart 64 268), then checked by eye on
contact sheets. The textures themselves are ROM-derived and are not in this repository; `analysis/` holds the
scripts that reproduce every number below from a local `assets/` export:

    python analysis/extract.py <assets dir> <work dir>   # unique textures + how each one is used
    python analysis/analyze.py <work dir>                # per-texture statistics -> stats.json
    python analysis/sheets.py <work dir>                 # contact sheets

"World textures" below means opaque textures of at least 32x32 that repeat on both axes (3,203 of them).

## 1. The budget decides everything

A texture has to fit in 4,096 bytes of texture memory. That gives three practical shapes, and each game picked one:

| Game | Typical size | Pixel format | Colours per texture (median) |
|------|--------------|--------------|------------------------------|
| Mario 64 | 32x32 (49%), 32x64 / 64x32 (19%) | 16-bit colour | 62 |
| Mario Kart 64 | 32x32 (62%), 64x32 (27%) | 16-bit colour | 33 |
| Banjo-Kazooie | 64x64 (69%), 32x32 (27%) | 16-colour palette (75% of textures have 16 or fewer colours) | 16 |
| Ocarina of Time | 32x32 (27%), 32x64 (15%), 16x16 (12%) | 256-colour palette, or greyscale tinted in the material (13%) | 76 |

Median texture across all four games: 1,024 texels. Banjo trades colour depth for four times the resolution.

## 2. One texture is one colour ramp

- 97% of the colour variance of a typical texture lies on a single line in RGB (median, every game). A texture is a
  dark-to-light ramp of one material colour, not a picture with several hues. Two-material textures (brick and
  mortar, grass over dirt) are two ramps.
- Along the ramp the hue drifts: shadows go toward red/purple and get more saturated, highlights go toward yellow
  and wash out. This is strongest in Banjo and weakest in Mario Kart.
- 61% of world textures are red, orange, brown or yellow (hue 0-60 degrees); 16% are neutral grey; green is 8%,
  blue 8%. Stone, wood, dirt and sand carry these games.

| World textures, median | Mario 64 | Mario Kart 64 | Banjo-Kazooie | Ocarina of Time |
|------------------------|---------:|--------------:|--------------:|----------------:|
| Brightness (0-1) | 0.45 | 0.50 | 0.31 | 0.37 |
| Light-to-dark range (5th to 95th percentile) | 0.45 | 0.25 | 0.46 | 0.36 |
| Saturation | 0.47 | 0.45 | 0.67 | 0.41 |
| Pixel grain (mean difference to a 3x3 blur) | 0.039 | 0.025 | 0.046 | 0.040 |
| Vertex colour brightness on the mesh | 1.00 | 0.80 | 0.29 | 0.46 |
| Repeats across one polygon | 2.0 | 3.3 | 1.0 | 1.8 |

Reading the table: Mario 64 is bright with strong contrast and is lit by the engine (white vertex colours);
Mario Kart is flat and low contrast with speckle noise; Banjo is dark, saturated, and its meshes are painted
darker still by vertex colours; Ocarina is muted and gets its colour mood from vertex colours and tinted greys.

## 3. Shapes are big, light comes from the top left, and every pixel is noisy

- Features are huge relative to the tile: two to four bricks, three or four stones, four planks across 32 pixels.
  About 40% of the image energy sits in features 5 to 16 pixels wide and only about 20% in anything larger.
- Relief is drawn as a bevel: bright top-left edges, dark bottom-right edges, dark gaps. Mario 64 does this most.
- No area is flat. Every texel differs from its neighbours by about 4% of full brightness. Mario Kart replaces
  that with sparse speckles (a few lighter and darker pixels on a flat colour).
- World textures are seamless: the wrap edge is as smooth as the inside of the image (seam-to-interior ratio 1.1).

## 4. Half the look is not in the texture

- Vertex colours: 94% of Banjo and Ocarina texture uses sit on meshes with non-white vertex colours. Shadows,
  ambient occlusion and colour mood are painted per vertex and multiplied in.
- Wrap modes: Ocarina mirrors 23% of its texture uses, doubling the apparent size for free. Mario 64 and Banjo
  mostly repeat. About a quarter of all uses are clamped (signs, faces, decals).
- Cutouts: 18% of textures have one-bit alpha (fences, leaves, grates); soft alpha is rare (5%).
- Filtering: the console blends three texels instead of four, which gives the slightly diamond-shaped blur.
- Texel density is low and consistent: a median of 9 to 11 world units per texel in Mario Kart, Banjo and Ocarina.

## How the generator uses this

`core.js` builds each material at four times the target size as a height field plus a tone field, lights the height
field from the top left, maps tone through one or two generated colour ramps (with the hue drift above), box-filters
down, adds per-texel grain or speckle, and quantises to the chosen N64 pixel format (5 bits per channel, median-cut
16 or 256 colour palettes, or tinted greys). The four looks in `STYLES` are the medians from the table. Generated
sets land within about 10% of each game's brightness, contrast, saturation and grain; the Mario 64 and Ocarina
looks have less large-scale variation (blotches wider than 16 pixels) than the originals, the Banjo look has more,
and all four are slightly cleaner single-ramp colour than the real thing.
