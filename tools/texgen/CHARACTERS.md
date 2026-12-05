# How the games build characters and enemies

Measured from the decompiled models (155 of them: 91 Mario 64 actors, 32 Ocarina townsfolk and animals, 32 Ocarina
enemies), posed with their own animation and rendered locally to look at them. None of that material is in this
repository. **Banjo-Kazooie's character models are not in the export we have** (only its level geometry is), so the
Banjo column below is from general knowledge of the game, not measurement.

## The numbers

| | Mario 64 actors | Ocarina people | Ocarina enemies |
|---|---|---|---|
| Triangles, median (10th to 90th percentile) | 68 (39 to 202) | 398 (178 to 454) | 116 (46 to 375) |
| How it is put together | 4 separate rigid pieces (median) | one skin over 16 bones | one skin over 22 bones |
| Triangles with no texture at all | 59% | 0% | 0% |
| Textures per model | 2 | 4 (up to 7) | 3 |
| Largest texture side | 32 or 64 | 32 | 32 |
| Material groups | 6 | 31 | 15 |

Single models: Mario is 2,090 triangles in 24 pieces and 84% of them carry no texture; a Goomba is 144 triangles in
4 pieces; a Koopa 360 in 10; Toad 316 in 7; a Bob-omb 80 in 5; a penguin 134 in 6. An Ocarina townsperson is about
400 triangles with five or six textures, most of them 8x8 or 16x16.

## Two different recipes

**Mario 64: a toy made of a few solid lumps.**
- Pieces do not bend. Each limb is its own closed shape, and the joints are simply shapes overlapping.
- Colour is flat. Overalls, shirt, gloves, shoes and skin are untextured polygons shaded by the run-time light.
  Texture is spent only where a face is needed: eyes, moustache, buttons, a cap badge, a shell pattern.
- Proportions are a toddler's: the head is 35 to 50% of the height, fists and shoes are nearly as big as the face,
  there is next to no neck, and legs are stubs. Toad's head is over half of him.
- The face is the character. Eyes are tall ovals that fill the head from brow to cheek, drawn at 32x32.
- Enemies are a face with feet: one body shape that is mostly eyes, two loose shoes, and no arms or legs at all.
  Some bodies are not even models, just a round picture that always faces the camera (the Bob-omb).
- Shapes are irregular lumps of six to eight sides, never boxes and never clean spheres, with smooth shading
  doing the rounding.

**Ocarina: a painted figurine.**
- One continuous skin over a skeleton, so elbows and knees bend without gaps.
- Every triangle is textured, with many very small textures: an 8x8 for a sleeve, a 16x16 for a skirt pattern, a
  32x32 for the face. Folds, belts, hems, embroidery and the whole face are painted, not modelled.
- Proportions are close to real: five to six and a half heads tall, narrow shoulders, long legs. Children are four.
- Limbs are four-sided tubes with one extra ring at the knee and elbow. Hands are mittens, feet are wedges.
- Identity comes from the outline: pointed ears, a cone of a skirt, hair as a few big spikes, a beard, a cape,
  a spear. Cover the textures and you can still tell who it is.
- Enemies follow the same rules with fewer triangles and more bones (tails, jaws, weapons).

**Banjo-Kazooie (not measured):** sits between the two. Characters are single skins like Ocarina's but with Mario's
cartoon proportions, shaded mostly with painted vertex colours rather than textures, and nearly everything, crates
and vegetables included, gets a pair of large googly eyes.

## What our generator was getting wrong

| What the games do | What we had | Now |
|---|---|---|
| Face painted into the head, eyes filling it | a small decal floating in front of a ball | head is one shape whose own texture carries the face (`visage`) |
| Irregular lofted shapes | spheres and lathe-turned tubes | everything lofted from cross-sections with front/back differences |
| Two distinct builds | one average body for everyone | `toon` (Mario 64) and `folk` (Ocarina) builders |
| Flat colour or painted clothing | noisy cloth on every part | flat colour for `toon`; `garment` texture with hem, belt, motif for `folk` |
| Outline carries identity | same outline, different colours | skirts, long hair, pointed ears, beards, hoods, helmets, spikes, scarf, hat |
| Enemies are a face with feet | a furry ball with a tiny face | body that is mostly glare, loose shoes, burr shell |

## Second pass: stance, faces, hands, paint

After a side-by-side with the originals the stiff, doll-like look turned out to be the biggest gap, so:

- **Stance.** Arms are two pieces with a bent elbow and can be posed per side; bodies take a slouch, a belly and a
  wider stance. The carpenter slumps with his arms held off his body, the elder is bent over a staff, the guard
  plants his feet, the ghoul hunches and reaches, the townswoman clasps her hands.
- **Faces.** Cartoon eyes are a third larger, ringed, and sit higher. Storybook faces have larger eyes, a shaded
  brow, cheeks that darken as they turn away, lips and a jaw shadow.
- **Hands and feet.** Ocarina-style hands are mittens with a thumb, about the size of the face; shoes are wedges.
  Feet turn outward.
- **Paint.** Mario 64 style clothing is now truly flat colour (`flatcolor`). Garments carry painted light from the
  front, dark creases below the belt and shadows under collar and belt. Armour is flat steel, not a rusty texture.

## Third pass: proportions measured bone by bone

The figures still looked wrong because the proportions were guessed. Each bone's lump of the real models was then
measured in its own animation pose (width, height, depth as a share of the character's height):

| Share of height | Mario | Toad | Townswoman | Carpenter | Child | Undead |
|---|---|---|---|---|---|---|
| Head with hair or cap, tall x wide | 49 x 42 | 70 x 75 | 24 x 20 | 23 x 22 | 64 x 33 (hair to the waist) | 20 x 17 |
| Ribcage, wide x deep | 29 x 25 | 39 x 38 | 13 x 15 | 29 x 33 | 29 x 26 | 29 x 16 |
| Upper arm thickness | 12 | | 5 | 12 | 9 | 7 |
| Hand or fist across | 21 | 20 | 7 | 15 | 6 | |
| Thigh, shin thickness | 19, 16 | | 5, 5 | 21, 8 | 8 | 10, 5 |
| Shoe length x width | 23 x 21 | 23 x 25 | 16 x 5 | 25 x 15 | 23 x 17 | 17 x 8 |
| Hip joint height | about 40 | | 57 | 45 | | 52 |

What that corrected:
- **Heads were far too small.** An Ocarina adult's head is a quarter of the height once hair is counted, not a sixth,
  and it is wider than a slim character's ribcage. Mario's head is half of him.
- **Bodies were too flat.** Ribcages are as deep as they are wide, and the carpenter's is deeper.
- **Feet were stubs.** Shoes are 16 to 25% of the height long.
- **Hands were too small**, and builds differ enormously: the carpenter's arm is as thick as the townswoman's waist.
- A third of an Ocarina character's vertices are spent on the head.

The Ocarina builder now takes these measurements directly, and shapes gained what the models show: hips, waist and
ribcage as separate sections, a calf and a gathered knee, cuffs, boot tops, collars, pleated skirts, hair built from
a fringe, side locks and a back mass, mitten hands with a thumb, long flat shoes.

## What still differs

- Poses are fixed per character. The originals move between authored idle, walk, talk and attack cycles.
- Ours are rigid pieces even in the Ocarina recipe; there is no skinning, so elbows and knees do not bend.
- Triangle counts run higher than the originals (480 to 820 against roughly 400), because closed ends are cheap to
  generate and nothing is hand-trimmed.
- One face texture per character at 32x32; the games swap eye textures to blink and change expression.
- Animation is a swing of each limb. The originals have authored walk, idle, talk and attack cycles.
