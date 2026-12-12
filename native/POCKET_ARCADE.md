# Pocket Arcade

Choose a game, pick a character from your imported roster and tap Ready. All four games support landscape play and save your best score locally. A mouse substitutes for a finger on desktop. Tap the results screen to play again.

| Game | Launch key | Touch controls |
| --- | --- | --- |
| Avalanche | avalanche | Pick a peak and board. Hold either side to steer. Hold both to tuck, then release to jump. |
| Dungeon Chain | dungeonchain | Trace from the hero across adjacent tiles. Double back to undo, lift to dash. Tap the charged skill on the left. |
| Echo Heist | echoheist | Swipe one step or tap to wait. Tap Record on a plate to leave an echo. |
| Starbreaker | starbreaker | Tap to serve, drag horizontally anywhere to return the ball. Tap an upgrade between waves. |

## Avalanche

Race three rivals down Sunrise Pass (1,200 m), Glacier Bowl (1,500 m) or Nightfall (1,800 m). Watch the snow gap at the bottom. A crash costs speed and ten metres of breathing room. Steer around trees, jump over logs and hold a turn in the air to land a spin or double spin.

Commit to a side before each fork. The rail offers a safe speed boost. On the express side, clear the log and pass through the second gold arch without crashing to skip 18 metres. The purple board replays your fastest finish on that peak.

Carver turns quickly. Finish one peak to unlock Jet for faster tucks and a second distinct peak to unlock Cloud for longer jumps. Tap the board name to cycle through your collection. On desktop, 1–3 select a peak and the arrow keys steer and tuck.

## Dungeon Chain

Find every key and reach the door in ten moves per floor. After the opening floor, the next seven layouts change each run. Trace horizontally, vertically or diagonally through foes of one color. Blast tiles clear nearby foes. Landing beside a surviving foe or in a guardian's marked attack costs a heart. Chains damage the guardians on floors 3, 6 and 8. Defeat them before entering the door.

Change colors between consecutive attacks to trigger a reaction. Red and blue grant a shield, blue and violet grant a move, and red and violet deal two extra damage and award 300 points. Defeating four enemies charges a character skill.

| Hero | Skill |
| --- | --- |
| Mario | Mix all colors in one dash |
| Bowser | Clear adjacent foes |
| Link | Block two hits |
| Young Link | Gain two moves |
| Banjo | Recover two hearts |
| Smash fighters | Double damage and chain score for a dash |

Between floors, rest for three hearts, take free equipment or spend six gold for the other offer and a heart. Prism allows one color change per dash, Ward protects chains of three kills, Boots add two moves per floor, Fang heals on four kills, Orb doubles charge and Crown doubles chain points. Equipment lasts until the run ends.

## Echo Heist

Reach the star in each of nine vaults. Record a route on a lettered plate. Your echo repeats one step per turn and holds the plate at the end of its route. Up to three recordings move together. The number on a gate counts down to opening. Wait for a guard to pass or ride a moving platform by waiting on it.

Undo rewinds your current route by one turn. Getting caught returns you to the entrance with your recordings intact. Reset or re-enter a vault to start it over. The map tracks cleared vaults and gold medals for the run. The Gallery opens two paths. Clear both wings to unlock the Crown Vault.

Every step and wait counts toward par, including the routes you record. Collecting a time shard adds six turns to the gold target. On desktop use the arrows to move, Space to record, 1 to undo and 2 to reset.

## Starbreaker

Aim with the paddle edges and break wooden barriers to open bank shots. Catch gold drops for five seconds of double damage. Avoid red attacks from the three-phase guardians on waves 3, 6 and 9. A streak lasts until a paddle return. On waves 2, 5 and 8, break the star on the third hit or later in a streak to unlock a 12-second bonus room. Clear it in one serve to earn a heart.

Choose from eight upgrades across nine waves. Ember and Storm combine into Firestorm for stronger secondary hits. Fork and Ghost form Phantom Fork to split more frequently. Frost and Anchor form Ice Wall to convert red attacks into a damage boost. On desktop use the arrows to steer and 1–3 to choose an upgrade.

## Native checks

From `native/`, launch a mode with `JUMPMAN_EXPERIMENT=echoheist cargo run --release -- bob` after importing your own game data. Substitute any launch key above. Set `JUMPMAN_WINDOW=874x402 JUMPMAN_TOUCH=1` for the phone layout. Set `JUMPMAN_ARCADE_SEED=42` to reproduce Dungeon Chain floors and Starbreaker drafts.

The game reads the player’s imports at runtime. Super Mario 64 supplies skyboxes, props and the base cast. Mario Kart 64 adds item graphics, floor tiles and Frappe Snowland scenery. Banjo-Kazooie and Ocarina of Time add enemies and playable characters. Imported Smash fighters use the roster and animation clips from the character picker. Check each game with the available imports, then use `JUMPMAN_MISSING_GAMES=oot,mk64,bk,ssb64` with the base character to exercise fallbacks. Never package imported data with the app.

Run `cargo test --release --lib -- pocket:: experiments::foes:: mode_icons:: shell::retro:: shell::screens::tests:: shell::tests:: fresh_start_tests::` for race finishes, generated dungeon routes, vault gold targets, full wave clears, touch controls, pause and menu checks.

## Saved for later

These are the four unbuilt ideas from the iPhone research. Each should have a playable gesture before adding progression.

- **Skyhook** — Hold to tether to the nearest lit anchor and release to fly along the tangent. Chain moving anchors across floating ruins and choose risky shortcuts for a perfect-release streak. Try 20–90 second runs.
- **Treasure Dive** — Steer with a drag, conserve oxygen past reefs and wrecks on the descent, then gather loot and outrun the awakened guardian on the way up. Bank rare finds for equipment. Try 1–3 minute dives.
- **Switchyard** — Tap junctions to route minecarts and tap carts to brake. Keep a miniature village supplied as bridges lift, tunnels hide carts and runaway trains cross the network. Try 2–5 minute shifts.
- **Pocket Peaks** — A climber runs automatically and reverses at walls. Tap to jump and tap again in the air for a second jump. Give each daily tower a secret route, a complete-coin challenge and a summit finale. Try 1–4 minute climbs.

Future shared ideas include a Pocket Arcade filter, portrait support where the layout benefits, daily seeds and cosmetics.
