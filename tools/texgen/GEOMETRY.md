# How the N64 games build 3D, and what the test worlds copy

Measured from the decompiled level and prop models of Super Mario 64, Mario Kart 64, Banjo-Kazooie and Ocarina of
Time: 213 levels (levels under 150 triangles left out) and 733 props. Script: `analysis/geometry.py` (needs numpy; point it at a local asset export, nothing
from the games is stored here). Sizes are in player heights (PH): one PH is the height of the playable character.
The same measurements run on a generated scene with `measure.js` (`__texgen.measure()` in the browser console).

## Levels: medians per game, and the test worlds before and after applying them

| | SM64 | MK64 | BK | OoT | worlds before | worlds now |
|---|---|---|---|---|---|---|
| Triangles in a level | 990 | 2,980 | 880 | 1,160 | 2,700–6,200 | 1,600–3,200 |
| Triangles per 100 PH² of surface | 10 | 3.5 | 43 | 7 | 30–160 | 12–35 |
| Largest-edge of the typical triangle (by area) | 18 PH | 22 PH | 5 PH | 17 PH | 2.4–3 PH | 5.6–6.3 PH (the foundry's single lava sheet aside) |
| Surface that is flat | 34% | 64% | 36% | 37% | 42–85% | 55–75% |
| Surface that is a wall (steeper than about 70°) | 53% | 21% | 47% | 48% | 6–15% | 24–33% |
| Surface that is a slope in between | 12% | 6% | 12% | 11% | 4–51% | 2–12% |
| Level height / width | 45 / 102 PH | 15 / 228 | 13 / 27 | 40 / 157 | 7–10 / 50–58 (foundry 25) | 17–25 / 58 |
| Texels per PH on level geometry | 10 | 6 | 12 | 6 | 19–37 | 10–13 |
| Texture repeats across one triangle | 5 | 3.6 | 1 | 1.9 | 1 | 1–1.5 |
| Vertex colour brightness (mean; darkest tenth) | lit at run time | 0.70; 0.33 | 0.27; 0.03 | 0.52; 0.18 | 0.67–0.87; 0.36–0.75 | 0.59–0.95; 0.29–0.88 |
| Vertex colour saturation | none | 0.03 | 0.37 | 0.21 | 0.01–0.03 | 0.02–0.59 |
| Triangles with a visible brightness gradient | none | 32% | 45% | 62% | 13–65% | 23–68% |
| Walls running along the grid axes | 72% | 28% | 36% | 37% | n/a | high, except with `jitter` |
| Materials per level | 16 | 21 | 17 | 44 | 11–21 | 11–26 |
| Area drawn with cutout textures | 4% | n/a | 11% | 8% | under 1% | under 1% |

Props: a typical SM64 object is 48 triangles (most are 10 to 260), uses 1 to 3 textures and is about 0.8 PH tall;
an OoT scene prop is 68 triangles. Small props keep dense textures (around 70 texels per PH); buildings and other
level geometry use the level's coarse density.

## Design principles

1. **Flat or vertical, rarely in between.** About a third of every level is flat floor and about half is wall;
   real slopes are a tenth. The games are stacks of shelves joined by cliffs and a few ramps, not rolling hills.
   A level has 4 to 7 distinct floor heights, and its three commonest heights hold half to four fifths of the floor.
2. **Tall for their width.** SM64 and OoT levels are a quarter to a half as tall as they are wide. Height is how a
   small map feels large: a landmark you can see from everywhere, and routes that climb to it.
3. **Few, huge polygons.** A level is 1,000 to 3,000 triangles. Floors and walls are single quads many player
   heights across; detail comes from the texture and the vertex colours, not from geometry.
4. **Stretched textures.** A 32×32 texture covers about 3 player heights. One texel is the size of a hand. The
   texture repeats several times across one big polygon (SM64) or is mapped once across a smaller one (BK).
5. **Shadows are painted, coloured and dark.** BK and OoT bake light into vertex colours: tinted (blue, purple,
   brown), far darker than a grey ambient term would be, darkest where a wall meets the floor, and blended across
   the polygon so a single quad carries a gradient. SM64 is the exception: it lights with real normals and a flat
   half-bright ambient. Surfaces facing up are lighter than walls in all of them.
6. **Enclosed.** Outdoor levels are bowls: cliff walls all round, trees along the rim, sky and fog above. The
   alternative is the SM64 island floating in a void. Nothing just stops at an edge.
7. **Grid-built or hand-bent.** SM64 walls follow the grid axes 72% of the time. BK and OoT bend the grid: only a
   third of their walls are axis-aligned.
8. **Sparse, clustered props.** Around 4 placed objects per 1,000 PH² of footprint, 20 to 40 in a level, grouped
   around points of interest with open ground between.
9. **Crude props.** 10 to 250 triangles, 1 to 3 textures. Trees are two or three faceted lumps or a cutout card.

## What changed in the generator

- `worlds.js` `terraces()` builds ground from a small map of digits (shelf heights) with vertical cliffs, optional
  ramps and an optional bent grid, in 5-unit cells. It paints the shadow at the foot of each cliff into the vertex
  colours. It replaces the smooth height-field terrain.
- Each world has a tinted light (`light: { sun, shade, under }`): shadows take the shade colour, and `under` adds
  glow from lava or water below.
- Level textures repeat every 4 to 6 units instead of 2; buildings placed in a world stretch their tiling textures
  the same way (`texScale`).
- Each world is a bowl with a rim, has a tall landmark and 6 to 8 floor heights, and uses fewer, larger props.
  Trees and rocks went from 160–184 triangles to 40–60.

## Not matched yet

- Walls are still a smaller share than in the games (24–33% against about 50%): interiors, caves and ceilings
  would close the gap.
- Cutout textures (fences, foliage, grates) cover under 1% of area against 4–11%.
- Triangles are a third the size of SM64's and OoT's, about BK's size.
- Texture repeats per triangle are low for the SM64 look (1.3 against 5): its floors are larger quads.
- MK64 has no placed-object data in the export, and SM64 vertex colours are white there because it lights with
  normals, so those two cells are not measurements of art direction.
- The player-height conversion assumes the export's shared collision scale (160 units per PH); SM64 models are
  measured at 1/100 of that.

## Characters

Measured on 20 SM64 characters and 71 OoT enemies and residents from the same export.

| | SM64 characters | OoT residents | OoT enemies | generated |
|---|---|---|---|---|
| Triangles (typical; range) | 356; 80–1,000 | 400; 180–450 | 95; 18–340 | 222–620 |
| Body pieces | 11 rigid pieces (5–16), no bending skin | one skinned mesh | one skinned mesh | 9–21 rigid pieces |
| Materials | 10, about half of them flat colour | 11 small textures | 5 | 4–9 |
| Height | 0.4–4.3 PH, hero about 1 PH | 0.5–2.2 PH | 0.2–2.5 PH | 1.0–1.5 PH |

Principles used by `characters.js`:

1. **Rigid pieces.** Torso, head, each arm and each leg are separate solid shapes that overlap at the joints. A walk
   cycle is only rotation of those pieces about the shoulders and hips.
2. **Big head, big hands and feet, short legs.** The head is about a third of the height so the face reads at 320×240.
3. **Flat colour for clothes, texture only where it earns it.** The face is a small decal of eyes, brows and mouth.
4. **Rounded pieces, lit at run time.** Spheres and tapered tubes, never boxes, with smooth normals and per-vertex
   lighting. The face is wrapped onto the front of the head.
5. **Blob shadow.** A dark disc on the ground, not a cast shadow.

Five presets: hero, villager, knight, robot, critter. The seed varies proportions.

## Lighting and picture

- **Mario 64** lights everything at run time with one light fixed to the camera (upper right, behind the viewer) and
  a flat half-bright ambient. No baked shadows, no tint, almost no fog. A world with `lighting: 'camera'` does this.
- **Banjo-Kazooie and Ocarina** bake light into vertex colours for the level, and light characters and objects at
  run time. Worlds without `lighting: 'camera'` do this: baked level, characters lit by the world's sun with its
  shadow colour as ambient.
- **The picture.** "N64 video output" renders 320 pixels wide, quantises to 5 bits per channel with ordered dither,
  scales up softly as the console's video chip did, and runs at 30 frames a second. It turns on when you explore.

Characters and enemies have their own study: [CHARACTERS.md](CHARACTERS.md). The test worlds have since grown to about 100 player heights across and 5,000 to 12,000 triangles with everything in them, which is more than a real level spends: the generated outer ground is one quad per cell and the characters are heavier than the originals.
