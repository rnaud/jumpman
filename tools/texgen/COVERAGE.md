# Texture inventory and generator coverage

What kinds of texture the four games contain, and which of them the generator can make.

## Method

From the 6,040 extracted textures, 140 were drawn at random per game (560 in total) from those between 16 and 128
pixels on the long side, and each was labelled by eye with one kind. Shares below are weighted by each game's
texture count. With 140 samples per game, a kind's share within one game is good to about +/-4 points, so treat
anything under 1% as "present", not as a precise figure. `analysis/sample.py` redraws the sample sheets.

Left out of the sample by the size rule: 312 textures under 16 pixels (mostly flat colours and tiny gradients) and
92 over 128 pixels (pre-rendered backgrounds and skyboxes).

"Covered" means the generator has a material or overlay for that kind of surface. It does not mean it can reproduce
a specific texture: carved panels in the games are hand-drawn faces and hieroglyphs, and the generator's are
generic spirals, squares and blocky glyphs.

## Result

| | Mario 64 | Mario Kart 64 | Banjo-Kazooie | Ocarina of Time | All |
|---|---:|---:|---:|---:|---:|
| Not a material (see below) | 57% | 19% | 14% | 28% | 26% |
| Material kinds covered, first 20 materials | 62% | 49% | 41% | 50% | 46% |
| Material kinds covered, 57 materials + 6 overlays | 100% | 94% | 100% | 97% | 99% |

The two coverage rows are shares of the textures that are materials. Still not covered: road markings with numbers
and start lines (Mario Kart) and flesh / organic interiors (Ocarina).

## Kinds of material, most common first

Sample counts are Mario 64 / Mario Kart 64 / Banjo-Kazooie / Ocarina, out of 140 each.

| Kind | Share of all textures | Sample counts | Generator |
|---|---:|---|---|
| rock | 7.1% | 4 / 4 / 13 / 10 | yes (first set) |
| ornate | 5.4% | 4 / 0 / 7 / 12 | carved, glyphs, trim |
| overgrown | 5.3% | 0 / 0 / 14 / 3 | moss / vines overlays on any material |
| metal | 3.9% | 3 / 2 / 9 / 2 | yes (first set) |
| bark | 3.8% | 0 / 3 / 6 / 8 | yes (first set) |
| machine | 3.2% | 1 / 0 / 9 / 0 | panel |
| transition | 2.9% | 2 / 1 / 6 / 3 | grass cap / snow cap overlays |
| plant | 2.4% | 4 / 3 / 2 / 5 | fern, vines, grasstuft |
| fence | 2.1% | 2 / 6 / 3 / 3 | lattice, grate, bars, picket |
| blocks | 2.1% | 2 / 2 / 4 / 2 | yes (first set) |
| water | 2.0% | 5 / 3 / 0 / 6 | yes (first set) |
| sand | 1.9% | 2 / 3 / 2 / 4 | yes (first set) |
| brick | 1.8% | 4 / 5 / 0 / 5 | yes (first set) |
| crackedearth | 1.8% | 0 / 0 / 4 / 2 | crackedearth |
| woodgrain | 1.7% | 3 / 2 / 3 / 1 | yes (first set) |
| marble | 1.7% | 1 / 0 / 4 / 1 | marble |
| thatch | 1.5% | 0 / 0 / 2 / 4 | thatch |
| grass | 1.4% | 2 / 7 / 2 / 1 | yes (first set) |
| crate | 1.3% | 3 / 0 / 2 / 1 | yes (first set) |
| dirt | 1.3% | 1 / 5 / 1 / 3 | yes (first set) |
| lava | 1.2% | 3 / 1 / 1 / 2 | yes (first set) |
| pattern | 1.0% | 1 / 1 / 2 / 1 | diamonds, weave |
| planks | 1.0% | 1 / 8 / 0 / 3 | yes (first set) |
| moss | 1.0% | 0 / 0 / 3 / 0 | moss |
| flowers | 0.9% | 2 / 0 / 2 / 0 | flowers |
| gradient | 0.9% | 0 / 3 / 0 / 4 | gradient |
| crystal | 0.9% | 0 / 0 / 2 / 1 | crystal |
| snow | 0.8% | 1 / 1 / 2 / 0 | yes (first set) |
| fabric | 0.8% | 0 / 0 / 0 / 4 | curtain |
| ice | 0.8% | 1 / 3 / 1 / 1 | yes (first set) |
| cobble | 0.7% | 1 / 1 / 1 / 1 | yes (first set) |
| leaves | 0.7% | 0 / 0 / 2 / 0 | yes (first set) |
| paving | 0.7% | 0 / 0 / 2 / 0 | herringbone |
| sky | 0.6% | 4 / 2 / 0 / 0 | clouds, gradient |
| flesh | 0.6% | 0 / 0 / 0 / 3 | **no** |
| tiles | 0.6% | 1 / 4 / 1 / 0 | yes (first set) |
| concrete | 0.5% | 0 / 3 / 0 / 2 | plaster |
| flat | 0.5% | 0 / 9 / 0 / 1 | gradient |
| scales | 0.5% | 2 / 0 / 0 / 1 | scales |
| siding | 0.4% | 0 / 2 / 1 / 0 | corrugated |
| path | 0.4% | 0 / 1 / 1 / 0 | gravel |
| carpet | 0.4% | 0 / 1 / 1 / 0 | carpet |
| door | 0.4% | 0 / 1 / 1 / 0 | door |
| rings | 0.3% | 0 / 0 / 1 / 0 | stump |
| grate | 0.3% | 0 / 0 / 1 / 0 | grate |
| slime | 0.3% | 0 / 0 / 1 / 0 | moss |
| stainedglass | 0.3% | 0 / 0 / 1 / 0 | stainedglass |
| wicker | 0.3% | 0 / 0 / 1 / 0 | weave |
| window | 0.3% | 0 / 2 / 0 / 1 | window |
| roadmark | 0.2% | 0 / 7 / 0 / 0 | **no** |
| citylights | 0.2% | 0 / 6 / 0 / 0 | nightwindows |
| road | 0.2% | 0 / 5 / 0 / 0 | asphalt, roadline |
| stripes | 0.1% | 0 / 4 / 0 / 0 | hazard |
| shingles | 0.1% | 0 / 2 / 0 / 0 | yes (first set) |
| waterfall | 0.0% | 0 / 1 / 0 / 0 | waterfall |
## Not materials

These are pictures, not surfaces, and are out of scope for a procedural material generator.

| Kind | Share of all textures |
|---|---:|
| sign (logos, arrows, portraits, banners) | 5.6% |
| fx (flames, smoke, glows, shadows) | 5.2% |
| char (faces, eyes, skin, clothes) | 5.0% |
| misc (one-off pictures) | 4.2% |
| font (letters, digits, HUD) | 2.5% |
| sprite (pre-rendered balls, coins, eggs) | 2.3% |
| overlay (grey detail layers (any material in a grey format)) | 1.7% |
## What the inventory changed

- Banjo-Kazooie and Ocarina rarely show a clean material. About 8% of all textures are a base surface with something on
  it: moss, vines, a grass or snow cap, grime. That is why these are overlays that work on every material rather
  than separate materials.
- Carved and ornamental panels are the single biggest kind after rock (5.4%), almost all in Banjo and Ocarina.
- Cutouts (fences, grates, plants) are 4.5% and are what makes a scene read as more than boxes.
- Mario Kart is the outlier: a fifth of its textures are signs and adverts, and its world is road, flat colour,
  stripes and night skylines, none of which the other three games use.


## Later additions

Road markings with numbers (`roadmark`) and organic flesh (`flesh`) now exist, which were the two material kinds listed as missing. Character surfaces (cloth, skin, fur, face decal), a sky backdrop and three sprites (tree, flame, pickup) were added for characters and worlds; they were not part of the inventory percentages above.
