# What GoldenEye does differently, measured

Measured from a local copy of the US cartridge with `analysis/goldeneye.py`. Nothing from the game is stored here;
the script reads your own ROM, writes decoded textures and statistics to a work directory outside the repository,
and prints every number below in about six seconds:

    python analysis/goldeneye.py <rom> <work dir> --sheets      # textures, counts, placement
    python analysis/goldeneye_models.py <rom> <work dir>        # every model rebuilt and drawn, posed by the idle clip
    python analysis/goldeneye_models.py <rom> <work dir> NAME   # one model as OBJ with its textures

The other three documents (ANALYSIS.md, GEOMETRY.md, WORLDS.md) describe cartoon platformers. GoldenEye is the
opposite pole of the same console: photo-sourced, grey, interior, and dressed with furniture instead of collectables.

## Textures

2,698 of 2,700 textures decoded (two use a header the decoder does not recognise).

| | GoldenEye | Mario 64 | Banjo-Kazooie | Ocarina |
|---|---|---|---|---|
| Most common size | 32x32 (39%) | 32x32 (49%) | 64x64 (69%) | 32x32 (27%) |
| Fits in 64x64 | 88% | | | |
| Median colours per texture | 83 | 62 | 16 | 76 |
| Greyscale textures | 41% | few | few | 13% |
| World textures: saturation | 0.24 | 0.47 | 0.67 | 0.41 |
| World textures: brightness | 0.44 | 0.45 | 0.31 | 0.37 |

- **Four in ten textures have no colour at all.** 860 are stored as 4-bit or 8-bit intensity (with or without
  alpha) and 1,113 measure as grey. Concrete, steel, floor plates, grilles, pipes, vents and control panels are
  grey images; the level tints them per vertex. Props are 57% grey, guns 52%, the world 41%, people only 8%.
- **The colour that exists is weak.** Median saturation of the coloured world textures is 0.24, half of Mario 64's.
  Colour is spent on a few signal objects: red alarm lights and buttons, yellow and black hazard stripes, green
  screens, warning signs, wood crates.
- **They are photographs, not paintings.** Median 83 distinct colours per texture, and on the contact sheets faces,
  uniforms, rock, rust and foliage are plainly scanned and shrunk. Storage is a 256-colour
  palette for 65% of textures; 4.7 bits per texel on the cartridge after compression.
- **Detail is drawn as dark lines on a mid grey**: panel seams, rivets, louvres, keyboard keys, lettering. A wall
  texture is a flat plate with a border and one feature (a vent, a hatch, a stripe), so tiling it reads as
  panelling.
- **Signs and words are everywhere** (seen on the sheets, not counted): stencilled labels, door numbers, warning
  triangles, Cyrillic lettering, screens with readouts.
- **Odd sizes exist for a reason**: 32x48 and 32x64 for body parts (faces, torsos, legs: 309 of the 475 people
  textures), 128x47 strips for wide machinery fronts, 33x33 and 65x65 for images that must not wrap.
- 83% of textures carry mip levels (built at load from the stored image); 23% have an alpha channel (grilles,
  fences, glass, foliage).

## Models

| | Count | Triangles: 10th percentile / median / 90th / largest | Textures per model (median) |
|---|---|---|---|
| Props | 340 | 12 / 30 / 168 / 1,018 | 3 |
| People (bodies and heads), every level of detail in the file | 80 | 59 / 345 / 686 / 1,355 | 11 |
| Guns (first-person) | 92 | 22 / 191 / 621 / 1,373 | 5 |

- **A prop is a textured box.** 70% of props are 50 triangles or fewer and a fifth are 12 or fewer (a crate, a
  monitor, a filing cabinet, a desk is 8). The photo texture does the work the geometry does in Mario or Banjo.
  Only 29 props exceed 200 triangles (vehicles, a helicopter, a satellite dish).
- **A person is a body of 320 to 610 triangles (median 378 at full detail) plus a head of 50 to 213 (median 59)**,
  in 15 rigid pieces on 15 joints, with 14 small
  textures on the body and 4 on the head (a face photo front, side and back). Heads and bodies are separate
  models mixed at load: 43 bodies and 37 heads give the game its crowd. That is the same idea as `vary()` here,
  done with swaps instead of a seed.
- The gun in the player's hand is the most detailed thing on screen (up to 1,373 triangles), because it is always
  close.

## Levels

20 levels with geometry: 1,300 to 11,800 triangles, median 5,200, drawn with a median of 57 textures (10 to 117).
The count is of triangles in the room display lists; rooms are stored separately so only the visible ones are drawn.

Placed objects in the 21 single-player setups: 4,660 in all, 222 per level on average, 20 to 40 different models
per level.

| Kind | Placed | Share |
|---|---|---|
| Scenery props (crates, furniture, plants, screens) | 1,496 | 32% |
| Weapons (most of them in guards' hands) | 914 | 20% |
| Guards | 665 | 14% |
| Doors | 433 | 9% |
| Hats | 349 | 7% |
| Monitors and screens | 277 | 6% |
| Glass panes | 282 | 6% |
| Body armour, ammunition, keys | 136 | 3% |
| Security: automatic guns, cameras, alarms | 63 | 1% |

- **A few cheap props, repeated, dress a level.** The most placed scenery: 237 windows, 228 small wooden crates,
  124 cardboard boxes, 120 palms, 115 wall screens, 81 metal crates, 68 televisions, 64 oil drums, 47 bookshelves,
  41 desks, 32 lockers, 32 keyboards, 25 chairs. The jungle level places 371 props.
- **Scenery is what the player's verb acts on.** Each placed prop carries a health value in its record; glass,
  screens and crates are there to be shot, as pots and grass are there to be cut in Ocarina (WORLDS.md).
- **Doors are the level structure**: 21 per level on average.
  Mario 64 gates progress with stars and Banjo with notes; here the gate is literally a door.
- **Guards are 14% of placements**, twice Mario 64's share of enemies and three times Ocarina's, and each one is a
  body, a head, a hat and a gun picked separately.

## Models, rebuilt

506 of 512 model files were rebuilt from their node trees (three guns have no header entry, one prop has no
triangles, two more were not accounted for) and drawn with their textures; people are posed with the game's own idle clip.

- **One skeleton for everyone.** 42 of the 43 bodies use the same 15 joints: pelvis, spine, head, and three bones per
  limb. Bones run along their local X axis and the mesh for each bone hangs under its joint, so a body is 15 rigid
  lumps. Where two lumps meet (shoulder, elbow, hip, knee) a few vertices are bound to an extra matrix rotated
  half-way between the two bones, which is the whole of the game's skinning.
- **Real proportions.** A body is 1,615 units tall without the head (1,430 to 2,140) and a head 243: about seven
  and a half heads tall, against two to three heads for Mario or Banjo. Thigh 417, shin 477, upper arm about 210,
  forearm 240, shoulders 395 apart, hips 190 apart.
- **Two levels of detail per limb**, switched at one fixed distance. The far version of a limb is 10 to 14
  vertices, a box.
- **Variants are texture swaps.** 102 of the 339 props belong to 32 families that share one mesh and change the
  picture: six bridge consoles, six oil drums, five ammunition crates, four metal crates, four steel doors, four
  roller doors. 60 props are doors. Only 2% of all triangles are untextured.
- **Furniture is sized to the body**: a desk is 0.58 of a body high and 0.9 wide, a chair seat-and-back 0.63, a
  crate 0.52 cubed, a locker 1.08, a door 1.3 by 0.54, a console 0.98, an oil drum 0.82. (Sizes are the stored
  mesh; a per-prop scale in the game table was not applied.)

## Animations

All 183 slots decoded: 170 clips, 13 empty. Every clip drives the same 15 joints with three angles each at 12 bits
(544 bits a frame, 68 bytes), plus a separate small stream for the root: forward, sideways, height and turn.
21,767 frames in 1.48 MB.

| | |
|---|---|
| Clip length | 17 to 605 frames, median 100 |
| Marked as looping | 27 of 170 |
| Walk cycle | 37 frames, 47 units a frame: 1.95 leg lengths per cycle |
| Run cycle | 24 frames, 117 units a frame: 3.2 leg lengths per cycle |
| Sprint cycle | 19 frames, 176 units a frame: 3.7 leg lengths per cycle |

Joint travel within a clip, in degrees (largest of the three angles):

| | Thigh | Shin | Foot | Pelvis | Spine | Head | Upper arm | Forearm |
|---|---|---|---|---|---|---|---|---|
| Idle (armed, 163 frames) | 0 | 1 to 2 | 0 to 3 | 2 | 2 | 4 | 0 to 5 | 0 to 2 |
| Walk, armed | 41 to 44 | 75 | 30 | 15 | 23 | 11 | 4 to 8 | 3 |
| Walk, unarmed | 42 | 74 to 82 | 28 | 14 | 25 | 12 | 26 to 36 | 10 to 27 |
| Run | 45 to 55 | 93 to 102 | 33 to 39 | 24 | 52 | 35 | 18 | 6 to 28 |
| Sprint | 67 to 78 | 103 | 22 to 29 | 23 | 61 | 46 | 28 to 33 | 9 to 14 |
| Median over all 170 clips | 44 | 73 | 35 | 39 | 37 | 53 | 73 | 43 |

- **The idle is nearly still**: no joint moves more than 5 degrees in 163 frames. Life comes from the long list of
  one-off clips (170 of them, median 100 frames), not from a
  busy idle. The procedural idles here move far more.
- **Speed is carried by the spine and the shin, not the thigh.** From walk to sprint the thigh swing grows from 42
  to 72 degrees, but the spine goes from 23 to 61 and the cycle shortens from 37 to 19 frames.
- **Holding something changes the walk.** Armed, the arms move 4 to 8 degrees; unarmed, 26 to 36. One flag on the
  person (carrying or not) should switch the arm swing.
- **Left and right are not mirror images.** The walk, run and sprint cycles differ between sides by up to 20%, because the clips were
  recorded from a person. A small fixed asymmetry would make the generated cycles look less mechanical.
- Clips are mirrored at run time by swapping the left and right channels of each joint, which doubles the set.

## What this means for the generator

Already in line: variants from separate parts (`vary`), props that answer the player, a small kit per world.

Worth adding, in order of effect for the cost:

1. **Grey textures tinted by vertex colour.** Generate intensity-only plates (panel, grille, vent, pipe, floor
   tread, concrete) and let the world tint them. One texture then serves many rooms, which is how 834 world
   textures cover 20 levels.
2. **A "plate with one feature" texture family**: flat mid grey, dark seam border, one vent, hatch, stripe or label.
3. **Signal colour only on signal objects**: keep an industrial world near 0.25 saturation and reserve red, yellow
   and green for lights, hazard stripes and screens.
4. **Signs, stencils and screens** as a generated sprite family (numbers, arrows, warning triangles, readouts).
5. **Box props with a picture on them**: monitor, console, locker, cabinet, crate at 12 to 50 triangles, placed by
   the dozen, each breakable.
6. **Doors as gates**: a door prop tied to the existing flag and button system, placed 15 to 25 per indoor world.
7. **Separate head, hat and held item per person**, each picked on its own, for crowds of guards.
8. **A realistic body type** at seven and a half heads beside the two-to-three-head figures, on the same 15-joint
   layout, with a near-still idle, arm swing that depends on what is carried, and spine lean that grows with speed.
9. **Prop families by texture swap**: one mesh, four to six pictures, as `vary()` does for characters.

## What was built from this

First pass, items 1 to 6 and 9 of the list above. All of it is original: no texture, model or level from the game.

- **A look**, `ge`: 32x32, 256 colours, low saturation, grainy (`STYLES.ge` in `materials4.js`).
- **16 textures** (`materials4.js`): wall plate (plain, vent, hatch, hazard stripe or stencilled number, by `kind`),
  tread plate, poured concrete, console panel, screen (readout, graph, map, static), sign (5 kinds, cut out),
  locker front, drawers, cardboard, keyboard, drum side, metal crate, shelf row, steel door, television, lamp.
- **17 props** (`props4.js`): terminal, wall monitor, television, locker, filing cabinet, desk, chair, metal crate,
  cardboard box, box stack, fuel drum, shelf, steel door, wall sign, wall vent, beacon, barrier. 2 to 72 triangles;
  a crate or a locker is a box of 12 or 14 with the detail in the picture.
- **Families**: `family(name, v)` gives member `v` of 10 of those props: the same mesh with another picture, number
  and paint. `w.fam(name, x, y, z, ry, v)` places one. The foundry's drums and control desk now use them.
- **Tint in the vertices**: `w.add(..., { tint, tintBack, front })` and `w.plates(x0, z0, x1, z1, { tint, back })`.
  One grey plate texture makes every wall of the depot; each room's colour is a multiplier on the baked light, and
  the two faces of a wall can differ.
- **Doors**: `w.door(x, y, z, ry, v, flag)`. Without a flag it slides aside when the player is within 5 m; with one
  it stays shut until the flag is set, then rolls up.
- **A world**, `depot`: a yard and a building with a corridor, four rooms and a vault; 6 doors, 128 placed things
  that move or react, 174 textures, about 12,500 triangles on foot. The store opens from a floor switch in the
  control room; the vault stays open only while the carryable crate rests on the plate in the machine hall.

Checked by scripted play: walking from the start through the front door to the vault gate; the store door blocking,
then opening after the switch; the plate setting its flag under the player and under the crate, the vault gate
rising, the player reaching the chest, the gate falling when the crate is taken off; lockers holding their loot; a
minute parked with no errors; the four older worlds still load and run.

### Second pass: people, ceilings, posts

Items 7 and 8, and the gaps the first pass left.

- **A realistic body** (`REAL` in `characters.js`): the Ocarina recipe with an adult's measurements, 7.6 heads tall.
  Head, hip height, shoulder and hip width are the measured averages above; arm lengths and girths were ordinary
  anatomy at first and were replaced by measured ones in the fourth pass, below. Three people on it: soldier, technician, clerk, 650
  to 770 triangles each.
- **Head, hat and held thing picked separately.** `vary(person, seed)` now chooses for a realistic person: hair,
  facial hair, skin, hair and eye colour; one of 6 hats (beret, peaked cap, hard hat, steel helmet, fur hat, side cap)
  or none; one of 7 things in the hand (baton, torch, radio, clipboard, wrench, case, mug) or nothing; and a uniform
  from the job's own list of three or four. Bodies differ less than the cartoon ones do. Twelve soldiers from seeds 1
  to 12 gave 5 different hats and 4 different hands.
- **How they move** (`realise` in `anim.js`): the idle is cut to under a third of the cartoon one; a free arm swings
  about 30 degrees and an arm that carries something under 10; lean goes into the spine instead of tipping the whole
  body from the feet; the two sides differ by a few percent.
- **Posts** (`w.staff(name, x, y, z, ry, clip)`): a placed person stays where they work and only looks round at you.
  Four clips: sit on a chair, sit and type, work at a console, stand guard. A seat higher than the sitter's knees
  lifts them and lets the feet hang. The depot has 13 people at posts (clerks at desks, technicians at the consoles
  and the valve, a soldier watching television, three sentries) and 5 walking about; the castle gate has two
  sentries; the village has a man on the bench and a keeper behind the stall.
- **Ceilings** (`w.ceiling`): one sheet per room that faces down, with light panels. On foot you are under a lit
  ceiling; from above the camera looks straight through it, so the overview still shows the rooms.
- **Families everywhere**: crates, barrels, pots, jars, banners, flags, stall awnings, sacks, gravestones and flower
  boxes now take a family member by where they stand, in every world, with no change to how they are placed.
- **Fixed**: the no-entry sign is white, not pale yellow; the signal lamp is red, not pink.

Checked: every animation clip drawn on the soldier; the three people and six poses looked at; in play, the 13
posted people did not move in 8 s with the player beside them, a sentry turned and spoke when approached, a
patrolling soldier walked; the vault puzzle still works; 60 s of each of the five worlds with no errors.

Limits: a person is 20 to 40 separate pieces, so the depot then made about 1,360 draw calls and 21,800 triangles
(1.5 ms a frame on this Mac; not measured on a phone; cut to 885 calls in the fourth pass). Realistic people used the storybook face texture, which was
large-eyed for the body (replaced in the third pass, below). Hats and held things can only be chosen by seed or by deep link, not from the viewer's
menus. The seated pose suits adult proportions; the cartoon villager on the bench sits with his hips sunk a little
into the seat. The fight between a soldier and an enemy was not watched closely: the enemy was beaten, the strike
clips were not sampled. The hero was still the cartoon body, two thirds the height of the staff (the depot now has a realistic one: fourth pass).

### Third pass: faces

**Measured** (`analysis/goldeneye_heads.py`, which draws each head model from the front and prints numbers only):

| | |
|---|---|
| Heads | 37, of 49 to 213 triangles (median 59), about 159 wide, 243 tall, 210 deep |
| Textures per head | 1 to 6, median 4: typically three of 32x64 and one of 32x32, 256 colours each |
| The face | one 32x64 picture in 35 of 37, laid flat on the front, covering 69% of the front view |
| Eyes | 0.48 of the head's height from the top; centres at 0.32 and 0.68 of its width; about half as bright as the forehead |
| Mouth | 0.78 from the top; the shadow under the nose at 0.71; the cheeks are the brightest part, at 0.58 |
| Tone | cheek skin about RGB 160, 120, 99; face brightness 115 of 255 with a spread of 33 (20 bare faces; the 17 with glasses, masks or helmets left out) |

A face there is a shaded picture with no outlines and no whites to the eyes: sockets, a lash line, the two nostrils
and the line between the lips are the only dark marks, and the lips are a shift of colour.

**Built**: a `realface` material (32x64) that paints a face from those numbers. The seed moves and resizes every
feature (eye height, spacing, size and slant, brow weight and tilt, nose width, mouth width and curve, jaw width,
which side the light comes from, age lines); `kind` adds stubble, a moustache, a beard or a goatee as paint; skin
and hair colour are the texture's two colours. The soldier, technician and clerk use it in place of the separate
eye and mouth cards, on the whole front of the skull, with a three-triangle nose that carries on the same picture so
the painted ridge and nostrils sit on real geometry. `vary` gives each person their own face seed and facial hair.
Nothing is taken from the game's own face pictures, which are photographs of real people: only the positions and
tones above.

Checked: ten generated faces side by side as flat pictures; eight varied people close up from the front, three
quarters and the side; the depot walked to the gate sentries and the control room; 30 s each of depot, castle and
village stepped with no errors.

Limits: the generated faces are brighter than the measured ones (brightness 139 against 115, spread 23 against 33),
on purpose: the game's figure includes its own baked shading, and here the viewer's light is applied on top. A
painted face cannot blink or move its mouth, so these three people talk with a still face, as in the game. The
outer columns of the picture are plain skin and also paint the back of the head, so a bald head is one flat tone
behind the ears. The viewer's eye, mouth and facial-hair menus do not apply to these three; face and beard are
chosen by seed or by deep link (`#asset=guard&shape=face:412,beard:3`). Heads were measured only from the front:
ears, the side and back textures, and how the 17 covered heads are built were not studied.

### Fourth pass: bodies measured, one mesh per person, someone realistic to play

**Measured** (`analysis/goldeneye_bodies.py`, 42 bodies, medians as fractions of the standing height). The bodies
are stored with the arms straight out and the legs laid sideways, so each bone's length and each part's thickness
can be read directly:

| | Game | Ours before | Ours now |
|---|---|---|---|
| Upper arm, forearm, hand (length) | 0.118, 0.130, 0.076 | 0.165, 0.145, 0.092 | 0.14, 0.145, 0.08 |
| Fingertips, arm hanging | 0.437 | 0.40 | 0.435 |
| Shoulder joint, neck joint, hip joint (height) | 0.76, 0.869, 0.534 | | unchanged |
| Chest, width by depth | 0.196 by 0.14 | 0.20 by 0.12 | 0.197 by 0.14 |
| Waist | 0.151 by 0.112 | 0.165 by 0.105 | 0.155 by 0.112 |
| Upper arm, forearm (thickest) | 0.065 to 0.074, 0.053 to 0.062 | 0.056, 0.046 | 0.066, 0.055 |
| Elbow, wrist | 0.046 to 0.050, 0.032 to 0.038 | | |
| Thigh, knee, shin (thickest) | 0.116, 0.086, 0.076 | 0.092, 0.064, 0.058 | 0.104, 0.08, 0.072 |
| Hand, length by width | 0.076 by 0.054 | 0.092 by 0.064 | 0.08 by 0.056 |
| Foot, length by width | 0.149 by 0.070 | 0.15 by 0.056 | 0.15 by 0.066 |

The earlier note that the arm bones "read too short" was wrong: the arms really are short, a third of the height
against the 0.44 of a real adult, with the forearm longer than the upper arm, and the limbs are thick. Our shoulder
pivot sits higher than the game's joint (0.80 against 0.76), so the arm is a little longer than the game's to put
the fingertips at the same height. The thigh is kept under the measured 0.116 so the two do not merge.

**One mesh per person.** A figure was one draw call per piece (29 for a soldier). Merging the pieces that share a
bone and a texture saved almost nothing, because nearly every piece already differs in one or the other. Instead
the pieces now stay out of the scene and are written each frame, already placed by their bones, into one geometry
with one group per texture (`batchFigure`, `fillBatch` in `app.js`). Blinking eyes and talking mouths stay separate.

| Draw calls, parked at the start | Before | After |
|---|---|---|
| A soldier alone | 29 | 16 |
| Depot | 1,277 | 885 |
| Castle | 812 | 560 |
| Village | 803 | 458 |
| Snow | 493 | 394 |
| Foundry | 204 | 120 |

**Someone realistic to play.** A world can name who the player is (`hero:` in `worlds.js`); the depot names a new
bare-headed, empty-handed adult (`agent`), so the player is the same height and build as the staff. Any world takes
`#hero=agent` (or `guard`, `worker`, `clerk`), and `#asset=depot&hero=hero` gives the cartoon hero back.

Checked: before and after pictures of the body from the front and the side; sit, type, work and walk on the new
measurements; all 69 clips posed on the new adult with no piece below the floor; the collision, hole and density
checks run on the batched figures; 30 s of walking and jumping in each of the five worlds with no errors; in the
depot as the adult, through the front door and down the corridor, the store switch and the vault plate both work.

Limits: the player's moves are still the cartoon set, so the adult jumps two metres and dives like the cartoon hero.
In the guard pose one hand sinks 1.5 cm into the deeper chest. Thickness was read as the widest span of each part,
which includes folds of clothing; hips could not be read reliably and were set by eye between waist and thigh.
GLB export was changed to write the pieces rather than the batch and was not re-run. The remaining draw calls are
props (each reacting thing is its own mesh) and one call per texture per person; a single texture sheet per person
would bring a person to one or two. Frame time was not measured on a phone.

## Not done

- Heads are not attached to bodies in the drawings (the body has a placeholder node for the head, and the game
  picks the pair at load). The root turn and height of a clip are decoded but not applied when drawing a pose.
- The 13 empty animation slots, the vehicle clips and the facial textures swapped at run time were not looked at.
  Only a few clips are identified by name (idle, walk, run, sprint and their unarmed versions); the rest are
  numbered. The playback rate was not established, so lengths are in frames.
- Two textures of 2,700 do not decode; three gun models have no header entry in the table that was searched.
- Level triangle counts come from classifying the compressed room blocks by their last command; a level whose
  rooms use a different layout would be under-counted (the multiplayer-only maps are not in the table). Room
  geometry was counted, not rebuilt.
- Texel density and texture repeats per polygon (measured for the other games) need the room vertex data paired
  with its display lists, which was not done.
- The repository linked as the starting point is a recompilation of the Xbox 360 edition of the game. It contains
  no asset exporter and cannot read the N64 cartridge, so nothing here comes from it. Formats were taken from the
  public N64 decompilation's source, read online.
