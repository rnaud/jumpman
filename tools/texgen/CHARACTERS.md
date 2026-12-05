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
| Flat colour or painted clothing | noisy cloth on every part | flat colour for `toon`; one graded colour for `folk` (see the seventh pass: the first `garment` was wrong) |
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
- **Paint.** Mario 64 style clothing is now truly flat colour (`flatcolor`). (Garments then carried painted light, creases, collar and
  belt: that was a mistake, undone in the seventh pass.) Armour is flat steel, not a rusty texture.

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

## Fourth pass: limb by limb

Each bone's lump of mesh was measured on its own: triangles, sides of a cross-section, rings along its length, taper,
whether its ends are closed, textures. Medians over 18 Ocarina townsfolk that share the standard 16-bone skeleton:

| Limb | Triangles | Share of model | Sides | Notes |
|---|---|---|---|---|
| Head | 71 | 17% | 8 | 5 to 6 textures (face, eyes, mouth, hair, ear); the richest part by far |
| Torso | 57 | 13% | 7 | 3 textures; as deep as wide (0.85) |
| Hips or skirt | 38 | 9% | 6 | a skirt is the hip bone's lump, not a separate object |
| Upper arm (each) | 18 | 8% the pair | 4 | |
| Forearm (each) | 16 | 8% the pair | 4 | |
| Hand (each) | 28 | 13% the pair | 4 | flat (0.64); costs more than the whole arm above it |
| Thigh (each) | 16 | 7% the pair | 3 | a triangular prism |
| Shin (each) | 20 | 9% the pair | 4 | |
| Foot (each) | 13 | 7% the pair | 3 | a wedge |

- **The skin bridges the joints.** A quarter to 40% of a limb's triangles have corners on two bones. There are no
  blended weights: every vertex belongs rigidly to one bone, and the triangles between two bones stretch as the joint
  turns. So limbs are open tubes sharing a ring at the elbow or knee, never capped lumps.
- **Triangles go where the eye goes:** head and hands take 30%, the four limb tubes of an arm and a leg under 20 each.
- Limbs carry 2 textures each, usually cloth above and skin or a cuff below.

Mario (about 750 triangles showing; the file holds 8 alternate heads for blinking and cap states):

| Piece | Triangles | Build |
|---|---|---|
| Head | 190 | one lump with cap, hair, nose, moustache and ears modelled; 4 textures, the only ones on him besides buttons |
| Torso / hips | 118 / 72 | round, 18 to 29 vertices in the widest ring |
| Upper arm | 36 | 5-sided, 4 rings, both ends open |
| Forearm | 28 | 5-sided, far end closed |
| Fist | 46 | the most detailed limb piece |
| Thigh / shin | 30 / 20 | 5-sided, both ends closed |
| Shoe | 26 | |

Mario's limbs are separate rigid pieces pushed into each other with no shared vertices; Toad (316) and Koopa (360)
are built the same way, with the head again taking a third of the budget.

Applied to the builders:

- Ocarina recipe: arms are two 4-sided tubes that share the elbow ring, tilted half way round the bend, so a bent
  arm has no gap and no caps. Thigh and shin share the knee ring. Head 64 triangles (8 sides, 5 bands), trunk 60,
  hips 36, upper arm 20, forearm 16, hand 26, thigh 20, shin 16, shoe 25.
- Closed ends are now fans, not rings of zero-area triangles.
- Totals fell from 840-1,130 to 520-740 for Ocarina-style figures (hair, props and trim account for what remains
  above 400), and the Mario-style hero is 745 against Mario's 750.

## Shape sliders

The viewer shows a "Character shape" panel for every character: height (taller is lankier: head and girth stay),
head size, build, shoulders, belly, leg length, arm length, limb thickness, hands, feet, slouch (Ocarina recipe),
arms out, elbow bend, stance, and a hair style. They change the recipe's measurements, so the figure is rebuilt, not
stretched. `build(seed, shade, tweaks)` takes the same values in code, and a link can carry them:
`#asset=villager&shape=height:1.4,belly:2,hair:cap`.

## Fifth pass: faces, blinking, joints that bend

An error in the study itself came first. The renders of the original models used to compare against ignored each
texture's wrap setting and tiled everything. The models clamp or mirror most textures, so their faces came out
scrambled. With clamp and mirror honoured, the real construction of a face is plain to see:

- **The head is plain skin.** In Mario 64 it is a flat colour; in Ocarina an 8x8 texture.
- **Each eye is its own texture** on a small patch of the head: 32x32 for one eye in Ocarina, mirrored for the
  other; 32x32 for the pair in Mario 64. The texture's border is skin, and clamping stretches that border over
  whatever the patch does not cover.
- **The mouth is another**, 32x16 in Ocarina. Moustaches, sideburns and brows are further patches.
- **Blinking swaps the eye texture.** Mario carries eight eye textures: open, half closed, closed, looking four ways, dead.

One 32x32 face texture stretched over the whole head, as we had, gives an eye about 8 texels. A texture per eye
gives it 32. That is most of why the originals' faces read so clearly at this resolution.

Applied:

- Three face materials: `faceskin`, `eye` (one eye, drawn open, half or closed, in a cartoon, storybook or enemy
  style) and `mouth`. The two front panels of the head at eye height carry the eye texture, mirrored; the two below
  carry the mouth. Slot 3 of a character is the head's skin and its last two slots are the eye and the mouth.
- The viewer generates the closed eye too and swaps it in for a moment every few seconds.
- **Elbows and knees bend in the walk.** A forearm or shin is carried round by the limb above, then folded about its
  own joint. In the Ocarina recipe the ring of vertices at the joint stays with the upper limb while the rest of the
  tube turns, so the skin stretches across the joint with no gap, as the originals' rigid-per-vertex skins do. In
  the Mario recipe the forearm and fist turn as rigid pieces.

## Sixth pass: shoulders, swappable features, monsters

**Shoulders.** Arms used to hang beside the trunk as separate capped lumps, so they read as floating. In the
originals the trunk's top ring reaches out over both arm joints and the arm grows out of it. The Ocarina recipe's
trunk now has a shoulder ring as wide as the joints plus most of an arm's thickness, with the arm's top sunk inside
it; the Mario recipe's arm starts inside the body under a round shoulder.

**Swappable features.** Every humanoid can change, from the panel or from code (`build(seed, shade, tweaks)` for the
shape, `restyle(character, tweaks)` for the textures):

- hair style, length and colour; facial hair (moustache, goatee, beard, long beard)
- eye style (cartoon, storybook, glare) and colour; mouth style; nose (none, round, wedge, long); ears (none, round, pointed)
- skin tone
- outfit (work clothes, tunic and leggings, dress, robe, armour, shirt and overalls, rags), which changes both what is
  built (skirt or trousers, sleeves) and what it is painted with, plus its main, second and trim colours

A link can carry all of it: `#asset=woman&shape=outfit:robe,hair:hood,skinColor:8cbf80,eyes:2`.

## Seventh pass: clothing textures

The first `garment` texture painted a collar, a belt, a row of motifs, a hem, creases and a front light into one
image and wrapped it round the trunk, the arms and the skirt alike. That came from reading the originals' clothing
through the renderer bug fixed in the fifth pass: with every texture tiled instead of clamped or mirrored, small
swatches repeated into busy bands that are not there. It showed on our figures as blotches on sleeves and shoulders
and motifs across the middle of skirts.

Read again with the right wrap modes, the townsfolk's clothing textures are:

- **Tiny and nearly plain.** 8x8, 8x16 or 16x16 texels of one colour, lighter at the top and darker at the bottom,
  clamped up and down. Shirts, bodices, trousers, skirts and sleeves all use these. Skin is the same kind of swatch.
- **Decoration is a separate texture on its own few triangles.** A 32x32 motif band, repeated sideways and clamped
  up and down, sits on the 27 triangles of the townswoman's hem and nowhere else. A buckle, a row of buttons, an
  apron patch each have their own small clamped texture. One 16x16 swatch of three dark vertical bars turns up on
  several people.
- **No painted folds, light or shadow.** Shape and vertex shading do that.

So `garment` is now one graded colour with nothing else. `kind: 1` adds vertical bars, `kind: 2` a motif band along
the bottom edge (wave, square knot or lozenges, by seed; 64x64 so the band has the texel density of the original's
separate 32x32 patch), `kind: 3` two plain lines along the bottom. Only skirts and robes use the hem kinds, so the
band can only land on a hem. Belts are no longer paint: an outfit can ask for `belt`, a ring of 12 triangles in the
trim colour. Collars and cuffs were already their own pieces. The outfit picker gains a striped shirt.

**Hair** had the same fault: the noisy `fur` texture. It is now `hair`, one colour that darkens towards the tips with
a few soft strands and a band of shine. Short hair is one cap with a lower hairline and a fringe (the separate
sideburn lumps read as dark shards and are gone); the locks beside a long-haired face are flat and sit against the
hair behind instead of standing off the cheeks as spikes.

**Folded arms.** An arm can now `turn` about its own length, so a bent forearm crosses the body. The townswoman's
arms used to lean inward from the shoulder to bring her hands together, which tucked her elbows into her waist; now
the upper arms hang slightly out and the forearms turn in.

Not done: buckles, buttons and apron patches as their own textured pieces; the carpenter's bare chest under an open
vest; striped socks.

## Eighth pass: quality audit

Looked at in motion, the figures had holes you could see through, legs that swung out through skirts, and an elder
whose beard covered his mouth. The causes, and what was done:

- **Fan ends were not closed.** A loft's "closed" end was a ring one centimetre across, so every fan (soles, crowns,
  shoulders, the block's top) had a pinhole and a hairline gap between each pair of its triangles. A closed end is now
  a single point.
- **Open tube ends.** Wrists, ankles, shoe tops, the Mario recipe's elbows and glove cuffs were open tubes pushed into
  each other; from some angles you looked straight in. They now end in a point inside the neighbouring piece.
- **Open by design.** Hair shells, collars, cuffs, boot tops, belts, sashes, the breastplate and tabard, skirts,
  beards, sticks and the monsters' cone teeth and spikes are open sheets. They are now drawn from both sides (what the
  console does with culling off), so their insides are never holes.
- **Monster jaws** had a gap between the rim and the mouth lining; the beetle's rim stood off its dome; the plant's
  stalk was open underneath.
- **Skirts.** Legs under a skirt now take strides short enough to stay inside the hem, bend the knee less, and cannot
  stand wider than the hem.
- **Faces.** The beard grew from under the nose and hid the mouth; it now grows from the jaw, with a moustache above
  the mouth. The wedge nose was a long spike and is now a small pyramid. Thumbs were thorns and are now stubs. Cuffs
  and anklets were loose rings and now hug the limb. The hair cap no longer covers the cheeks.
- **A crash**: switching to a figure whose texture slot became an eye after being something else threw an error.

**The audit tool.** Open the page with `#audit` and every inside face is painted magenta. `__texgen.audit(name, tweaks)`
in the console walks a figure through six moments of its stride, looks from 24 directions (all round, above, below)
and counts magenta pixels, returning the worst views as links. Run over all 17 figures, and over the seven humanoids
with every outfit, hair style, beard and four extreme slider settings (185 runs): every figure as shipped, every
outfit, hair style and beard shows at most a handful of stray edge pixels per view. `#phase=1.5` freezes the walk at
that moment and `#t=3.3` the clock, for looking at one frame.

Still open: extreme slider settings (very short with a huge head, arms raised with elbows fully bent) leave small
leaks at elbows and hips; limbs can still pass through the trunk or each other in a stride, since nothing checks
for that; the baggy trouser top on the carpenter has a jagged lower edge.

## Ninth pass: hands

Our hand was a four-sided mitten ending in a point with a cone for a thumb. The townsfolk's hands (26 to 28 triangles,
18 or 19 vertices, about half as thick as they are broad) are built differently:

- **A flat palm** that widens from the wrist.
- **The four fingers as one flat block**, bent at the knuckles towards the palm, ending in a blunt edge. On several
  figures this block has its own 16x16 texture: skin with three dark vertical lines. Those lines are what make it
  read as four fingers. (This is the "three dark bars" swatch that the seventh pass took for a clothing texture.)
- **The thumb as its own wedge** of three or four triangles off the side of the palm near the wrist, with a clear
  notch between it and the fingers.
- A working fist (the carpenter) is the same pieces with the finger block folded right under.

`handOf` now builds that: one slab of 28 triangles for palm and fingers, bent at the knuckle line (`curl`, 0.5 radians
unless the figure says otherwise), and a closed three-sided thumb, 36 triangles in all. The new `hand` texture is
plain skin in its top half and the finger lines in its bottom half, so the hand needs no extra texture slot. The
Mario-recipe figures keep their ball fists.

Not done: a separate finger texture.

## Tenth pass: a skeleton, animations, and the leftovers

The hero, sprout, robot, carpenter, townswoman, elder, guard and ghoul now have a skeleton and 58 procedural
animations; see [ANIMATION.md](ANIMATION.md). With that:

- **Hands that hold.** The elder's staff and the guard's spear and shield sit in the palm and move with the hand
  (`curlR`/`curlL` fold the finger block round the shaft; the carpenter's fist is `curl: 1.35`). A slash, chop or
  thrust aims the held thing; clips that need both hands put it away.
- **Buckle and buttons** are their own small pieces with their own texture (`fitting`: left half a buckle, right half
  a button), placed on the surface of the belt and the chest. The carpenter has three buttons; any outfit with a belt
  gets the buckle.
- **The carpenter's trouser top** ends in a rim that covers the tops of the thighs, instead of a narrower one that
  the thighs cut through, and its waistband follows the belly.
- **The striped shirt outfit stays**: with the buckle on its belt it reads as a shirt and trousers.
- **Collision check.** `__texgen.collide('villager')` plays every animation and reports where a piece passes into
  another (deeper than as modelled), where an open piece such as a skirt cuts through one, and what goes under the
  floor. `__texgen.audit(name, tweaks, clips)` runs the inside-face check over any animations.

## Eleventh pass: enemies that differ, and the moves that were missing

Monsters got joints, their own animations and their own behaviour (table below); a slime, an ember, a spitter, a
digger, a skeleton fighter and an ogre were added. The player got the moves the tenth pass listed as missing: dive
and belly slide, slide kick, punch, crawl, carrying and throwing, swimming, ladders, idle fidgets (see
[ANIMATION.md](ANIMATION.md)). Mouths move in talk. A spear in a thrust is tucked under the arm, where it used to
run through the forearm. The forearm is drawn from both sides, as the upper arm is.

## Twelfth pass: many of each, and a world that fights itself

**One number makes an individual.** `vary(asset, seed)` picks every measurement from the asset's own sliders. A
person also gets a hair style, beard, hat, palette and clothing colours from the swap lists. A creature gets its
whole colour turned to any hue; a humanoid enemy only shifts a little, so a ghoul still reads as a ghoul. The same
seed gives a different look to each kind. In the viewer the Random button does this, and `#asset=slime&vary=27`
links to one. In a world, `put(..., { vary: seed })` places one, the scatter lists pass a seed for every enemy, and
`w.crowd(names, count, layer, options)` drops a crowd of different people on a terrain layer in one line.

**Sides.** Each kind has a side: undead (ghoul, skeleton, ghost), ogre, town (guards), plant (snapper, spitter),
beast (everything else). Lava embers and stone blocks take no side. A creature goes for the nearest thing of
another side within 8 m, and for the player unless a rival is clearly closer. The same rules apply as against the
player: armour, a shield and a shell stop a blow, a spitter's shot hits whatever it was aimed at, and a creature has
the same hit points.

**Townsfolk and guards.** People with no weapon run from any enemy within 4.5 m and walk home afterwards. A guard
placed with `fights: true` talks like anyone else until an enemy comes near, then fights it.

**Coming back.** Anything beaten returns to where it was placed after 30 s, once the player is more than 14 m
away, so a world never empties.

Checked by leaving each world alone for a minute with the player parked: no errors, creatures of different sides
beat each other, a guard beat a caterpillar in about 4 s, a villager ran from a critter and walked back, the
caterpillar returned after 30 s.

Limits: fights are not balanced (a village guard can lose to three beasts); a hurt guard does not heal until it is
beaten and returns; creatures of one side never quarrel; there is no sound.

## Thirteenth pass: a realistic body

Soldier, technician and clerk: the Ocarina recipe at an adult's 7.6 heads, with a hat and a held thing picked apart
from the head, a near-still idle and a walk whose arm swing depends on what is carried. Measurements, what `vary`
chooses for them, the four post clips (sit, sit and type, work at a console, stand guard) and the limits are in
GOLDENEYE.md under "Second pass". Deep links: `#asset=guard&shape=hat:peaked,held:radio`, `#asset=clerk&clip=desk`.

Their faces are one painted 32x64 picture each (`realface`), generated from positions and tones measured on
GoldenEye's heads: see GOLDENEYE.md, "Third pass: faces". `#asset=guard&shape=face:412,beard:3`.

Chest, waist, limb thickness and arm length were then set from the game's 42 bodies, every figure became one mesh
with a draw per texture, and the depot got a realistic adult to play (`#hero=agent`): GOLDENEYE.md, "Fourth pass".

## Monsters

35 monsters from the two games were measured. They are far smaller than people:

| | Triangles |
|---|---|
| Keese, Guay, Peahat, Thwomp, Biri | 36 to 46 |
| Boo, Bully, Swoop, Deku Baba, Whomp, Leever | 50 to 62 |
| Scuttlebug, Octorok, Like Like, Bub | 76 to 92 |
| Tektite, Chain Chomp, Piranha Plant, Skulltula, Spiny, Wiggler's head | 116 to 153 |

- **A monster is one lump that is mostly a face, plus one simple idea:** flat wings, stick legs, a jaw, a stalk, a
  row of identical segments.
- **Round bodies are often not modelled at all.** Bob-omb, Bully and the snowman draw their body as a sprite that
  faces the camera.
- **Legs and wings are nearly flat.** A Scuttlebug leg is two triangles; a Keese wing is a card with the membrane
  painted on.
- **Faces are paint** on Boo, Thwomp and Whomp, a single eye texture on Chain Chomp and Octorok.
- **Teeth and spikes are real triangles** where they break the outline (Chomp, Spiny), paint where they do not.

`monsters.js` builds twelve body plans this way, each with its own sliders. Each is a small tree of joints with
its own animations (see [ANIMATION.md](ANIMATION.md), "Creatures"), and each behaves in its own way in the worlds:
what it does, and what you have to do about it, is what tells one enemy from another in the games.

| Monster | Plan | Triangles | Animations | What it does | How to beat it |
|---|---|---|---|---|---|
| Ghost | one lump, painted face, floats | 116 | 6 | comes for you only while your back is turned; hides its face when you look | land on it while it is coming |
| Chomper | a ball cut into two jaws, cone teeth | 138 | 7 | rears back, then hurtles in a straight line; dizzy if it misses | step aside, land on it |
| Spider | small body, stick legs | 162 | 8 | gathers itself and leaps at you | land on it between leaps |
| Bat | body and two flat wings | 82 | 6 | circles overhead, dives through you and climbs away | jump on it as it dives |
| Biting plant | stalk, flat leaves, jaws | 149 | 5 | asleep until you are near, then snaps at what is in front of it | from above or behind |
| Stone face | a bevelled block, face all texture | 58 | 5 | hangs in the air, falls on whoever walks under it, rises again | cannot be beaten: walk under after it falls |
| Caterpillar | head and a row of segments with shoes | 220 | 5 | wanders; charges head down when it sees you | land on it |
| Spiked beetle | a shell on four feet | 188 | 6 | spikes: landing on it hurts; pulls into its shell | a ground pound beside it flips it; then land on it |
| Slime | one lump | 91 | 6 | hops after you; takes two landings and shrinks after the first | land on it twice |
| Ember | a flame with eyes | 96 | 3 | out of sight, then leaps high and falls back; burns from every side | cannot be beaten: time your way past |
| Spitter | a seed pod in the ground | 134 | 7 | shoots from a distance, ducks into the ground when you walk up | jump onto it from further off |
| Digger | a mole in a mound | 155 | 8 | tunnels to you as a moving mound, bursts out and snaps, dives again | land on it while it is up |

Three more are built as characters (`characters.js`):

| Enemy | Plan | Triangles | What it does | How to beat it |
|---|---|---|---|---|
| Burr | a face with two loose shoes (Mario 64 recipe) | 297 | wanders, runs at you | land on it: it is flattened |
| Ghoul | Ocarina recipe, stick limbs | about 600 | shambles after you and swipes | land on it |
| Skeleton fighter | a ribcage on a spine, helmet, sword and shield | 718 | keeps its shield up, when landing on it does nothing; drops its guard to strike | land on it after it strikes, twice |
| Ogre | a barrel on short legs, a nailed club | 720 | slow; its club reaches far | three landings |

Eyes are the `eye` texture on a shallow bump whose rim is the body colour. The village has the burr, caterpillar,
plant, beetle, slime, spitter and digger; the castle the ghoul, ghost, bat, spider, skeleton and an ogre; the snow
world the stone face, an ice slime, spitters and white ogres; the foundry the chomper, embers and fire slimes.

## What still differs

- The walk is one generated cycle (swing plus a fold at elbow and knee). The originals have authored idle, walk, talk and attack cycles.
- Ocarina-style figures still run 520 to 740 triangles against roughly 400, and our monsters about 60 to 220 against 40 to 150.
- Enemies have no sounds of their own and no warning marks; the skeleton and the ogre are 720 triangles, which is a boss's budget in the games.
- Thighs and feet keep 4 and 5 sides where the originals get away with 3.
- Eyes blink, but mouths do not move when a character talks, and there are no other expressions.
- Ocarina skin tones in the reference renders look yellow-green: the exported models seem to lack the tint the game applies, so skin colour was not compared.
