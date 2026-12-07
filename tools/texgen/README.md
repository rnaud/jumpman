# N64 texture generator

Procedural N64-style textures and crude textured props. Three.js viewer plus a dependency-free generator.
Nothing here is derived from a ROM; the style numbers come from the measurements in [ANALYSIS.md](ANALYSIS.md).

## Run

    python3 -m http.server 8791 --directory tools/texgen     # then open http://localhost:8791

Pick a look (Mario 64, Mario Kart 64, Banjo-Kazooie, Ocarina of Time), an object and a material; every slider
regenerates live. Exports: the texture as PNG, the object as GLB (unlit material, vertex colours, nearest
filtering), or every material of the current look as a zip with a manifest.

## Batch, no browser

    node tools/texgen/cli.mjs --style bk --material all --count 3 --out out/bk --sheet
    node tools/texgen/cli.mjs --style oot --material brick,cobble --w 32 --h 64 --format i8 --out out/oot

Any generator parameter is a flag (`--scale`, `--contrast`, `--sat`, `--hue`, `--bevel`, `--grain`, `--dither`,
`--format rgba16|ci4|ci8|i4|i8|rgba32`, `--overlay moss|vines|grasstop|snowtop|grime|cracks --overlayAmount 0.5`, ...). `manifest.json` records the parameters, the wrap mode and, for grey
formats, the tint to multiply in.

## Files

- `core.js`: noise, the first 20 materials, overlays, colour ramps, N64 pixel formats.
- `materials2.js`: 37 more materials added after the inventory in [COVERAGE.md](COVERAGE.md). Add a material by adding an entry there.
- `texgen.js`: entry point (core plus all materials).
- `assets.js`: 17 props built from closed boxes, cylinders and blobs with baked vertex lighting.
- `app.js`, `index.html`: viewer (three-point filter shader, 320x240 option) and exports.
- `worlds.js`: hand-built test worlds (village, castle ruins, snow peak, lava foundry, depot) assembled from the props, to judge the pieces together. Pick them under Object > Test worlds; each of a world's textures stays editable and the scene exports as one GLB.
- `worldgen.js`, `worldgen.test.mjs`: worlds generated from a number, one kind per biome plus an indoor depot, and the check that plans a thousand of each. See [WORLDGEN.md](WORLDGEN.md).
- `cli.mjs`: batch PNG output.
- `analysis/`: the scripts behind ANALYSIS.md (need Python with numpy and Pillow).
- `vendor/`: three.js r187 (MIT).

## Surface behaviour, normal maps and walking

- **Movement, glow and shine.** Materials carry an `anim` hint (`meta.anim`, table in `materials2.js`): `scroll` and `scroll2` (texture slides, optionally with a second copy sliding another way and averaged in), `glow` (drawn at full brightness, ignoring vertex shading) and `shine` (fake camera-following reflection). These are the tricks the N64 games used for water, lava, waterfalls, lit windows and metal. The viewer plays them (Display > Animate); GLB exports carry them as `extras.n64` on each material, for the engine to apply. The exported GLB itself is static.
- **Normal maps.** Every texture also returns `normal`, built from the same height field (green up). The N64 had none, so this is an optional modern extra: preview with Display > Normal-map lighting, export with the Normal map button, `--normal` in the CLI, or the zip pack (`*_n.png`).
- **Explore on foot.** Test worlds have an Explore button: WASD or arrows, mouse look (click to capture the mouse, or drag), Shift to run, Space to jump, Esc to stop. Solid meshes block you, see-through cards (vines, bars, grass) do not, and lava sends you back to the start. Keyboard and mouse only: no touch controls.

## Geometry study

`GEOMETRY.md` holds the measured rules for how the four games build levels and props (flat shelves and cliffs, big
polygons, stretched textures, dark tinted vertex colours, bowls with a landmark) and how the test worlds compare.
`worlds.js` builds worlds from those rules: `terraces()` takes a map of digits for shelf heights.

## Characters, sprites, backdrops, more props

- **Characters** (`characters.js`): hero, villager, knight, robot, critter, built from rigid pieces as the games do
  (measurements in `GEOMETRY.md`). The ten with a skeleton play any of 65 animations in the viewer and act in the test worlds
  ([ANIMATION.md](ANIMATION.md)). GLB export is the modelled pose: each piece is its own node named after its bone, without animation tracks.
- **Props** (`props2.js`): signpost, lamp, torch, arch, wall with doorway, wall with window, wall corner, long
  bridge, pipe, chest, floating block, market stall, gravestone, bench, sprite tree, pickup.
- **Sprites.** Parts flagged `billboard` always face the camera (sprite trees, flames, pickups); in a GLB their node
  name ends in `_billboard` for the engine to handle.
- **Blob shadows** under props and characters, and **painted backdrops** (`w.sky(spec)`, material "Sky backdrop
  with hills"). Both are viewer-only and left out of GLB exports.
- **Blended ground.** `terraces({ blend: { spec, at(x, z) } })` fades a second texture in per vertex (paths, worn
  patches). GLB export keeps only the base texture.
- **New materials:** plain cloth, skin, fur, face decal, flesh, road marking (digits, arrow, grid, stop bar by
  seed), lantern, sky backdrop, tree sprite, flame sprite, pickup gem.
- **Normal-map lighting** now regenerates textures without their painted light (`flat: true`, `--flat` in the CLI),
  so relief is lit once, and adds a highlight and, on foot, a lamp carried at the camera.
- **Explore on foot:** C switches between first person and seeing your character; on touch screens the left side
  of the view moves, the right side looks, with Jump / View / Stop buttons.

## Characters and live worlds

- `anim.js` is the skeleton, the 65 procedural animations and the solver (see [ANIMATION.md](ANIMATION.md)).
- `characters.js` builds figures with the two recipes the games use (see [CHARACTERS.md](CHARACTERS.md)): `toon` for Mario 64 style and `folk` for Ocarina style.
- **Character shape sliders:** pick a character and change height, head size, build, belly, limb lengths, hands, feet, slouch, arm pose, stance and hair; the model is rebuilt from the new measurements.
- **Swappable features:** hair style, length and colour, facial hair, eyes, mouth, nose, ears, skin tone, outfit and its colours, and a "Random character" button.
- **Monsters** (`monsters.js`): ghost, chomper, spider, bat, biting plant, stone face, caterpillar, spiked beetle, slime, ember, spitter, digger, each with its own sliders, its own animations and its own way of behaving (`ai`; `brain` in `app.js`). The burr, ghoul, skeleton fighter and ogre are in `characters.js`.
- Test worlds are about 100 player heights across. The authored middle is surrounded by generated shelves and ramps (`grow` in `terraces`).
- Worlds declare things that live: `w.gem`, `w.npc`, `w.enemy`, `w.sign`, `w.mover` (lifts and doors). `app.js` runs them.
- `player.js` is the movement: turning arc, jump chain, long jump, backflip, side flip, wall kick, ledge grab, ground slam, crawl, punch, dive and belly slide, slide kick, swimming and ladders, with the numbers of the original in its own units. Carrying and throwing is in `app.js`.
- **Cheap variety:** `vary(asset, seed)` in `characters.js` makes a new individual of any character or monster from one number (size, proportions, features, colours); `{ vary: seed }` on a placed thing and `w.crowd(...)` use it in worlds; `#asset=slime&vary=27` shows one. Creatures have sides and fight each other, townsfolk run, guards defend, and beaten creatures come back after 30 s (CHARACTERS.md, twelfth pass).
- **Lived-in worlds** ([WORLDS.md](WORLDS.md)): what Mario 64, Ocarina and Banjo actually place in a level, counted, and the kit built from it. `props3.js` adds 68 props: coins, hearts, pots, tall grass, chests, prize blocks, posts, buttons and gates, springs, poles, fires, hens, birds, butterflies, fish, and a village, castle, snow and foundry kit. Worlds place them with `w.coins`, `w.breakable`, `w.pot`, `w.chest`, `w.prize`, `w.post`, `w.button`, `w.gate`, `w.spring`, `w.pole`, `w.fire`, `w.hen`, `w.flock`, `w.smoke`, `w.drop`.
- **GoldenEye, measured** ([GOLDENEYE.md](GOLDENEYE.md)): the grey, photo-sourced, interior end of the console. Textures, all 506 models rebuilt with their joints, 170 animation clips, level and placement numbers, from a local ROM with `analysis/goldeneye.py` and `analysis/goldeneye_models.py` (nothing from the game is stored), and what the generator should take from them.
- **Built from GoldenEye's numbers**: a grey 32x32 look (`ge`), 16 plate, panel, screen and sign textures (`materials4.js`), 17 box props with a picture on them and families of them by texture swap (`props4.js`), room colour as a vertex tint, doors that slide or wait for a switch, and a fifth test world, the depot, with rooms you walk into. Second pass: a realistic 7.6-head body (soldier, technician, clerk) whose head, hat and held thing are each picked by `vary`, a near-still idle and carry-aware walk for them, people posted at desks, consoles and doors, ceilings, and prop families applied to every world's crates, barrels, pots and banners.
- Worlds also declare `w.water` (deep enough to swim), `w.ladder` and `w.carry` (crates and barrels to pick up and throw).
