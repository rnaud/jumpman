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
- `worlds.js`: four test worlds (village, castle ruins, snow peak, lava foundry) assembled from the props, to judge the pieces together. Pick them under Object > Test worlds; each of a world's textures stays editable and the scene exports as one GLB.
- `cli.mjs`: batch PNG output.
- `analysis/`: the scripts behind ANALYSIS.md (need Python with numpy and Pillow).
- `vendor/`: three.js r187 (MIT).
