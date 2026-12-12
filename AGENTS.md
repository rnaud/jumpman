# Project requirements

- Focus on the Rust/Bevy native version (`native/`). The Three.js browser version (`src/`) is frozen: do not develop, fix or test new features there. Do not delete it unless the user asks.
- Reuse shared asset exports where possible and verify the native build with appropriate checks (`cargo test`, desktop run, iOS simulator).
- Every new minigame must reuse assets from **every supported ROM the player has imported**. Build around the shared character roster and existing exports from Super Mario 64, Mario Kart 64, Ocarina of Time, Banjo-Kazooie and Super Smash Bros. 64. Use imported characters, enemies, scenery, props, items or audio during play. Menu art alone does not count.
- Load those assets at runtime from the player's data directory. Keep the minigame playable with only the required import, and use fallbacks only for missing or incompatible assets. Verify gameplay with all available imports and with optional imports disabled.
- If something cannot be completed or tested, explicitly report that limitation.
- After verifying completed work, commit the requested changes and push to `origin/main` unless the user explicitly asks otherwise. Leave unrelated edits out and never force-push.
- API keys for image generation and similar tasks live in `~/projects/.env` (variables `OPENAI_API_KEY`, `GEMINI_API_KEY`). Load them from that file at run time; never print, log, commit or paste the values. OpenAI image generation: use `gpt-image-2` (`gpt-image-1` is not available on this account); list what the key can use with `GET /v1/models`.
- No app may bundle ROM-derived game data, the Mac app included: `native/package-mac.sh` builds the audited data-free BYOR app by default (`LOCAL_BAKED=1` is a developer-only opt-in that must never be installed or shared). Game data comes from the user's own ROM import into their data dir.
