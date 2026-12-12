# Pocket Arcade

Choose a game, pick a character from your imported roster and tap Ready. All four games support landscape play and save your best score locally. A mouse substitutes for a finger on desktop.

| Game | Launch key | Controls |
| --- | --- | --- |
| Starbreaker | starbreaker | Drag horizontally anywhere to return the ball. Tap an upgrade between waves. |
| Echo Heist | echoheist | Swipe one step or tap to wait. Record your route on a plate. Your echo retraces it as you move. |
| Avalanche | avalanche | Hold the left or right side to carve. Hold both to tuck, then release to jump. Desktop uses the arrow keys. |
| Dungeon Chain | dungeonchain | Trace from the hero across adjacent tiles. Double back to undo, lift to dash. |

## How to play

**Starbreaker.** Aim with the edge of the paddle. A streak lasts until you return a ball. In waves two and five, hit the gold star on the third hit or later in a streak to uncover a timed bonus room. Clear the room in one serve for a heart. The third and sixth waves have moving guardians. On desktop, you can also steer with the arrow keys and choose powers with 1, 2 or 3.

**Echo Heist.** Reach the star in each of six vaults. Leave a recording on a lettered plate to unlock its gate on the same turn of your next trip. An echo stays on its plate after replaying the last step. A guard's next position is marked with an exclamation point. Wait to let it pass. Getting caught sends you back to the entrance with your echoes intact. Reset clears the current room's recordings.

**Avalanche.** Finish the 1,200 metre run before the snow catches you. Flags, rail grinds, ramps and ice tunnels add points and increase the gap. Steer in the air for a spin. Logs can be jumped, trees must be avoided and deep snow on the edges slows the board. The ghost on the purple board replays your fastest finish.

**Dungeon Chain.** Collect every key and reach the door within ten moves per floor. Trace horizontally, vertically or diagonally through one color of foe. Blasts clear neighboring foes. A dash ending beside any surviving foe costs a heart. Longer chains score more. Between floors, choose healing or an upgrade. Prism allows one color change per dash. Ward protects a dash that clears at least three foes.

## Native checks

From `native/`, launch a mode with `JUMPMAN_EXPERIMENT=echoheist cargo run --release -- bob` after importing your own game data. Substitute any launch key above. On a desktop, set `JUMPMAN_WINDOW=874x402 JUMPMAN_TOUCH=1` to check the landscape layout. Tap the results screen to restart. The boards use the same animated models as the character picker and share the enemy renderer with Relic Descent and Gem Clash.

The game reads the player’s imports at runtime. Super Mario 64 supplies the skyboxes, props and base cast. Mario Kart 64 adds item graphics and Frappe Snowland scenery. Banjo-Kazooie and Ocarina of Time add enemies and playable characters. Installed Smash fighters use the same roster and animation clips as the character picker. Missing optional imports leave the base game playable.

Run `cargo test --release --lib -- pocket:: mode_icons:: shell::retro:: shell::screens::tests::` for gameplay, touch and menu checks. The tests include complete routes, steering, two-finger input, pause, and cancellation.

## Saved for later

These are the four unbuilt ideas from the iPhone research. Each should have a playable gesture before adding progression.

- **Skyhook** — Hold to tether to the nearest lit anchor and release to fly along the tangent. Chain moving anchors across floating ruins and choose risky shortcuts for a perfect-release streak. Try 20–90 second runs.
- **Treasure Dive** — Steer with a drag, conserve oxygen past reefs and wrecks on the descent, then gather loot and outrun the awakened guardian on the way up. Bank rare finds for equipment. Try 1–3 minute dives.
- **Switchyard** — Tap junctions to route minecarts and tap carts to brake. Keep a miniature village supplied as bridges lift, tunnels hide carts and runaway trains cross the network. Try 2–5 minute shifts.
- **Pocket Peaks** — A climber runs automatically and reverses at walls. Tap to jump and tap again in the air for a second jump. Give each daily tower a secret route, a complete-coin challenge and a summit finale. Try 1–4 minute climbs.

Future shared ideas include a Pocket Arcade filter, portrait support where the layout benefits, daily seeds and cosmetics.
