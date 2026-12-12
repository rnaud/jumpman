# Pocket Arcade

Choose a game, pick a character from your imported roster and tap Ready. All four games support landscape play and save your best score locally. A mouse substitutes for a finger on desktop. Tap the results screen to play again.

| Game | Launch key | Touch controls |
| --- | --- | --- |
| Avalanche | avalanche | Pick a peak and board. Hold either side to steer. Hold both to tuck, then release to jump. |
| Dungeon Chain | dungeonchain | Trace from the hero across adjacent tiles. Double back to undo, lift to dash. Tap the charged skill on the left. |
| Echo Heist | echoheist | Swipe one step or tap to wait. Tap Record on a plate to leave an echo. |
| Starbreaker | starbreaker | Tap to serve, drag horizontally anywhere to return the ball. Tap an upgrade between waves. |

## Avalanche

Choose an event and use the arrows below it to switch mountains or cups. Tap the board name to cycle through unlocked boards. Hold a side below the selectors to start. On desktop, 1–5 select an event and the left and right keys control the board. A retry keeps your last setup.

### Riding

- Hold a side to carve. Release to coast, or press the opposite edge to reverse a slide. Ice carries you farther into a turn. The board accelerates on steep ground and slows in deep snow.
- Tuck with both thumbs for speed. Release to jump as the cue turns blue. A ramp launches you automatically. On the ground, line up the board with a rail to grind.
- In the air, hold a side to spin. Let go when the indicator reaches a blue zone and stay balanced through touchdown. One rotation takes half a second. Two take a second and usually need a ramp or extra hang time. A rough landing breaks your streak. Landing sideways causes a wipeout.
- Choose a side before the split. To open a secret pass, enter the gold star arch, jump the log and aim through the second arch without crashing. This skips 17 metres and grants a boost. The other trail offers a grind and a flag.
- The snow gap measures how much room you have left. Crashes cost speed and seven metres of that gap. Keep moving or the avalanche ends your run.

### Events

Race three rivals for first, chase a best-run ghost in Trial, or score with grinds and clean spins in Tricks. Survival removes the last rider when the leader reaches 32%, 61% and 86% of the mountain. The survivor must reach the finish.

The Alpine Cup visits Frost Peak, Fern Falls and Ember Run. The Eclipse Cup visits Ember Run, Ghost Ridge and Sky Isles. Places earn 9, 6, 3 or 0 points. Standings use riders' positions when you finish, with a caught player placed last. Tap between legs to continue. Final-leg order breaks ties. A new cup starts at leg one.

| Mountain | What to watch | Trial | Tricks | Challenge |
| --- | --- | --- | --- | --- |
| Frost Peak | Ice cave, storms and collapsing bridge. Stay centered above 22 m/s or jump. | 41 s | 900 | Grind 3 rails |
| Ember Run | Glowing vents and lava rivers | 55 s | 1,200 | Clear 4 rivers |
| Fern Falls | Waterfalls, trees and grindable roots | 54 s | 1,500 | Ride 4 roots |
| Ghost Ridge | Roaming ghosts and moving platforms that turn red before vanishing | 64 s | 1,700 | Find 2 secret passes |
| Sky Isles | Floating islands and long jumps | 60 s | 2,200 | Land 3 spins |

### Riders and unlocks

Mario has balanced handling, Bowser has greater speed and slower turns, Link grips better, Young Link turns faster, Banjo stays airborne longer and Smash fighters get a wider landing window.

Carver turns quickly. Finish one peak to unlock Jet for faster tucks with less grip. Finish two different peaks to unlock Cloud for higher jumps at a lower cruising speed. After two peaks, win a cup or complete three different mountain challenges to unlock Raptor for strong grip and forgiving landings.

Finish a run to save its mountain challenge and records. Previously earned board unlocks carry over. The new courses keep their own ghost times. Cup standings last for the current cup.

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
