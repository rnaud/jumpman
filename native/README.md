# Jumpman native (Rust / Bevy)

A Rust port of the TypeScript game. `jumpman-sim` (`sim/`) is the engine-free simulation (f64, bit-compatible
with the TS original); the `jumpman` crate (`src/`) is the Bevy 0.20 app that renders, plays audio and
runs menus/progression on top of it. Method, stage table and open TODOs: [PORTING.md](PORTING.md).

## Build and run

```sh
export PATH=/opt/homebrew/opt/rustup/bin:$PATH   # if rustup is from Homebrew
cd native
cargo run --release                      # title screen
cargo run --release -- bob --act 2 --entry WARP_NODE_0A
cargo run --release -- --list            # course ids
./package-mac.sh                         # -> target/Jumpman.app (open it)
```

CLI: `<course> [--act N] [--area N] [--entry NODE] [--push] [--experiment NAME] [--list]`; short names
`kokiri`, `dungeon`, `shop`, `link` map to the Zelda courses. A CLI course or any headless hook skips the title.

### Assets
The game reads the checked-in `../assets` (SM64 export, audio, UI art) and `../public/models`. The root is
resolved in order: `JUMPMAN_ASSETS`, `Jumpman.app/Contents/Resources/assets`, `assets/` beside the executable,
`../../../assets` from `target/{debug,release}`, the compile-time checkout, `./assets`.
`package-mac.sh` also bundles the ROM importer (`Contents/Resources/byor-src`, ~117 MB; `JUMPMAN_NO_IMPORTER=1` skips it), so Settings > OPTIONS shows ROM IMPORT (imports go to `~/Library/Application Support/Jumpman` and win over the baked-in assets; absent or incomplete data falls back to them). `BYOR=1 ./package-mac.sh` builds the data-free `Jumpman-BYOR.app` instead (`byor/package-byor.sh`, audited).
`package-mac.sh` bundles the whole tree (~380 MB), `public/models` and an icon made from `public/icon-512.png`;
`JUMPMAN_BUNDLE_COURSES=bob,ccm` bundles only those courses; `JUMPMAN_ICON=x.icns` overrides the icon.
Saves and `settings.json` live in `~/Library/Application Support/Jumpman/` (`JUMPMAN_SAVE_DIR`,
`JUMPMAN_CONFIG_DIR` redirect them; Linux `~/.local/share/jumpman`, Windows `%APPDATA%\Jumpman`).

### Env hooks (selection)
| Variable | Effect |
|---|---|
| `JUMPMAN_COURSE/ACT/ENTRY`, `JUMPMAN_EXPERIMENT` (`dimensions god runner hundred diorama race shrink planet swarm relic gate halls kart`), `JUMPMAN_CHARACTER` | start state |
| `JUMPMAN_EXIT_AFTER=<s>`, `JUMPMAN_SCREENSHOT=<png>`, `JUMPMAN_WALK=1` | headless smoke / screenshot (saved 1 s before exit) |
| `JUMPMAN_SCREEN=title\|pause\|courses\|settings\|controls\|slots\|gameover\|play`, `JUMPMAN_TAB=modes\|levels`, `JUMPMAN_SHELL_SCRIPT` | force a menu (and the hub tab) / inject menu commands (`start`, `back`, `tab:levels`, `xp:<mode key>`, `course:<id>`, `open:<screen>`, `move:<dir>`, ...) |
| `JUMPMAN_FLOW=selector\|result\|gameover\|bonus\|death\|star` | progression screens |
| `JUMPMAN_INTRO=1`, `JUMPMAN_CREDITS=1` | start the classic intro (Peach letter, warp-pipe jump) on castle grounds / force the classic credits roll after the ending (both also follow the "Classic SM64 extras" setting) |
| `JUMPMAN_DEBUG=1`, `JUMPMAN_DEBUG_LOG=<n>`, `JUMPMAN_FRAME_LOG=1` | debug panel / state log |
| `JUMPMAN_MUTE=1`, `JUMPMAN_NO_AUDIO=1`, `JUMPMAN_AUDIO_DUMP=f.raw` | audio |
| `JUMPMAN_TOUCH_SCRIPT="3.0:tap=b,4:stick=up,5:tap=items,6:key=tab"` (sim seconds; `tap=a b z l c1 c2 c3 c4 items pause XxY`, `stick=up..none`, `key=v tab esc`), `JUMPMAN_LINK_LOG=1` (`2` = every tick) | scripted *real* touch events through the phone path (use with `JUMPMAN_WINDOW=874x402 JUMPMAN_OFFSCREEN=874x402 JUMPMAN_TOUCH=1`, stills via `JUMPMAN_LINK_DEMO="90:shot=name"`); prints Link's swings / hits / positions |
| `JUMPMAN_TELEPORT=x,y,z[,yaw]`, `JUMPMAN_TAP=a@3.0,b@5` | scripted input |
| `JUMPMAN_SAFE_AREA=left,right,bottom,top` | desktop stand-in for iOS safe-area insets (logical px), e.g. `59,59,21,0` with `JUMPMAN_WINDOW=844x390` |
| `JUMPMAN_SHOW_FPS=1`, `JUMPMAN_UNCAP=1` (alias `JUMPMAN_NOVSYNC`), `JUMPMAN_RT=off\|enhanced\|rt`, `JUMPMAN_FPS=1` | performance overlay / uncapped frame rate / lighting tier (`rt` asks for hardware ray tracing; if the GPU cannot, it logs why and runs `enhanced`; `JUMPMAN_OFFSCREEN=WxH` renders the game camera and UI into an image so `JUMPMAN_SCREENSHOT` works without a window server) / print FPS to stdout. They override Settings and are never saved |
| `JUMPMAN_ZELDA_FLAGS/POS/PRESS/AIM`, `JUMPMAN_NO_TRAVEL` | Zelda scene states |
| `JUMPMAN_TTC_SPEED=0..3` | force Tick Tock Clock's speed (slow, fast, random, stopped); otherwise it follows the castle clock's minute hand |

More are documented in the module headers and PORTING.md.

## Pocket Arcade

The Games menu includes **Starbreaker**, **Echo Heist**, **Avalanche**, **Dungeon Chain**, **Treasure Dive** and **Skyhook**. See [Pocket Arcade](POCKET_ARCADE.md) for phone controls, scoring, launch keys and the ideas saved for later.

## Menus (title screen and pause menu)
Both open the same *hub*: a header (logo or PAUSED + RESUME, SAVE FILE / SETTINGS / CONTROLS), a tab bar and the
hero picker (PLAY AS, reachable from both tabs).
* **MODES** (default): one card per mode with its thumbnail (`assets/ui/modes/<key>.jpg`, 512x320, `key` =
  `experiments::ExperimentId::key()`; a missing file shows a flat accent tile), the title and a one-line tagline
  (`shell::ExperimentId::tagline`). Tapping a card **always starts that mode fresh**: any running mode exits, the course
  the mode needs (else the current one) is reloaded from scratch through the shell's `StartCourse` fade (Mario, lives,
  health, enemies, objects, camera rig), and only then is the mode entered (`experiments::process_requests`, state
  machine `LoadWait`, with timeouts). The in-game dock menu and `X` menu take the same path (`ExperimentSlot::request`);
  choosing a course ends a running mode first, and LEAVE MODE reloads the current course so nothing is left behind.
* **LEVELS**: the course picker (all courses, scrolling), missions, header art `assets/ui/modes/levels.jpg` and START
  (the old START PLAYING / START COURSE behaviour).
* Navigation: arrows / d-pad move spatially across tabs and cards; `Tab`, `[` `]`, PageUp/Down or the shoulder buttons
  switch tabs; the focused button scrolls into view.
* Layout: `shell::menu_layout` picks a *compact* design (windows under 960x560, i.e. phones; 760x360 of usable space inside the
  safe area, scale kept near 1.0, 44 px tap targets, 12+ px text, 2-column cards) or the desktop design (1040x680,
  3 columns). Lists scroll with the wheel and by touch drag with a little inertia (`shell/scroll.rs`; taps activate
  on release so a drag over buttons only scrolls). Settings / Controls / Save File are scrolling pages with a BACK button
  at the top on phones.
Phone check: `JUMPMAN_WINDOW=874x402 JUMPMAN_TOUCH=1 JUMPMAN_SAFE_AREA=59,59,21,0 JUMPMAN_SCREEN=title [JUMPMAN_TAB=levels]`.

## Controls
WASD / arrows move, Space jump (hold for height), Shift or J punch/grab/throw, Ctrl or K crouch/ground pound,
Alt walk, Q/E or mouse drag orbit (C-left / C-right with the Original camera), wheel zoom (C-down / C-up), C camera behind (orbit camera), R reset, V swap character, M mute,
H aim the slingshot (Link), X leave an experiment. Gamepads work (left stick, A/B/Z, triggers, Start pauses).
Esc / Start pauses; quit from the menu or Cmd+Q.

**Banjo-Kazooie** (`JUMPMAN_CHARACTER=banjo` or V; full table and move status in `BANJO_CONTROLLER.md`): Space jump / flap, J claw / peck / barge,
K crouch / Beak Buster (in the air), **F** egg forward, **G** egg backwards, **T** Talon Trot, **Y** Wonderwing, **U** equip the next ability pad
(Shock Spring, Flight, Turbo Trainers, Wading Boots). Gamepad: D-pad = C buttons (up egg, down egg back, left trot, right wonderwing), R2 = R (U), R1 = Z. Gamepad layout for every character: Z = R1, L = L2, R = R2 (see `bindings.rs`; saved bindings from older builds migrate on load).
Touch: EGG / BACK / TROT / WING / POWER buttons left of the A/B grid.

**Link / Young Link** (`src/link/`, `LINK_CONTROLLER.md`): L toggles the Z-target lock (hold mode in the item screen's SETTINGS tab);
C-left / C-down / C-right are `1 2 3` (or `U I O`, or the D-pad left / down / right; on touch the `C<` `Cv` `C>` buttons above the A/B grid);
`7` / `Y` / the `C^` button opens the ocarina; `Tab` / `N` / D-pad up / the ITEMS button opens the item screen. Hold a bow, slingshot
or hookshot C key to aim (stick), release to fire. B swings the sword (stick direction picks stab / side slash, three in a row finish
the combo, hold B after a slash and release for the spin attack, B in the air is the jump slash). Test hook: `JUMPMAN_LINK_DEMO="30:lock,40:stick=up,60:b,90:c1:20,120:shot=bow"`
(entries `sim tick:what[:hold]`, `JUMPMAN_LINK_SHOTS=dir` for the PNGs) scripts inputs headlessly; `JUMPMAN_LINK_C="firearrow,dins,stick"` puts items on C-left / down / right.
Item and combat sounds are the OoT `NA_SE_*` clips from `scripts/export-oot-sfx.py` (`assets/audio/voices/oot_sfx/`); grass, pots, crates, boulders, webs, torches and switches of the OoT courses react to Link's items (`sim/src/link/props.rs`, `src/link/prop_world.rs`); the hookshot only latches onto hookable surfaces; A lifts and throws a resting bomb.

**Epona** (adult Link; `src/link/epona_view.rs`, `epona_hud.rs`, `sim/src/link/epona.rs`; details in `LINK_CONTROLLER.md`): play her song
(Up Left Right Up Left Right on the ocarina), pick EPONA on the item screen, or turn on EPONA FOLLOWS in its SETTINGS tab (she then waits
beside you at the start of every course). Walk up to her side and press **A (MOUNT)**. Riding: the stick steers her relative to her heading
(up = forward, sideways = turn, back = brake and rein in), a full stick pushes through walk, trot and gallop; **A = carrot** (six, a
dash to speed 14; one returns after about 2 s) while she moves and **A = DISMOUNT** when she stands (**B** also gets off). She jumps fences
by herself (a fence 19-40 high at a gallop, higher with a carrot) and gaps of about 250 units; water, a cliff or a steep slope make her rear up.
Touch: the round A button is relabelled MOUNT / CARROT xN / DISMOUNT. Keyboard `Space`, gamepad South, touch A. Items other than the
ocarina's songs are unavailable while mounted. Hooks: `JUMPMAN_EPONA=1` starts mounted, `near` starts her beside Link; `JUMPMAN_HORSE_CAM=<distance in Link heights>,<yaw deg>,<pitch deg>` moves the riding camera for screenshots.

**Touch** (`src/touch.rs`, port of `TouchControls.ts`): when touches arrive (iOS/Android builds, touchscreens) a bevy_ui
overlay appears while playing: virtual stick bottom-left (108 px, N64 64-unit stick math identical to the TS), L/Z/B/A
buttons bottom-right (each is the same action as its key/pad binding), and dragging anywhere else swipes the camera.
Touch merges into `PlayerInput` after keyboard/pad, so it coexists with them. Debug: `JUMPMAN_TOUCH=1` shows the overlay,
`JUMPMAN_TOUCH_SIM=1` replays synthetic touches (stick up-right, A held, camera swipe); combine with `JUMPMAN_SCREENSHOT=out.png`.

### SM64 swimming (all four characters swim with Mario's runtime)

`sim/src/actions/water.rs` ports `mario_actions_submerged.c`: all 32 submerged actions (tread, breaststroke, flutter kick, water punch / throw
that picks up and throws objects, the `HOLD_*` set, shell swimming, knockback, shock, drowning, whirlpool, and the metal-cap standing / walking /
jump / fall / land set with their `HOLD_*` twins), `perform_water_step` with flowing-water and whirlpool currents, `set_water_plunge_action`,
`check_water_jump` (A with the stick pulled back at the surface), `update_mario_health` air meter and the water branch of
`take_damage`. Plunge checks run for every non-submerged group before the action loop (`plunges_into_water`). The animation timing the
actions wait on (`is_anim_at_end`...) comes from `mario_anim.rs` + `mario_anim_data.rs` (`scripts/export-mario-anim-table.py`); the renderer plays
whichever animation id the sim's clock asked for. Objects: `koopaShellUnderwater` (JRB area 1, DDD area 2) and `whirlpool` (DDD area 1)
are exported by `scripts/export-courses.py`, `whirlpools` (the `WHIRLPOOL` level commands) land in `CollisionWorld::whirlpools`.
The port is switched on by `actions::water::set_faithful(true)` (the game's `main`; `JUMPMAN_FAITHFUL_WATER=1` does it for any binary or test run: with it the four TS goldens that swim diverge, as expected, and `bk_cc_inside_clanker` ends the spawn test airborne because an enemy's hit launches Mario out of the water); by default the old TS-derived swim stays active so the TS goldens (`longrun`, `focus`, `game`, `warps`, stationary) keep passing, and the two new objects are not placed then (the fixtures count objects).
Tests: `cargo test -p jumpman-sim --test water` (derived from the C source, no TS golden exists). Hooks for looking at it: `JUMPMAN_HOLD=a@2-6,b@4,stick=0:64@3-5`, `JUMPMAN_METAL=1`, `JUMPMAN_WATER_EVENT=hurt@4,shock@6,health=300@2` (`objects/water_debug.rs`).
Example: `JUMPMAN_TELEPORT=-3000,1000,3000 JUMPMAN_HOLD=a@2.6-4 JUMPMAN_SCREENSHOT=out.png JUMPMAN_EXIT_AFTER=5 jumpman jrb`.

## SM64 camera (`camera.c` port, Settings > Camera: Original / Free orbit)

Mario on the SM64 courses is followed by a port of the real camera: the engine-free `sim/src/sm64cam/` (`mod.rs` Lakitu
state, `update_camera`, `update_lakitu`, `next_lakitu_state`, mode transitions, shakes, FOV; `modes.rs` the `CAMERA_MODE_*`
update functions; `triggers.rs` `camera_course_processing`, the surface camera types and the Mario-side `set_camera_mode`
hooks; `cutscenes.rs` `play_cutscene` and the gameplay `CUTSCENE_*`; `util.rs` the `math_util.c` helpers; `tests.rs`) and the
Bevy host `src/camera/sm64.rs`. The level data (the `sCam*` trigger tables with their coordinates, every area's `GEO_CAMERA`
mode and centre, `sBBHLibraryParTrackPath`, the dance cutscene table, LEVEL_/COURSE_ numbers) is generated from
`reference/sm64` by `scripts/export-sm64-camera.py` into `sim/src/sm64cam/data.rs` (re-run it after updating the decomp).
It runs at 30 Hz after Mario's step; the render frame interpolates between the last two Lakitu poses. The orbit rig is
still used for Link, Banjo-Kazooie, non-SM64 courses, running experiments and `Camera: Free orbit` (default is Original;
`JUMPMAN_CAMERA=orbit|original` overrides without saving).
Input is mapped to C buttons: horizontal touch / mouse drag (56 px per step) is C-left / C-right, vertical drag and the wheel
are C-down / C-up zoom (up only un-zooms, it never enters the first-person look), Q/E repeat C-right / C-left; the R "fixed
camera" is not mapped. Z-targeting, aim, kart chase, cannon, dialog and experiment cameras take over after `CameraSet`
exactly as before. Other modules ask for cutscenes with the `CutsceneRequest` message (`camera::sm64`: `Event`, `Object`,
`ObjectDone`, `Start`, `Mode`, `Shake*`, `Warp`, `Painting`); doors are detected from Mario's action.
Engine-free checks: `cargo test -p jumpman-sim --lib sm64cam` (decomp constants: behind-Mario 800/300 distances, the 8-direction
45-degree steps, radial following, parallel tracking, +-0x3E00 pitch clamp, C-down zoom 800 to 1200, slide shortcut -600, shake and
FOV constants, the exported tables). Visual hook: `JUMPMAN_SCREENSHOT` with the usual course / position overrides.

## The first eight experiments: goals and how they are proven completable
Every one has a defined win/result state, a touch-reachable restart (dock button) and a test that plays it to that state with a scripted player on the real `MarioRuntime` (`cargo test --lib experiments::`).

| Experiment | Goal / result | Restart | Proof |
|---|---|---|---|
| Across Dimensions (`dimensions`) | reach the summit (end of the mountain route) in any dimension; status shows time and switches | `R` / Climb again | `race::tests::a_racer_completes_the_real_bob_route` (shared `race::at_finish`) |
| Mario vs. God (`god`) | grab the star on the top block of the floating staircase; "STAR GET" with time and piece count | F9 / Reset | `god::tests::mario_can_climb_the_starter_staircase_to_the_star` |
| Endless Run (`runner`) | Change lanes, jump and slide. A fall ends the run and shows your score. | A / Space / Run again | `runner::run_tests::a_scripted_player_runs_generated_tracks`, `scoring_counts_whole_metres_and_records` |
| A Hundred Marios (`hundred`) | you reach the summit through the crowd; shows how many Marios made it first | `R` / Start over | `race::tests::a_racer_completes_the_real_bob_route` |
| Diorama (`diorama`) | the Marios collect 30 coins | `N` / Start over | `diorama::tests::the_crowd_completes_the_coin_goal_on_the_real_battlefield` |
| Summit Race (`race`) | Win a four-race cup against seven rivals or replay an unlocked course. | `R` / Restart | `race::circuit::tests::both_paths_finish_and_a_clean_jump_saves_two_seconds` |
| Shrink Ray (`shrink`) | reach the summit at any size (each size ticked off) | `R` / Start over | `race::tests::a_racer_completes_the_real_bob_route` |
| Tiny Planet (`planet`) | run all the way around once, then keep lapping | `R` / New planet | `planet::goal_tests::mario_runs_all_the_way_around_the_planet` |

Diorama and Tiny Planet are **hidden from the menus** since the second fun audit (`MINIGAMES_FUN_2.md`: a toy whose goal completes
itself, and a tech demo on a generated sphere). Their code, tests and `JUMPMAN_EXPERIMENT=diorama|planet` hooks stay.

Touch: God's `Place` button drops the selected tool's piece in front of Mario (no pointer needed); the Diorama has Turn / Tilt / Zoom / Drop coin buttons. Both phone-layout docks were checked with `JUMPMAN_TOUCH=1 JUMPMAN_WINDOW=844x390 JUMPMAN_SAFE_AREA=59,59,21,0`.

## Summit Race

Choose **Start Cup** to race Summit Climb, Boulder Rush, Rooftop Rally and Skyline Gauntlet in order.
Each finish opens that course for single races. On the opening grid, use **Event** (T on keyboard, Z on
a pad) to cycle through the cup and available single races. Use the class button (C or B) to change
difficulty. A win opens the next class. Each course has its own records and ghosts for each class.

Follow the gold dots. Run across cyan pads for a boost, or jump on them for a longer burst. Gain two
places within two seconds for a passing boost. Purple arrows lead to rooftop shortcuts. Jump the gap,
ride the moving platform or cross the red bridge before it drops. The outside route always stays open.

The cup scores 15, 12, 10, 8, 6, 4, 2 and 1 points in finishing order. Rivals still on the course rank
by progress when you finish. Wins break ties, then the latest finish. The best podium trophy is saved
per class. Restart retries the current race and keeps points from earlier rounds. Quitting ends the cup.

Run `cargo test --release --lib experiments::race` for race and ghost tests. For a scripted cup use
`JUMPMAN_RACE_AUTO=1 cargo run --release -- bob --experiment race`. Set `JUMPMAN_RACE_TRACK=0` through
`3` to preview one course. Test overrides disable record and progression writes.

## Endless Run

Swipe left or right to move one lane, including during jumps and slides. Tap or swipe up for a full jump. Swipe down
to slide for about three quarters of a second. Swiping down in the air drops you into a slide when you land.
On keyboard use A/D, Space and S or Ctrl. The arrow keys also work. On a gamepad, flick the stick sideways to change
lanes, press A to jump and use the crouch binding or flick down to slide.

Dodge red crosses, jump orange hurdles and duck under blue gates. Coin trails mark the route. A hit breaks the
coin multiplier. Follow the lane number and early prompts at the top of the screen. Daily ghosts recorded on the
previous course layout stay in storage and are skipped on the new layout.

Run `cargo test --release --lib experiments::runner` for gesture, movement, course and scoring tests. For a visual
check, run `JUMPMAN_RUN_AUTO=1 JUMPMAN_RUN_SEED=7 cargo run --release -- bob --experiment runner`.

## Star Swarm (experiment)
An original arena-survivor ("horde survivor") mode, native-only. Pick **Star Swarm** from the green experiment
buttons on the title or pause menu, or run `cargo run --release -- bob --experiment swarm`.

You run, jump, dive and ground-pound on Mario's real physics inside a walled plaza; your stars fire at the nearest
foes on their own. Goombas ("skitters"), thwomps ("brutes"), spinies ("dashers" that wind up, then lunge) and boos
("wisps" that shoot) swarm in from the edge with wave scaling over time (count, health, speed, damage), a ring of
skitters closes in every 40 s and a king bob-omb mini-boss arrives every 2 min. Kills drop gems (gold/blue/red by
value) and sometimes a heart; gems get magnetised, fill the XP bar, and every level-up pauses the game and offers
three upgrade cards (tap, keys 1/2/3, arrows + Enter, or gamepad d-pad + A): Star Power, Rapid Fire, Twin Stars, Big
Bang, Piercing Light, Swift Boots, Spring Legs (jump), Ground Quake (ground-pound shockwave), Hearty, Mending, Gem
Magnet, Lucky Star (crit) and the rare Nova Pulse, Orbit Stars and Second Chance. Contact has i-frames and a jump
clears small foes. Survive until the dawn (8:00) to win ("YOU SURVIVED!"); otherwise the run ends at 0 health. The summary card offers Retry / Main Menu and the best survival time
is kept in `swarm.json` beside the save files (`progress::save::data_dir`, so it works in the iOS app container).

**Ported cast** (`experiments/swarm_foes.rs`, a child of the core; models through the shared `foes_view.rs`): six
Ocarina of Time / Banjo-Kazooie enemies phase in after the classic four, with hit points `decomp hp x 7` and contact damage
`hearts x 16`: **Tektite** (hops in bursts, from 0:30), **Bat** (weaves in, fast and frail, from 1:00), **Wolfos** (circles,
then lunges, from 1:40), **Peahat** (drifts, then spins at you, a flyer you cannot jump over, from 2:30), **Sir Slush** (hangs
back, fires a ring of snowballs, from 3:00) and the rare **Bigbutt** (telegraphed 28-speed charge then dazed, 260 hp, from 3:30).
The kiting-bot test still wins the dawn on all 8 seeds.

Code: `experiments/swarm_core.rs` (engine-free, seeded, unit-tested: XP curve, wave scaling, upgrade rolls and caps,
i-frames, determinism, peak-load tick cost), `swarm.rs` (arena, Mario glue, render lists), `swarm_view.rs` (pooled
actor models, HUD, cards, summary on `bevy_ui`; ~220 live foes on desktop, 160 on iOS, gems culled by distance).
Env hooks: `JUMPMAN_SWARM_SEED=<n>` (reproducible run), and for screenshots `JUMPMAN_SWARM_START=<secs>` (start with
that minute's waves), `JUMPMAN_SWARM_XP=<n>`, `JUMPMAN_SWARM_GOD=1`, `JUMPMAN_SWARM_SHOWCASE=1` (one of each foe);
runs using these never write the best time. Scripted card picks: `JUMPMAN_XP_KEYS="3:1"`.

**Exploring the whole level.** The arena and storm are gone: the camera is a third-person orbit camera behind the hero (right
stick / touch drag / mouse to look; the hero moves relative to it), the whole real course is the playfield (foes spawn around
you and are recycled behind you; the Star Tyrant at 7:00 starts a growing dark), and 10 to 36 chests are hidden over the level
(common, rare and golden with a key or a timed fight; beams only up close, sparkles and a compass for the ones you have seen).
Details, hooks and tests: `SWARM_WEAPONS.md`.

## Last Star Standing (experiment)
Choose **Last Star Standing** from the game menu, then select an arena and a character. The desktop field has
39 rivals and the mobile field has 23. The arena uses course data from your local import.

| Arena | Hazard | How to escape |
| --- | --- | --- |
| Battlefield | Quake | Jump at impact or move outside the ring |
| Castle Moat | Lightning | Leave the ring or dodge just before impact |
| Snowfield | Frost | Avoid the strike to keep your item slots ready |

**Hot Drop** starts above an epic Fire Flower with rivals nearby. Look for the floating landmark.
Its red ring warns you three seconds before each pulse. Jump over the Ember Mill's eruption,
dodge the Storm Crown's lightning or escape the Frost Spire's gust before it wipes out your speed boost.
**Quiet Drop** targets a less crowded camp. Follow the three tiny gold stars on foot to uncover a secret
cache. You get an epic Quake Charge on Battlefield, Star Burst at Castle Moat or healing mushroom on
Snowfield. If your inventory cannot take the reward, it stays on the ground.
Press Enter or A for hot, C or B for quiet, or tap either card button. Steer while gliding and hold jump to dive faster.
Loot chests, camps and airdrops. Stay inside the shrinking Blight circle. The minimap points toward the next safe area.

| Action | Touch | Keyboard | Gamepad |
| --- | --- | --- | --- |
| Fire or consume | Tap a slot | 1, 2, 3 | D-pad left, up, right |
| Swap weapon slots | Swap | E | D-pad down |
| Dodge in the direction of travel | L | Q | Left shoulder |

Hold either weapon slot to keep firing as it recharges. Tap a nearby rival to aim at them for three seconds.
Gold brackets show the current target. Dodge grants a brief escape every two seconds. Hits within two seconds
of one another build a combo and increase knockback. Hunters pursue at range, defenders retreat from crowds,
and opportunists target wounded fighters.

Elsewhere, roaming strikes give four seconds of warning. After impact, look for the gold beam. The first fighter back to
the center gains three seconds of star power and eight seconds of speed. An epic Star Burst also drops there.
The final two fight without further arena strikes. The camera follows the duel and the minimap tracks the opponent.
Floating numbers show damage to health. Blue numbers show how much a shield blocked.
The lighting and music change at the final five or the final circle, whichever comes first.

Earn the Ember cap with a three-hit combo, Comet by claiming a hazard prize, and Royal by winning twice in a row.
The results card lets you cycle unlocked caps and set bot difficulty. Your choices, best finish, wins, streaks
and completed challenges persist in `lss.json` alongside the save files.

For a native test run, use `cargo run --release -- bob --experiment laststar`. The optional
`JUMPMAN_LSS_MAP` values 0, 1 and 2 follow the table above. Test hooks include `JUMPMAN_LSS_SEED`,
`_BOTS`, `_DIFF`, `_START` (match seconds), `_PHASE`, `_ALIVE`, `_GOD`, `_KIT`, `_DIE`, `_SPECTATE`,
`_FIGHT`, `_LOOT`, `_EDGE`, `_TOPDOWN` and `_LOG`. Use `_LOOT=trail` with `_START=20` to face the quiet
camp's gold trail. Seeded and assisted matches skip record writes.

## Relic Descent (experiment)
An original action-RPG "looter dungeon crawler", native-only. Pick **Relic Descent** from the green experiment buttons
on the title or pause menu, or run `cargo run --release -- bob --experiment relic`. It plays as whichever character you
picked (Mario, Link, Young Link, Banjo) on that character's real physics.

* **Five floors.** Each seed picks two Deku Tree sites, two deeper halls and a boss lair when you have
  imported the relevant dungeons. Otherwise the game generates rooms and corridors. Each floor has its own
  lighting and atmosphere. The minimap tracks your rooms. The gold column marks the stairs.
* **Secrets and traps.** Look near the entrance for two urns. Smash the sun first, then the moon, with
  attacks or slams. Stars circle the next urn. A wrong guess lets you try again. The stairs now lead through
  a quiet vault with two chests before you continue to the next floor. Jump over red pressure plates, or
  escape their blast circle within a second of stepping on one.
* **Guardians.** On floor 2, sidestep the Root Warden's advancing line of eruptions. On floor 4, watch
  where the Prism Eye faces as it winds up and dodge its spreading volley. Both guard the stairs, heal
  you on defeat and leave rare or better gear. Defeat the Bomb King on floor 5 to win.
* **Combat on Mario's moves**: B (or the touch ATK button, `Enter` held) swings (cone in front: Mario's punch combo is wide and
  quick, Link's slash long, Young Link jabs fast, Banjo's claw heavy); **running + B is the dive = the dodge, with i-frames**
  (touch DODGE / `B` key forces a dive from standing); the ground-pound landing is the **Quake Slam** shockwave (the SLAM
  button leaps and slams for you). Skills with spark cost and cooldowns: Whirl, Star Volley (fan of stars), Aegis (shield);
  a 12-perk skill tree (11 nodes unlock/upgrade the four skills, plus Vigor) spends one point per level (two to start).
  Foes: Scamp (goomba swarmer), Bruiser (bully, telegraphed ground slam), Lancer (spiny: wind-up then charge), Wraith (boo:
  keeps range, shoots), Sapper (black bob-omb: lit fuse then blast), Seer (summoner), plus elite modifiers (Swift, Stout,
  Leeching, Volatile, Warded) with a ring under them. Hit numbers, crit gold numbers, flashes, knockback, health bars.
* **Ported cast** (`relic_foes.rs`, a child module of `relic_core.rs`; models from `assets/levels/oot_enemies/*.glb` and
  `public/models/bk/enemies/*.json` through the shared `foes.rs` / `foes_view.rs`): 18 Ocarina of Time / Banjo-Kazooie enemies
  join the packs as you descend. Stat blocks come from the decomp
  tables: hit points `decomp hp x 16` (min 28), touch damage `hearts x 22`, then the floor multipliers. Deku Baba (anchored
  lunger), Skulltula (hangs untouchable on the ceiling and drops with a red shadow; the Gold Skulltula's token pays a guaranteed
  elite item), Octorok and Mad Scrub (rocks that a swing sends back at the shooter; the scrub burrows and re-emerges), Tektite
  (hops, hurts only airborne), Peahat (hardly hurt while flying, wide open when it lands dizzy), Wolfos (circles, lunges,
  backflips), Guay and Bat (orbit, then dive through you), Grublin / Ticker / Snippet / Mutie Snippet (swarmers; snippets
  scuttle off after a pinch), Limbo (falls apart once, rebuilds 2 s later), Shrapnel (fused mine), Sir Slush (lobs snowball
  discs onto where you are heading) and **Bigbutt** (a telegraphed charge down a line that stuns itself on walls: always an elite
  mini-boss from floor 2, 380 hp, two loot drops). Kills pay the course drops mapped onto Relic loot (coins to gold,
  heart tables to potions). `JUMPMAN_RELIC_FOES=1|2|3|all` lines the cast up for screenshots.
* **Loot**: kills and chests drop gear (weapon, armor, boots, two charms) in five rarity tiers with random affixes (damage, crit,
  attack speed, move speed, life steal, max health, cooldown cut, dodge frames, pickup radius, thorns; no duplicates), item
  level from floor and character level, six legendary effects (Sunsplit Blade, Quakebrand, Mantle of Ten Thorns, Skiff
  Treads, Lantern of Second Chances, Magpie's Knot), gold, potions. Auto-pickup; ground labels in rarity colours with
  beams from uncommon up and circling stars for legendary drops; the loot filter (default on) turns commons into gold on the spot. The pack page (BAG button / `I`)
  shows worn gear, the bag, and a compare card with green/red deltas, EQUIP / SELL, SELL COMMONS and the filter toggle.
* **Equipment pairs.** Wear uncommon or better boots and a charm to restore 16 spark once per successful
  dodge. Wear a rare or better weapon and armor to gain an 18-point shield for three seconds on a finishing
  blow (a critical kill or a defeated elite or boss). Both bonuses can be active together.
* **Starting bonuses.** The first Root Warden defeat adds one potion to future runs. The first Prism Eye
  defeat adds a third starting skill point. Both rewards persist in the save, including if you lose later.
* **Meta**: gold from a run is banked in `relic.json` beside the save files (`progress::save::data_dir`, so it works in the
  iOS container): 60% on death, 100% on victory; every 500 banked gold gives +2% damage and health (max +20%). Also the
  deepest floor and the loot-filter choice.
* **Controls**: touch uses the stick, A/B/Z/L as ever plus ATK, DODGE, SLAM/WHIRL/STARS/AEGIS, POT, BAG and TREE (all inside the
  safe area and clear of the pause button; they dim while recharging). Keyboard: `Enter` attack (hold), `B` dodge, `1`-`4` skills,
  `H` potion, `I` pack, `T` skills, `Y` filter. Gamepad: d-pad left/right/down = skills, up = potion, RB attack, Select pack, L3
  skills (East still punches/dives).

Code: `experiments/relic_core.rs` (engine-free, seeded, unit-tested: damage and crit, armour, i-frames, XP and skill tree, pack
and boss scaling and phases, room wake-up, descending, pickups and bag, determinism, a bot clearing a room, tick cost with a
full crowd), `relic_loot.rs` (rarity weights, affixes, item-level scaling, compare, equipment totals), `relic_dungeon.rs`
(generator: connectivity, determinism, wall boxes), `relic.rs` (floor meshes/collision, Mario-action glue, publishing),
`relic_view.rs` (bridge, pooled models, overlays, input) and `relic_ui.rs` (HUD, pack, skill tree, summary on `bevy_ui`).
The touch layer has mode buttons (`touch.rs`: `Control::Extra`, `extra_layout`).
Env hooks: `JUMPMAN_RELIC_SEED`, `_FLOOR` (start floor), `_LEVEL`, `_GOD=1`, `_GIVE=legendary:weapon,epic:armor,...`, `_BAG=<n>`,
`_VAULT=1` (preview the optional room), `_DROPS=<n>` (loot on the floor), `_TREE=2:1,3:2` (perk index:ranks), `_POINTS`, `_SCREEN=bag|tree`, `_SELECT=<bag index>|worn<slot>`,
`_TELEPORT=boss|stairs|treasure|combat|<room>`, `_BOT=1` (walks at foes and swings), `_HORDE=<n>`, `_SHOWCASE=1`, `_END=win|lose`
(summary screens). Runs using them never touch the banked gold / best floor.

## Hold the Gate (experiment)
An original 3D tower-defence mode with a "hero plus towers" feel, native-only. Pick **Hold the Gate** from the green
experiment buttons on the title or pause menu, or run `cargo run --release -- bob --experiment gate`. It builds its own
walled meadow (no course needed, so it also starts in-process on iOS) and uses the real SM64 actor models.

* **Maps** (picked on a start card, `1` / `2`): **Meadow Pass** (one long winding road; flyers cut straight across it) and
  **Twin Fords** (two roads from two spawn pipes merge into one long straight). Grass cells alternate shade so the grid reads;
  road and rock cells are not buildable. The castle gate at the end of the road has 20 lives (a leak costs 1, a boss up to 20).
* **Waves**: 15 hand-tuned waves (a boss every fifth: King Bob-omb on 5, Chain Chomp on 10, Whomp on 15), wave-scaled health,
  a next-wave timer you can beat with CALL (small coin bonus), a **wave preview** panel (what is coming, BOSS / flyers tag),
  x1 / x2 speed and a soft pause. Foes: Goomba (swarmer), Bob-omb (fast), Bully (armored, shoves and jams a tower), Spiny
  (slow, tough, fireproof), Boo (flies straight over the rocks), Lakitu (flying healer), Koopa (calls in goombas), plus the
  ported cast: **Tektite** (hops in bursts), **Bat** (fast frail flyer swarms), **Wolfos** (fast pack that lunges), **Peahat**
  (slow flyer, 170 hp) and **Bigbutt** (520 hp, armor 2, charges; leaks 3 lives), from waves 3 / 6 / 7 / 9 / 12, drawn by the
  shared `foes_view.rs` with their real models. Live foes are capped at 150 on iOS (180 elsewhere).
* **Towers** (6 kinds x 3 levels, sell for 70%): **Bombard** (lobbed shells, splash, ground only), **Crush Slab** (a thwomp that
  slams the road: damage and stun, ground only), **Cinder Bloom** (fireballs that burn, ignoring armor), **Dread Eye** (a slowing
  aura that also hits flyers; level 3 chips), **Prism Star** (a piercing beam), **Coin Spout** (pays coins over time). Targeting
  modes First / Last / Strongest / Closest. Armor trims each hit (never below 20%); bosses resist slow and stun.
* **Hero assist** (modest, never required): Mario's punch, dive and ground-pound hurt foes (flyers need him airborne), foes
  drop bonus coins he can scoop up, standing near a tower **rallies** it (faster fire, 1.5x Spout payout, repairs a jam four
  times as fast) and a ground-pound beside a tower triggers a 5 s **overdrive** (and clears its jam). Towers are solid.
* **Building**: tap (or click) a grass cell, or press the BUILD touch button / `B` / pad X to act on the cell in front of
  Mario; the cursor cell shows green or red. The build bar at the bottom picks a tower (the first tap shows its range ring
  and description, tapping it again builds); tapping a tower opens its card (stats, target mode, UPGRADE, SELL, rally/jam state).
  Keys: `1`-`6` pick/build, `U` upgrade, `V` sell, `T` target, `N` call wave, `F` speed, `P` pause. Gamepad: X = build,
  Y = call wave, d-pad up = speed, d-pad down = pause, d-pad left/right + A walk an open menu, B closes.
* **Phones**: the camera frames the gate, the last three road tiles before it and the castle top inside the free screen
  rectangle (clear of the safe-area insets, the HUD strip and, with the touch overlay, the BUILD / WAVE / x1 row and the A/B grid;
  `gate.rs::frame_gate`, unit-tested for 874x402, 844x390 and 932x430 on both maps). The Prism Star is a flat model, so it is
  billboarded to the camera and pinwheels in its own plane instead of showing edge-on.
* **Sound**: every tower kind has its own shot sound (Bombard cannon thump, Cinder Bloom whoosh, Prism zap, Crush Slab slam,
  Coin Spout coin) rate-limited per kind, shell splashes explode, and a boss spawn / kill, wave start / clear and a leak each have a
  cue; the UI has cues for picking a tile or tower, build failure, upgrade, sell, target mode, speed and pause. All of it reuses
  the SM64 sound bank through `host.fx` / `SfxCue::Effect` (kinds added in `audio/mod.rs`).
* **Meta**: the best wave cleared per map is kept in `gate.json` next to the save files (`progress::save::data_dir`, so it
  works in the iOS container). The summary card shows waves cleared, kills and coins earned with RETRY / OTHER MAP / MAIN MENU.

Code: `experiments/gate_core.rs` (engine-free, seeded, unit-tested: path following, targeting rules, damage/armor/splash/slow/
burn/stun/pierce, economy cost/refund/upgrade, wave table and scaling, hero assist, win/lose, a bot beating a map, full-run
determinism, tick cost with 150 foes and 30 towers), `gate.rs` (arena, Mario-action glue, build-menu state machine, publishing),
`gate_view.rs` (bridge, pooled foe/tower models, HUD, build bar, tower card, preview, map picker, summary, tap-to-ground ray).
Env hooks: `JUMPMAN_GATE_SEED`, `_MAP=0|1` (skips the picker), `_WAVE=<n>`, `_COINS=<n>`, `_LIVES=<n>`, `_GOD=1`, `_BOT=1` (automatic
builder), `_SPEED=2`, `_TOWERS="kind:level@x,y;..."`, `_FOES="kind:offset;..."`, `_FREEZE=1`, `_MENU=build@x,y|card@x,y` (+ `_SEL=<kind>`),
`_END=won|lost` (summary), `_ZOOM`/`_FOCUS=x,y` (camera), `_SCRIPT="2:tap@5,3;3:pick2;4:pick2;6:upgrade"` (UI commands at run-relative
seconds: tap@x,y, pick<k>, confirm, upgrade, sell, mode, close, speed, pause, wave, interact, map0/map1, retry, othermap; for end-to-end checks without a pointer). Runs using them never touch the saved best wave. Balance report (bot, no hero help, 12 seeds): `cargo test --release balance_report -- --ignored --nocapture` (Meadow Pass 12/12 wins with ~8 lives left, Twin Fords 12/12 with ~12; `a_simple_bot_wins_every_map_without_the_hero` guards it).

## Card Run (Star Deck)
An original turn-based **deckbuilder roguelike**, native-only. Pick **Card Run** from the modes menu
or run `cargo run --release -- bob --experiment stardeck`. The cards are Mario moves and the hero is
whichever character you picked (Mario, Link, Young Link, Banjo), animated through the real player model on a small 3D stage.

* **Momentum**. Card costs use **momentum** (the vertical meter, 0-8). Moves chain in the order
  **Jump -> Dive -> Pound -> Jump...**: each link refunds 1 momentum and adds +2 damage per chain level to attacks (cards with a
  gold ring would extend the chain right now). Strike and Spin cards break a chain, Brace and Trick cards leave it alone, X-cost
  cards (Star Spin) need at least 1 and spend the whole meter. Momentum fades by 1 per turn but never below your stride (3, +1 with Spring Boots).
  Hand of 5, draw / discard / exhaust piles (tap the pile buttons), Retain and Exhaust keywords, Powers last the fight.
* **Ending a turn**. When no cards are playable, the turn display explains why and END TURN pulses. At zero momentum,
  free cards stay bright. You can still use a potion or end the turn manually. Select an attack to see each target's
  current and projected HP, including Shell and chain bonuses. The turn display also previews changes to incoming attack
  damage after Shell. Aim at a foe to see the effect of a targeted card when several are alive.
* **Arena bonuses**. Look for a goal on a reachable battle pin. Win with the goal met for 5 extra coins, included in the
  normal payout. Chain two moves in Bloom Garden, play four cards in one turn at Lantern Fair, hold eight Shell at Frost Pines,
  or chain three moves at Prism Pass. Defeat any boss by the end of turn eight for its bonus.
* **Statuses** (original): Scorch (burn), Dizzy (-25% damage), Shaken (+50% taken), Pumped (+damage), Tough (+Shell), Spiky,
  Stride, Regen, Quick. Shell is the block resource and clears at the start of its owner's turn.
* **Foe intent**. Each enemy shows its next move and attack damage after status effects. A double exclamation mark
  signals a windup. Look for a stun condition on special attacks. Select a card to preview a stun before playing it.
* **Boss choice**. Every path ends with a choice between two bosses. Check your deck and compare both fights before
  committing. In Act 1, face the Fuse King and his guards or challenge the Honey Queen at Amber Hive. During Royal Rush,
  link two moves such as Jump and Dive to cancel all three hits. In Act 2, choose between the Bulwark and its diggers
  or the Storm Owl at Storm Peak. Reach 8 Shell during Thunderclap to cancel the attack. Shell Brew counts.
  Both special attacks repeat every third turn and grow stronger at half health.
* **Run**. Each act has a seeded map with 15 stops leading to two boss gates. The run includes 58 illustrated cards
  (including the unplayable Bruise), 14 relics, 5 potions (3 slots), 5 events, shop (5 cards, 2 relics, 2 potions, card removal), campfire
  (heal 30% or upgrade a card), card rewards (pick 1 of 3 or skip; rarity weights 60/33/7, elites 45/40/15).
* **Meta**: best stops cleared / best score / wins are kept in `stardeck.json` beside the save files (`progress::save::data_dir`, so
  it works in the iOS container). `JUMPMAN_DECK_SEED=daily` plays the same seed for everyone on a UTC day.
* **Daily seed**: a **DAILY** toggle sits in the top bar of a fresh map (it re-rolls the map at once) and beside RETRY on the
  summary card; the choice is kept in `stardeck.json`. With it on, every run (and RETRY) uses the shared seed of the UTC day, so
  everyone gets the same map, shops and rewards. `JUMPMAN_DECK_SEED=daily` still forces it.
* **Controls**: tap a card to select (it grows), tap it again to play, or drag it up; tap a foe to aim a targeted card; END TURN,
  piles, DECK and potions are buttons (all 44px+ and inside the safe area, clear of the pause button). Keyboard: left/right + Enter (on a targeted card with several foes alive, Enter starts **aiming**: left/right walk the foes left to right with a pulsing ring and a white-bordered plate, Enter strikes, Backspace goes back to the hand),
  `1`-`9` pick a card, `E` end turn, Backspace cancels; gamepad: d-pad + South / East / North. Menus also take arrow keys + Enter.

Code: `experiments/deck_core.rs` (engine-free, seeded, unit-tested: draw/discard/reshuffle, damage and status math, momentum and chain
rules, X cost, retain/exhaust/powers, relics, potions, foe patterns and boss phases, a bot clearing fights, every card playable with
terminating loops), `deck_run.rs` (map generation: connectivity, node distribution; encounters, rarity-weighted rewards, shop
pricing, events, rest, full-run determinism and score), `deck.rs` (experiment shell, stage, hero choreography through the sim,
event timeline playback, foe models, props, save, env hooks), `deck_arena.rs` (scenery), `deck_boss.rs` (winged bosses),
`deck_ui.rs` (screens on `bevy_ui`, with original illustrations in `deck_art.png`), `deck_tests.rs` (command path
and event-stream consistency). `DeckGame` is a plain resource inserted on enter, so nothing was added to the experiment host.
Env hooks: `JUMPMAN_DECK_SEED=<n>|daily`, `_START=map|battle|elite|boss|shop|rest|event[:n]|treasure|reward|won|lost`,
`_FOES=scuttler,rammer`, `_HAND=dive,pound+`, `_GIVE=long_jump+,mega_quake`, `_RELICS=spring_boots,brick_helm`, `_HP`, `_COINS`,
`_DEPTH=<rows cleared>`, `_SCRIPT=2=play.0.0,4=end,6=node.1` (commands wait for the animation), `_AUTOPLAY=1` (a bot plays the run),
`_TEMPO=<k>` (animation time scale; 0.12 with `_FAST=1`), script words `aim` / `aim.l` / `aim.r` / `aim.go` and `daily`, plus the global `JUMPMAN_WINDOW=874x402` for phone-sized screenshots.
Use `_START=fork` or `fork2` for the boss choices, and `boss:alt` or `boss2:alt` for the new fights.
Runs using the hooks never touch the saved bests. The campfire is a ring of stones, logs, a ground glow and four layers of additive flame tongues with rising embers; shop, event and treasure props stand in the strips the panels leave free at phone size. Run `cargo test --release --lib experiments::deck -- --include-ignored --nocapture` with the imported assets available to check balance and see the two-act win rate.

## The Painted Halls (experiment)
An original **metroidvania**, native-only: one connected manor of sixteen rooms in six regions (Foyer, Hanging Garden, Cellars,
Flooded Vault, Clock Tower, Long Gallery) gated by abilities you find one by one, built on Mario's real controller. **Hidden from
the menus** since the fun audit (`MINIGAMES_FUN.md`: grey boxes, and the real castle is the better metroidvania); the code, its
tests and the hook stay: run `cargo run --release -- bob --experiment halls` (or `JUMPMAN_EXPERIMENT=halls`). A **New game /
Continue** prompt opens first.

* **The moves are the keys.** Six unlocks, each with a visible "can't pass yet" cue: **Long Jump** (wide gaps; Hedge Run, Gear
  Foyer), **Wall Kick** (two tall columns 340 apart; Greenhouse, Clock Shaft), **Ground Pound** (cracked floor plates in the
  Crypt and the Wine Racks drop you into the Drain Hall), and the three power caps: **Wing Cap** (press A again in the air to
  flutter, three flaps per jump, hold A to glide: high ledges), **Metal Cap** (walk through the ink pools unharmed) and
  **Vanish Cap** (slip through iron bars). Wear a cap with `F` (touch CAP button, pad RB); until a move is found its input is
  simply ignored (no crouch on the ground, no Z pound in the air, no wall kick). Floating glyphs in the cap colours (red wing,
  green metal, blue vanish, orange / yellow / purple for the moves) mark each gate until you own the ability.
* **World**: hand-authored data (`halls_world.rs`: room boxes, doors, pickups, foes, gates), built into merged meshes and a fresh
  `CollisionWorld` per room (only the current room exists; walls are inward-facing quads so the camera sees into the "dollhouse").
  Doors fade through a short black; locked doors take the Garden Key, a boss kill, or 8 star fragments (the Foyer's star door);
  one shutter only opens from the far side. Rooms hold 13 **star fragments** and 3 **heart containers** (start with 3 hearts,
  max 7); framed procedural paintings hang in the halls.
* **Foes** (on `assets/actors`, pooled with `spawn_model` so their clips play): Goomba (chases), Bob-omb (fuse, blast), Spiny
  (patrols, charges, ignores stomps), Boo (only chases when your back is turned), Bully (charge) and Piranha Plant (pops up to
  bite). They respawn when you re-enter a room; contact costs half a heart with 1.5 s of i-frames; they drop hearts. Mario's own
  moves fight: stomp, punch / kick, dive, ground-pound landing. Two bosses: **the Warden** (Whomp: slams, then lies prone; stomp or
  pound him then; three phases, calls goombas, double slams) and **King Fuse** (King Bob-omb: bomb rain, charges into the wall and
  is stunned there; a pound does double). Bosses seal the doors, then drop the Ground Pound sigil / the Vanish Cap.
* **Save rooms and death**: pedestals (Foyer, Wine Racks, Drain Hall, Vault Heart, Gear Foyer, Heart Chamber) heal fully and set the
  respawn. Dying returns to the last pedestal with full health; pickups, bosses and opened doors stay done. A broken floor plate is a one-way shortcut and **re-seals whenever its room is entered again** (so a hole can never split a room for someone who comes back without the move, and the shortcut can be taken again). Falling into a pit costs
  a heart and returns you to the last solid ground.
* **Map** (`Tab`, touch MAP, pad Select): grid of discovered rooms (region colours), the current room ringed in gold, save / boss /
  locked-door dots, "?" cells for unvisited exits, ability gates you have seen noted as coloured dots (faded once you own the
  ability), a legend and the abilities checklist. The HUD has hearts, star fragments, six ability chips (worn cap outlined), a
  corner minimap, a boss bar and a room banner.
* **Persistence**: `halls.json` beside the save files (`progress::save::data_dir`, the app container on iOS): abilities, keys, bosses,
  collected / broken / opened flags, discovered rooms, seen gates, last pedestal, worn cap, time and deaths. Saved on every pickup,
  boss, pedestal and door. Test-hook runs never touch it.
* **Controls**: stick, A / B / Z as ever; `Tab` map, `F` cap (`M` / `C` already mean mute / camera app-wide); touch has MAP and CAP buttons beside the A / B grid (inside the safe area).

Code: `experiments/halls_world.rs` (engine-free data, geometry queries, the room graph and **solver**: it proves the game is
completable, that every fragment and room is reachable, that removing any ability cuts exactly the places behind its gates, that
nothing soft-locks and that the intended order holds), `halls_core.rs` (rules: foes, bosses, damage / i-frames, pickups, doors,
cracks, ink, save round trip, map state), `halls.rs` (glue: sound cues for pickups (fragments climb in pitch, 1-up for hearts), gates opening (bars, locks, floors), doors and boss hits / phases / defeat; collision and meshes per room, the controller gating, wing flutter,
cap worn, fades, camera, plus **physical tests**: the real controller on each room's collision long-jumps the Hedge Run and Gear
Foyer gaps, wall-kicks up the Greenhouse and Clock Shaft columns, flutters onto the Foyer ledge and the Clock Shaft slab, and
fails every one of them without its ability), `halls_view.rs` (bridge, pooled models, touch / pad input) and `halls_ui.rs`
(HUD, map, prompts on `bevy_ui`).
Env hooks (any of them makes the run ephemeral): `JUMPMAN_HALLS_NEW=1`, `_ROOM=<index|name>`, `_ABILITIES=all|LJ,WK,GP,WG,MT,VN`,
`_CAP=wing|metal|vanish`, `_GOD=1`, `_POS=x,y,z` (room units), `_FRAGMENTS=<n>`, `_KEY=1`, `_BOSSES=<mask>`, `_DISCOVER=all`,
`_SCREEN=map|prompt|dead|win`, `_SHOWCASE=1` (one of each foe), `_DEMO=wallkick|flutter|longjump|pound|north` (an autopilot that
performs the move, for screenshots).

## Gem Clash (experiment)
An original **arena brawler**, native-only (no browser version): two to four fighters (you as Mario plus up to three bots, or extra
local gamepads) in six small multi-level arenas, with throwable props, weapons, three gems per round and a timed power form. It is
a genre-inspired homage to the "grab everything, collect the gems, transform and fight" arena brawlers; the rules, arenas, items,
names and art direction are our own and nothing comes from any commercial game. Pick **Gem Clash** from the green experiment
buttons on the title or pause menu, or run `cargo run --release -- bob --experiment brawl`. A setup screen opens first (mode, arena,
opponents, bot level).

* **Fighters**: everyone (the player too) runs on one engine-free simulation at 30 Hz with SM64-flavoured moves: run, jump and a
  second jump in the air, a jab-jab-kick chain (the kick knocks down), a dive (B in the air), a ground pound with a shockwave
  (Z in the air), grab / throw (Z on the ground). The player is drawn as the real Mario model whose animation is driven from the
  fighter's state (it is **not** the full `MarioRuntime`: one shared rule set keeps player and bots fair and unit-testable); bots
  are Goomba, Bob-omb, Koopa, Bully, Chuckya and the boss King Bob-omb (SM64 actor models through `spawn_model`, clips playing).
  Knock-outs are by health bar (100 hp); knockback grows as health falls; a solid hit pops a gem out, a knock-down shakes them all
  loose; falling off an open arena costs 18 hp and puts you back on a spawn.
* **Items** (8 kinds, dropped from the sky every few seconds and scattered at the start): crate, barrel, rock (thrown for 11 / 16 /
  14 damage), Bob-omb (lit when picked up, explodes after about 2.6 s wherever it is: throw it), hammer (4 swings, 22 damage, big
  knockback), boomerang (flies out, returns, hits both ways), blaster (12 shots), 1-Up mushroom (heals 32). At most two weapons exist at once.
* **Gems and the power form**: three gems (Ember, Tide, Leaf) fall each round; hold all three and you transform for 14 s: bigger
  (x1.5), faster (x1.3), x1.5 damage dealt and x0.7 taken, plus **Nova** (an area blast, 24 damage, costs 2.5 s of form) and the
  **Seeker beam** (locks the nearest foe within 1500, 22 damage, costs 1.6 s). The gems are used up; a fresh batch falls a few
  seconds after the form ends. Bots chase gems, chase whoever carries them and use the specials.
* **Arenas** (each with its own set piece; open arenas have no walls): **Gearworks** (two lifts to long gantries, sliding platforms,
  open drops), **Ember Basin** (a lava tide rises every 26 s with a warning; the rocks stay safe), **Bumper Garden** (five bumper
  pillars fling fighters and items), **Splitrock Bridge** (seven planks crumble 0.5 s after you stand on them and return),
  **Gale Summit** (gusts from a random side, telegraphed, over a stepped tower and open edges), **Cannon Court** (the cannon lobs a
  telegraphed shell at the healthiest fighter every 5 s, faster in the last 35 s).
* **Modes**: **Versus** (best of three rounds, 100 s each; time-out goes to the healthier fighter, ties replay) and the single-player
  **Gauntlet**: six stages with escalating bots (Goomba on Bumper Garden up to a Hard Bully / Chuckya / Koopa trio on Gearworks) then
  King Bob-omb (340 hp, 2.3x size, hard to knock down, stomps) with two Goombas on Cannon Court; one round win clears a stage, you
  have three lives. Bot levels Easy / Normal / Hard differ in reaction time, combo use, dodging, item and gem greed, hazard
  awareness and aim lead.
* **Monsters** (setup row MONSTERS: Off / Few (default) / Many; `brawl_foes.rs`, child of `brawl_core.rs`): neutral Ocarina of
  Time / Banjo-Kazooie enemies themed per arena, hurting any fighter, with a respawn timer (14 s): Gearworks Peahats and Tektites,
  Ember Basin Octoroks and Mad Scrubs (rocks) on the dry rocks, Bumper Garden a charging Bigbutt plus Snippets and Grublins,
  Splitrock Bridge swooping Bats and Guays, Gale Summit Sir Slush lobbing snowballs (telegraphed landing ring) with Guays and
  Wolfos, Cannon Court Limbo, Shrapnel mines and a Deku Baba. Few = 2, Many = 4 per arena. Their hits are ordinary hits (knockback,
  gems shaken loose); every fighter move reaches them (punches, dive, pound, Nova, Seeker beam, blaster, thrown items, blasts); a
  KO leaves an item (a heart when someone is hurt). They stand only on solid, dry, bumper-free ground over the arena floor (flyers
  hover over it) and the bounds / balance property tests run with them on. Bots dodge rocks, steer around telegraphed lanes and
  mines, and go after nearby monsters when no rival is close (`Goal::Hunt`). `JUMPMAN_BRAWL_MONSTERS=off|few|many`.
* **Bots** (`brawl_ai.rs`): a goal state machine (wander, item, gem, chase, flee, heart, high ground) with a per-tick fight layer
  (punch / dive / pound / throw / hammer / blaster / boomerang / specials), edge, lava, bumper, plank and shell avoidance, no
  allocation per tick.
* **Camera**: a dynamic arena camera frames every fighter (feet and heads, with margins for the HUD and the touch buttons) by solving
  the distance from the field of view and the window aspect each frame, smoothed (zooms out fast, in slowly); a steeper pitch on
  phones and on Gearworks.
* **Controls**: stick moves; A jump (again in the air); B hit (jab-jab-kick, dive in the air, throw / use the held item); Z grab /
  throw on the ground, ground pound in the air. Keyboard: Space / Shift / Ctrl as ever, `F` grab / throw anywhere, `G` Nova, `H`
  Seeker beam; touch has JUMP, HIT and GRAB (labelled through `ButtonLabels`), L as an explicit grab / throw and NOVA / BEAM buttons;
  a gamepad adds North = Nova, RB = Seeker beam, LB = grab. Extra connected pads join as players 2-4 in Versus (South jump, West hit,
  East grab, North Nova, RB Beam, triggers pound) and replace bots. Menu: arrows / WASD + Enter or the on-screen buttons.
* **HUD**: a card per fighter (name, health bar, three gem slots, round pips, a power bar), round and clock between the cards, a big
  banner (ROUND / FIGHT / K.O. / power-up), hazard warnings and a hint line; compact on phones (smaller fonts, safe-area insets,
  room kept for the pause button).
* **Sound**: reuses the SM64 effects (punch / dive / pound / explosion / break box / splash / cannon), plus new effect kinds in
  `audio/mod.rs`: `gem1`..`gem3` (rising pings), `power_up` and `round_end`.
* **Persistence**: `brawl.json` beside the save files keeps the best Gauntlet stage, Gauntlet clears and Versus match wins; runs using
  test hooks never write it.

Code: `experiments/brawl_arena.rs` (seeded RNG, vector helpers, the six arenas and their set pieces), `brawl_core.rs` (rules:
fighters, moves, hits, items, projectiles, gems, power form, hazards, rounds, Versus / Gauntlet flow), `brawl_ai.rs` (bots),
`brawl_tests.rs` (about 45 engine-free tests: damage and knockback, combo, dive, pound, grab / throw, bomb fuse, hammer wear-out,
blaster ammo, boomerang return, heals, gem transform and timing, nova / beam, gem drops, round flow and best of three, time-out
and draws, void fall, lava, bumpers, cannon, wind, crumbling planks, lifts, bot sanity, determinism by seed, a bot-vs-bot soak of
every arena that always terminates, a full Gauntlet run, ally rules, drop caps and the **balance report**), `brawl.rs` (glue:
input, sound, camera, arena entities, Mario pose, flow, summary, record) and `brawl_view.rs` (`BrawlBridge`, pooled models, HUD,
menu, summary, touch / pad input). Balance report (`cargo test --release balance -- --nocapture`, one-round duels, same fighter
kind, seats swapped, 6 arenas x 10 seeds = 60 duels per row): Hard beats Normal 38-22, Normal beats Easy 48-12, Hard beats Easy 48-12, Normal mirror 34-26 (seat noise); four equal Normal bots, 48 matches: seat wins 11 / 11 / 12 / 14. About 55 fps with four fighters on an M-series Mac (measured while compiling, display-capped).
Env hooks (any state-changing one keeps the record untouched): `JUMPMAN_BRAWL_SEED=<n>`, `_MODE=versus|gauntlet`, `_ARENA=gear|ember|
bumper|bridge|gale|cannon|<0-5>` (also skips the setup screen), `_BOTS=<1-3>`, `_DIFF=easy|normal|hard`, `_STAGE=<0-5>`, `_ROUNDS=<n>`,
`_START=1`, `_DEMO=1` (a Hard bot plays your fighter), `_GEMS=<0-3>`, `_POWER=1`, `_ITEMS=hammer,bomb,blaster,...`, `_FIGHT=1` (skip the
countdown), `_T=<secs>` (arena clock; 16 is high tide, 7 a gust), `_HP=<slot>:<hp>[,...]`, `_GOD=1`, `_SPEED=<k>` (core ticks per step).
Phone-size screenshots: `JUMPMAN_WINDOW=874x402 JUMPMAN_TOUCH=1 JUMPMAN_SAFE_AREA=59,59,21,0`.

## Sunstone Shindig (game)
An original **board-game party mode**, native-only (no browser version), played on the **real Bob-omb Battlefield**: four
players (you plus three CPUs, or up to four people: hot-seat on the board, extra gamepads in the mini-games) race around a board
laid on the course floor for 6 rounds (5 / 6 / 8 on the title screen), a **physics mini-game** on a real spot of the battlefield is
played after every round, and the Sunstone, bought from a roaming Keeper, decides the winner. It is a genre-inspired homage to the
"dice-roll board plus mini-game collection" party games, but the rules, boards, spaces, items, mini-games, names and art direction
are our own; nothing is copied from any commercial game. It is in the **GAMES** menu (after Summit Race), or run
`cargo run --release -- bob --experiment party` (or `JUMPMAN_EXPERIMENT=party`). The pieces are the real SM64 Mario rig (four caps /
overalls colours) driven by the same `CrowdMario` runtime as the crowd modes, on the course's own collision. A session is about
8-12 minutes (six rounds of about 30-40 s of board turns plus a 30-35 s mini-game, and the closing ceremony).

* **Turn**: optionally use one item, then **ROLL**: a 1-10 number block spins and you tap **STOP** to freeze it (a timing roll;
  CPUs draw it from the seeded RNG). Walk that many spaces; at a fork the choices glow and are lettered **A / B** on the map. Passing
  **Home** pays 3 coins; passing the Keeper with 20 coins stops you to offer the Sunstone.
* **Spaces**, **items**, **the Sunstone**, **duels**, **mini-game formats** (free-for-all, 2v2, 1v3 from the space tints) and the
  **end awards** are as before: Coins +3, Pit -3, Event (10 outcomes), Gift, Shop, Warp, Duel (a two-player mini-game on the spot,
  the winner takes up to 5 coins), Hex and Keeper sites; Dash Die, Twin Dice, Keeper Whistle, Pickpocket; three bonus Sunstones
  (Coin Hoarder, Mini-game Master and one space-kind award). Most Sunstones wins, coins break ties. The **results ceremony** puts the
  four Marios on pedestals in the middle of the board.
* **Boards** (fixed layouts, each laid on a real part of the battlefield by `sites::BOARD_SITES`, every space on level, open ground
  with no tree, crate or post on it and every path walkable, checked by a test):
  * **Meadow Gates** (30 spaces, the meadow where Mario starts): two gate shortcuts across the middle; only one is open at a time and
    they swap every round.
  * **Windy Hills** (34, the eastern hills): three **updraft shortcuts** that exist only while the wind blows (re-rolled each round).
  * **Bob-omb Flats** (42, the flats by the start): three rings; a **Bob-omb barrage** pounds the outer ring from round 4 (it costs
    coins to stand or land there).
* **Mini-games**: every one is played by the four real Marios on Mario's own physics (run, jump, punch, dive) on a real spot of the
  battlefield, 30-35 s, with an intro card saying where and how, and a practice list on the title screen that keeps your best:
  * **Coin Scramble** (the hills east of the mountain): coins keep appearing on the slopes and ledges; gold ones are worth three.
  * **Summit Crown** (King Bob-omb's summit; the King sits this one out): hold the crown circle alone to score; punches and dives
    knock rivals out of it, and the summit's real edges throw them off the mountain (carried back up after a moment).
  * **Bob-omb Rain** (the field of wooden posts north of the start): Bob-ombs drop where red rings grow; a blast knocks you away and
    costs a heart, three and you are out. The rain thickens, aims at people more and the fuses shorten as the clock runs down.
  * **Star Tag** (the floating island): touch the Power Star to take it, it scores while you hold it (the holder runs a little
    slower); punch the holder to steal it; fall off the island and the star goes back to the middle.
  * **Goomba Stomp** (the high meadow in the north-west): Goombas wander in and chase you; jump on them to score, bounce from one onto
    the next for double; walking into one knocks you back and costs a point.
* **Controls**: board: big buttons (keyboard arrows / Tab + Enter or Space; gamepad d-pad + South). Mini-games: stick (WASD /
  arrows / left stick) runs relative to the camera, A (Space / South) jumps, B (Shift / J / West or East) punches, a punch in the air
  dives; on touch the standard pad shows only while a mini-game is played. Seats 2-4 of a multi-person game use the other gamepads
  in mini-games (without one, that seat is played by a CPU there).
* **CPU difficulty** (Easy / Normal / Hard): on the board it changes fork choices, item use, shop reserve and duel targets; in
  mini-games each game's bot policy changes reaction time, aim, timing (Goomba Stomp hops) and how readily it fights.
* **Save**: `party.json` beside the other saves: games, wins, best Sunstones per board and the best score per mini-game as played by a
  person. Test-hook runs never write it.

Code (`native/src/experiments/party/`): `common.rs` (seeded RNG, bot `Level`, `PadIn`, the stage draw list, ranking), `board.rs`,
`game.rs` + `game/` (the board-game core, unchanged in spirit), `minis/` (`field.rs`: an arena sampled from the course floor and
`Kin`, a kinematic stand-in for tests; `mod.rs`: the `MiniGame` contract, which reads the four `Body`s, returns `Drive`s for bots
and asks for knockbacks / pick-ups / bounces, plus `Session`; one module per game), `sites.rs` (where every board and arena lies
on the battlefield, sampled from its collision, with the scan tools that picked them), `app.rs`, `flow.rs`, `view.rs` (board props
draped on the course, mini-game props with the real Goomba, Bob-omb and Power Star models, the pieces and the 30 Hz physics step of
a mini-game: `step_session`), `ui.rs`.
Tests: the board core as before (every board reaches the end under autoplay for 5 / 6 / 8 rounds and 25 seeds, determinism, the
Sunstone economy, items, shop, formats, rewards, duels, gimmicks, awards); every mini-game's rules (coins and gold, the crown only
scores alone, punches knock, falls are carried back, blasts cost hearts, the star is stolen by a punch but not straight back, stomps
and chained stomps, bumps), every game terminates in every format and level, is deterministic, an idle player rarely wins, Hard bots
beat Easy ones (kinematic soak); the boards fit the real battlefield and every arena is real floor at the right height; and
`every_mini_game_plays_on_the_real_battlefield_with_mario_physics` plays all five on the real course with four full-physics Marios.
Env hooks (runs using `_SEED`, `_SKIP`, `_AUTOPLAY`, `_SCRIPT` or `_START` never touch the saved records):
`JUMPMAN_PARTY_BOARD=0|1|2`, `_MINIGAME=coins|crown|bombs|star|stomp` (open its intro card for practice), `_SEED=<n>`,
`_TURNS=4..8`, `_LEVEL=easy|normal|hard`, `_AUTOPLAY=1` (bots play every seat, short board animations), `_SKIP=<rounds>`,
`_START=title|minis|overview|results|shop|keeper|duel|branch|mini|miniresult`, `_REVEAL=<s>`, `_SCRIPT=...` (UI commands at times:
`roll stop choose.<space> keeper.<0|1> buy.<0-3> leave duel.<seat> item.<slot> target.<slot>.<seat> ack go again finish next
overview tap tile.<n> back start board.<n> minis practice.<key>`), `_FAST=1`, `_HUMANS=<n>`. `JUMPMAN_XP_LOG=<s>` prints the party's
state (screen, round, Sunstones, coins, the running mini-game's clock, scores and the four Marios' positions).
Balance (bots): `cargo test --release --lib party -- --ignored --nocapture`. Board games, 400 seeds of 6 rounds, four Normal CPUs:
seat win rates 20-28%; 2.6 / 2.3 / 1.6 Sunstones are bought per game on Meadow Gates / Windy Hills / Bob-omb Flats (plus the three
awards). Mini-games (kinematic, 80 seeds): seat shares 18-32%; a Hard bot beats three Easy ones 34% (Star Tag) to 100% (Goomba Stomp)
of the time.
Not verified: real touch and gamepad input in the mini-games (bots and scripted commands drive them), audio by ear, multi-person
mini-games with more than one gamepad, and how the bots feel to a person (they were only watched in headless screenshots).

## Game controllers (iOS and macOS)

`src/controller/` bridges GameController.framework (`gc_shim.m`, compiled by `build.rs`) into Bevy `Gamepad`
entities, so play input, menus, rebinding and every experiment read pads unchanged. Xbox, DualSense/DualShock 4,
Switch Pro and MFi pads work on iPhone and Mac (pair in Settings > Bluetooth; hold the pairing button until it flashes).
Layout is positional (A = bottom face button), Menu = Start (pause), View/Share/Create = Select, triggers are analog, the
Guide/PS/Home button is ignored. Several pads take player seats in connect order (the pad's LED shows the seat).
Losing a pad while playing pauses; the first connect hides the touch overlay on iPhone (touching the screen brings it back).
`JUMPMAN_FAKE_PAD=<1-4>` scripts virtual pads (walk forward, tap A every 2 s) through the same pipeline.
The old gilrs backend is available as `--features gilrs` (generic HID pads on desktop; it double-registers pads GameController also sees).

## Performance settings and ray tracing
Settings > AUDIO AND PERFORMANCE (saved in `settings.json`, all apply live, defaults off):
* **SHOW FPS** - a small pill at the top centre (below the course title, inside the safe area, clear of the HUD corners and touch
  controls): frames per second, average frame ms over 1 s, and the simulation tick rate. Works in menus, courses and every experiment
  (`src/perf.rs`; `JUMPMAN_FPS=1` prints the same numbers to stdout).
* **UNCAP FPS** - off = vsync (`PresentMode::AutoVsync`), on = `AutoNoVsync` (Immediate, else Mailbox) and the unfocused-window
  throttle is lifted (`WinitSettings`). On iPhone wgpu cannot turn display sync off (`CAMetalLayer.displaySyncEnabled` is macOS only),
  so the toggle instead asks for 80-120 Hz through a `CADisplayLink.preferredFrameRateRange` (`ios/Sources/refresh.m`; `Info.plist`
  has `CADisableMinimumFrameDurationOnPhone`); off asks for 30-60 Hz. The 30 Hz simulation is a fixed step with interpolated
  rendering, so frame rate never changes game speed (test `perf::tests::fixed_step_count_is_independent_of_frame_rate`).
  Measured on this Mac (Apple M5 Pro, 120 Hz display, windowed): uncapped runs at exactly 120.0 fps in menus, Castle Grounds and with
  enhanced lighting, i.e. windowed macOS still presents at the display rate; the app-side limiter is gone, the compositor's is not.
* **Light quality** (Off / On / Ray traced) - *On*: screen-space ambient occlusion (SSAO, high quality), Gaussian-filtered soft shadows with a
  4096 shadow map (2048 when off), prepasses and FXAA (SSAO requires MSAA off). The effect is **subtle** on the flat-lit N64 materials and it is
  **not ray tracing**. *Ray traced* is described below.
  Since the Bevy 0.20 / wgpu 30 upgrade a windowed, uncapped macOS run is no longer pinned to the display rate (Castle Grounds 1040x680 on the
  M5 Pro: ~440 fps off, ~320 fps On; the 0.16 build stopped at 120.0).

### Profiling and what was measured (CPU side, headless)
Tools: `JUMPMAN_LOAD_LOG=1` (one line per second: entities, `mesh_ents` / `in_view` / `casters`, `frame_ms`, **`cpu_ms`** = all-thread CPU per frame,
which stays meaningful when other processes load the machine; `=2` entity census, `=3` which entities had Transform / Visibility written this frame),
`JUMPMAN_THREADS=N` (cap the task pools), `JUMPMAN_EXEC=multi|main|render|single`, `JUMPMAN_SHADOW=full|light|N,dist`,
`JUMPMAN_HIDE_BEHIND_MENU=0`, and `cargo build --release --features profile-trace --target-dir target/prof` (writes a Chrome trace of every system and
render phase to the working directory; `scripts/trace_summary.py trace-*.json --skip-secs 7` prints ms per frame per span). Headless runs:
`JUMPMAN_OFFSCREEN=1280x720 JUMPMAN_UNCAP=1 JUMPMAN_COURSE=bob JUMPMAN_EXIT_AFTER=14 JUMPMAN_LOAD_LOG=1`.
Findings (Apple M5 Pro, release; game systems themselves are ~0.2 ms of a frame, the cost is Bevy's per-entity and per-draw work):
* The game runs ~1100 systems a frame, nearly all a few microseconds. Bevy's multi-threaded executor spends more dispatching them than it saves:
  all schedules now use the single-threaded executor (`configure_executors`, `src/lib.rs`); par_iter loops and asset loading keep the task pools.
  Phones already built without `multi_threaded`, so for them this only makes the desktop match.
* While the v3 title / character select is up its opaque UI covers the world camera; `perf::hide_world_behind_front_end` points that camera at an
  empty render layer (no shadow views, no draw phases). Phones get 2 shadow cascades over 80 units (`lighting::sun_cascades`), desktop keeps 4 over 150.
* Tried and dropped: `ClusterConfig::None` (Bevy 0.20 then fails to create its clustering dummy texture and quits) and `ClusterConfig::Single`
  (same per-frame cluster compute pass); neither saved anything. Enabling `multi_threaded` + pipelined rendering on phones is the biggest remaining
  CPU lever but needs a device to verify (big.LITTLE thread placement); not done.

**Regression note (Bevy 0.20 upgrade): matte specular.** Bevy 0.20 shades a roughness-1 dielectric with a visible specular lobe at the default
`reflectance` of 0.5, which gave Mario (and any glTF actor/scenery) per-triangle highlights, brighter blues and a hard-edged look compared with the
0.16 build. Normals were never the cause (one smooth normal per position, checked), nor shadows, tonemapping or vertex colours. `fx::matte_specular`
sets `reflectance = 0` on matte (`perceptual_roughness >= 0.99`, non-metallic, lit) materials as they are added, restoring the old smooth diffuse
look; verified by before/after crops of Mario, Link and Banjo. If a character looks glossy again, check that system first.

### Ray traced lighting (Bevy 0.20 / wgpu 30, `bevy_solari` 0.20.1)
The third Light quality choice is **Ray traced (hardware, restart)**. It is only offered when `lighting::probe` finds every wgpu feature in
`SolariPlugins::required_wgpu_features()` (EXPERIMENTAL_RAY_QUERY, binding arrays) on the high-performance adapter; wgpu-hal 30 reports ray
queries on Metal when macOS >= 15 / iOS >= 18 and the device answers `supportsRaytracing` + `supportsRaytracingFromRender`
(`wgpu-hal-30.0.1/src/metal/adapter.rs`). Solari makes the whole renderer deferred, so the tier is read at launch (`JUMPMAN_RT=rt` or the saved
setting) and the plugins + required features are installed only then; otherwise the game renders as before. The Settings note says
"ACTIVE" only when Solari really runs, "available, applies after restart" when chosen but not yet launched that way, and the reason when the
GPU cannot (iOS simulator, iPhones without Metal ray tracing). **iPhone is not promised**: the build compiles for iOS but ray queries need an
A17 Pro-class GPU and iOS 18 and nothing here was run on a device.
What the tier does (`src/lighting.rs`):
* Solari has no ambient light and treats misses as the environment map, so a 1x1 gradient cubemap built from the live `SkyPalette` is attached
  to the camera (`EnvironmentMapLight`, rebuilt when the palette moves). Without it every surface that does not face the sun was black.
* Solari's deferred path blacks out **unlit** materials (their colour goes into the emissive channel, which is multiplied by the camera exposure
  of ~1e-3) and **alpha-masked** ones: tree/bush billboards, Bob-omb, fences and the castle's cut-outs were black. Those materials are switched to
  `OpaqueRendererMethod::Forward`, which draws them as in the other tiers after Solari has lit the rest, and masked quads are kept out of the
  acceleration structure (they would trace as solid rectangles); the existing blob shadows cover them.
* Static `StandardMaterial` meshes get `RaytracingMesh3d` (missing UVs/tangents/u32 indices are filled in once). Skinned meshes, the sky dome,
  water, clip and other custom materials are not traced (they rasterise: lit by Solari when deferred, unlit otherwise, but without bounce light or
  casting traced shadows). Distance fog is not applied under Solari. Directional shadow maps are turned off (traced shadows replace them).
* Noise: Solari's only denoiser is NVIDIA DLSS-RR, so there is none here. The camera gets Bevy's `TemporalAntiAliasing` (jitter + motion-vector
  reprojection) on top of Solari's world cache; the first frames after a cut are noisy, then it converges. Turning ReSTIR on was tried and was
  noisier for this content, more samples were not needed.
Measured on this Mac (Apple M5 Pro, Castle Grounds, release, window 1040x680 logical, uncapped): off ~440 fps, On ~320 fps, ray traced ~420 fps;
Bob-omb Battlefield 1800x1000: On ~200, ray traced ~350, off ~365 (the scenes are tiny triangle counts; this is the presented frame rate).
Window-surface screenshots are black here when no window server session exists (also true for a stock Bevy 0.20 cube), so verification uses
`JUMPMAN_OFFSCREEN=WxH JUMPMAN_SCREENSHOT=out.png`, which renders the main camera into an image and saves that (the UI follows it).

## SM64 enemies of the castle and the first courses (group 1)

Thwomp (WF, with its dynamic slab collision), Piranha Plant and Bullet Bill (WF), Swoop, Scuttlebug (+ spawner), Monty Mole
(+ holes, rocks) and Snufit (+ bullets) (HMC, Scuttlebugs also in BBH), Spindrift (CCM), Mips (castle basement), butterflies (castle
grounds, WF) and the castle grounds birds are real behaviors now. Each module in `sim/src/behaviors/g1/` cites the decomp function
it ports (`reference/sm64/src/game/behaviors/*.inc.c`); movement, AI states, timers, hitboxes and loot counts are the decomp's,
while Mario's side of the interaction (bounce on top, hit from below, Snufit bullets, pure damage) goes through the sim's
simplified object manager (`g1/interact.rs`). `g1/anim.rs` keeps the decomp animation frame (start/loop/near-end rules) so state
machines that wait for an animation work; `render/g1_view.rs` picks the glb clip by decomp animation name and seeks it to that
frame. Placements are added by `scripts/export-sm64-g1-actors.py` (run it after `export-courses.py`; it is idempotent and tags
its objects `"g1": true`). Sounds go through `ObjectEvent::Sound` / `SoundLoop` using the real `SOUND_*` names (without the prefix) from
`assets/audio/music/sounds.json`, which holds all 441 ids of the decomp's `sounds.h`; any other module can request one with
`SfxCue::Sound { name, pos }` (world position, `None` = at Mario) or `SfxCue::SoundLoop` for sounds the game re-requests every
tick. `sim/src/behaviors/sounds.rs` derives the sounds of the simplified behaviors (Bob-omb, Boo, Bully, Whomp...) and the Bowser
animation sounds from state changes; `audio/mario_sounds.rs` and `audio/ambient.rs` cover Mario's actions and the level emitters;
`audio/sound_table_tests.rs` fails if any sound name in the sources is missing from the table. Not ported: the Mips star and dialog,
Thwomp squash action (one wedge of damage), triplet butterflies, particles. Tests: `sim/tests/g1_behaviors.rs`.

## Banjo-Kazooie worlds (geometry, collision, enemies, collectibles)
Banjo-Kazooie worlds are playable courses in the LEVELS tab (orange chip border, `Series::Banjo`, `bk_*` ids): Spiral
Mountain, Mumbo's Mountain, Treasure Trove Cove, Clanker's Cavern, Bubblegloop Swamp, Gobi's Valley, Freezeezy Peak, Rusty
Bucket Bay, Mad Monster Mansion and the four Click Clock Wood seasons. Mario, Link, Young Link and Banjo all walk them
with the SM64 physics. The worlds are static terrain plus the enemies and collectibles of their setup files (below) and the
doors, pipes, windows and lair doors that join them (see "Sub-areas, doors and warps"); there are no music or moving parts, and the
maps are "exploration only" (no star).
- `scripts/export-bk-levels.py` (stdlib only; shares the rarezip reader of `export-bk-banjo.py`; wired into the BYOR
  pipeline's `bk` step) reads each world's two level models from the ROM asset table (`*_OPA` and `*_XLU`, listed in the
  decomp's `mapModel.c`). Display lists are walked through the geo layout (nearest LOD, camera-area branches all on,
  selectors off) into one glTF per world (`assets/levels/bk_*/terrain.glb`: one primitive per texture/wrap, CI4/CI8/RGBA16/
  RGBA32 decoded to PNG, prelit vertex colours, cut-out textures `MASK`, the XLU model `BLEND`, unlit). The `BKCollisionList`
  triangles (deduplicated across cells) become the course JSON's `vertices`/`triangles`; two-sided flagged triangles are
  doubled; water-flagged triangles (`0x1E0000`) become `waterBoxes` (id 45, rasterised in 128-unit cells) so Mario swims
  while the model draws its own water (`fx/water` skips id 45). World units are scaled by 1.25 (the Banjo rig's scale).
- The course JSON also carries a `sky` object (gradient stops, fog colour and range) that `render/course_view.rs` and
  `fx/sky.rs` apply; courses without it keep the daylight dome.
- Spawns: Spiral Mountain is hand-picked; the others use `pick_spawn`, the lowest broad flat dry clearing. They are open
  ground, not the game's entry warps. Surface flags are not mapped to SM64 types yet (everything is "default"; steep BK
  slopes slide through SM64's slope rules); death is the SM64 height rule (lowest vertex - 500).
- Tests: `src/game/bk_tests.rs` (spawn floor exists, Mario stands, walks 50+ units in each direction, glb budgets).

### Enemies and collectibles of the BK worlds (all four characters fight them)
- `scripts/export-bk-setup.py` parses each map's **setup file** (ROM asset `map + 0x71C`; `gsworld_load` -> `cubeList_fromFile` ->
  `code7AF80_initCubeFromFile`: a grid of 1000-unit cubes holding 20-byte `NodeProp`s and 12-byte props) for the 14 exported
  worlds. Category-6 nodes are actors (`cube_spawnActors`: actor id, position, yaw in degrees, scale in percent); the sprite
  props are the notes (0x6D6), blue eggs (0x6D7), red (0x580) and gold (0x6D1) feathers. Enemies are written into each
  `assets/courses/bk_*.json` as `objects` entries `{"behavior": "bkEnemy", "param": actorId | scale% << 16}`; the pickups as
  `bkPickups` `[kind, x, y, z]`; `assets/courses/bk_setup_report.json` lists every placed actor id per world with the
  implemented / skipped split that `src/bk_enemies/tests.rs` checks. Positions are x1.25 like the terrain.
- `scripts/export-bk-enemies.py` exports 12 rigged models (`public/models/bk/enemies/*.json`, 1.1 MB: the Banjo rig format plus
  `states[]`, the decomp's `ActorAnimationInfo` table indexed by actor state, read from the C sources). The hood's clothes follow the
  Click Clock Wood season (`chgrublinhood_draw` appendages). Both exporters run in the BYOR `bk` step after the levels.
- Behavior: `sim/src/bk_enemy.rs`, ONE `ObjectBehaviorKind::BkEnemy` for all species, keeping the decomp's actor state numbers
  (`SimObject::action` is the BK state, so the animation table indexes it). Species and source functions: Grublin, Grublin Hood and
  Limbo (`humanoidBaddie_update`: idle/random chase/turn/alert counts/chase, speeds from each `*_initialize`), Ticker, Bigbutt
  (snort x3, charge 13 to 30 u/frame, slide, gore, knock-down 4 s), Snippet / Mutie Snippet (hit flips it for 3 s, the next hit kills),
  Sir Slush + snowball (tracks at 6 deg/frame, throws from 500..2750 units, 32-frame lob with the decomp's lead), Bat (roost,
  dive at 800 units, flap away, fall), Shrapnel (water mine, grows faster, explodes), Snare-bear (snap window) and the Beehive
  (breaks, heals one wedge). Not ported: see the skip list in `export-bk-setup.py` (Buzzbomb, Flibbit, Clucker, Caterpillar, Grille
  Chompa, Grimlet, Flotsam, Scarab: their models use the skeletal-animation path; bosses and minigame actors).
- Everything goes through the shared interaction pass, so **Mario** (punch, kick, stomp, ground pound, dive), **Link** (sword reach,
  arrows, bombs, hammer; `link::moves::hit_object`; the Z-target picks any `INTERACT_DAMAGE` object) and **Banjo** (claw, peck, Beak
  Buster, barge, eggs) all damage them; punches/kicks/eggs/sword are the decomp's `ow` (weak), the rest its `die` (strong). Contact
  hurts through `take_damage` (wedges and knockback for Mario and Banjo, hearts for Link's bridge). Defeat: puff, loot coins, a 25%
  health wedge; Banjo also gets notes, eggs or red feathers (`bk_enemies::enemy_drops`).
- App side `src/bk_enemies/`: skins the models on the CPU like Banjo (views only for the nearest 18 enemies within 6500 units,
  everything beyond 7000 is frozen and hidden), and streams the real collectibles into Banjo's pickup list (within 2600 units,
  at most 120 live), replacing the sandbox scatter in these worlds.
- Tests: `sim/tests/bk_enemies.rs` (22 engine-free), `src/bk_enemies/tests.rs` (setup counts per world, every placed actor
  implemented or skipped, models, pickup floors/streaming, scripted Mumbo's Mountain scenarios per character, Z-target).

### Sub-areas, doors and warps (every BK map with a level model)
- **Catalogue**: `scripts/bk-catalogue.py` reads the decomp (`mapModel.c` `sMapModelDescriptions`, `enum map_e`, the `WARP_*` exit
  enums, `sWarpFunctions` in `code_AD110.c` with the `warp_*` handlers of `code_956B0.c`, `nodeprop_getExitActorId`) and caches
  `scripts/data/bk-catalogue.json` (128 maps), which the exporters read, so a ROM-only checkout (BYOR) needs no decomp.
  `scripts/bk-maps.py` is the shared registry: 104 maps become courses, the other 24 are cutscene / intro / ending / file-select maps
  (listed with their reason in `bk_warp_report.json`). The 14 worlds keep their ids; every other map is `bk_<world>_<name>`
  (`bk_ttc_blubbers_ship`, `bk_mmm_bedroom`, `bk_gl_mm_lobby`, ...; 90 sub-areas: Treasure Trove Cove's ship, shell and sandcastle,
  Clanker's insides, Mr. Vile, Mumbo's skulls (8 maps, one model), Gobi's pyramids, the mansion's rooms, the ship's rooms and
  containers, Click Clock Wood's houses/hives/storage rooms per season, Gruntilda's Lair: 21 rooms, lobbies and puzzle rooms, Furnace
  Fun, Banjo's house, the battlements...). Maps that share a level model share one glb (74 + 14 = 88 files).
- **Picker**: the LEVELS tab shows "BANJO-KAZOOIE - WORLDS" (the 14) and a full-width "SUB-AREAS (90)" chip that expands the rest,
  grouped by world (`shell/bk_picker.rs`, `UiAction::ToggleBkSubAreas`); selecting a sub-area opens the list by itself.
- **Warps** (`scripts/export-bk-setup.py`): the setup nodes with category 3 are *warps* (box triggers: position + radius, handler
  index into `sWarpFunctions`); the handler names a target map and an *exit id*; exits are marked in the target's setup by an actor
  node (`nodeprop_getExitActorId`): arrival position + yaw. They become the course JSON's `warps` (`warpTo`, `warpEntry
  "bk_exit_<n>"`, `kind`: setup / return / mirror) and `warpSpawns` (the SM64 course mechanism: the sim's `warp` object ->
  `ObjectEvent::Warp` -> `Progress::begin_warp`; for `bk_*` -> `bk_*` an iris wipe (`WipeKind::Circle`) closes, the map loads
  with health carried over and Mario arrives at the exit, facing its yaw). `warp.rs` reads `param = radius/10 + 1000 * height/10`
  (SM64 params stay below 1000) so the cylinder covers BK's box; the generic 8000-unit object cull exempts warps.
  Arrival points are pushed along their facing direction until outside every trigger of their map (no bouncing) and only
  points with ground under them are kept (Clanker's teeth/gills and Freezeezy Peak's top hang in the air: those warps land on the
  map's first supported entry instead; listed under `retargeted`).
- **What the game does by script, replaced here**: leaving a world is the pause menu's "exit to Gruntilda's lair" (`pauseMenu.c`
  `D_8036C560`): each world gets a blue *return pad* on its entrance that warps to the lobby exit that table names; one-way
  entrances that an actor triggers in the game (Clanker's gills, Mr. Vile's nostrils, the rain barrel, Loggo...) get a grey
  *mirror pad* at their arrival point. Doors are open (no note-door / Jiggy-door locks: the door actors are not exported, so
  nothing locks them; a "lock doors by notes" setting is not implemented). Warps that are not map changes (orange pads, Jiggy pads,
  cutscene targets, the hard-coded Sharkfood exit) are skipped with a reason in `assets/courses/bk_warp_report.json`.
  Four maps are only entered by scripts (Furnace Fun, the Dingpot room, the battlements, Sharkfood Island): exported, listed
  under `unreachable` and selectable from the picker.
- **Doors you see**: `src/bk_warps/` draws a ring on the floor under every trigger (gold: map door/pipe/window, green: a lair
  door that opens a world, blue: return pad, grey: mirror pad). The door/pipe/window *actors* themselves are not exported.
- **Budget**: the 14 worlds are 5.6 MB of glb, the 74 unique sub-area models 8.9 MB (88 files, 14.4 MB), course JSON 4.9 MB; the 90
  sub-areas draw 97k triangles in total (largest: the mansion 5.1k, Click Clock Wood winter 5.1k tris / 92 materials).
- **Graph**: 361 warps over 104 maps; 100 are reachable from Spiral Mountain through warps and every connection has a way back.
  A straight walk from the nearest arrival point reaches 211 of the 361 triggers (`bk_door_coverage`, ignored test); the others
  are windows, pipes and ledges that need the game's climbing and jumping.
- Tests: `src/game/bk_tests.rs` (all 104 maps: spawn floor, Mario stands/swims, walks (corridors: one open axis), glb budgets),
  `src/game/bk_warp_tests.rs` (exit graph from the JSON: every warp targets an exported map and entry, reachability from Spiral
  Mountain with an explicit unreachable list, no one-way connections, arrivals have floor and are outside triggers; scripted
  walks through `GameSim` + `Progress`: Spiral Mountain -> lair -> Mumbo's Mountain -> lair, the mansion's church, the ship's
  kitchen, Banjo and Link), `src/game/bk_totals_tests.rs` (100 notes per world over its maps).

## Super Mario 64: the world graph, the cap levels and the stars

`scripts/sm64_world.py` (imported by `export-courses.py`, run by the BYOR pipeline) exports what the original TypeScript export left out:
the **castle courtyard**, the three **cap levels** (`cotmc`, `vcutm`, `wmotr`) and the second/third areas of lll (volcano), ssl (pyramid,
Eyerok room), sl (igloo), thi (tiny island, Wiggler's cave), ttm (the slide) and wdw (downtown) as `assets/courses/<id>[.<area>].json`.
Together with the 26 levels from before that is all 30 playable levels (31 `DEFINE_LEVEL`s minus the ending, which is the native Peach
cutscene). It also writes `assets/courses/sm64_warp_report.json`, the decomp's warp graph (every `WARP_NODE` trigger, door, pipe, fading
warp, painting-warp floor, instant warp and death / star / warp-floor exit).

* **Extensions**: courses that already existed get their additions (more warps and pipes, arrival points, fading warps, the courtyard door,
  the BBH cage, metal / vanish / star boxes, painting nodes, death and star exits) in `<id>.ext.json`. `course_data::read_course_value`
  merges it (arrays append, objects merge); the golden fixtures that replay the TypeScript sim (`game_tests`, `longrun_tests`,
  `warps_tests` ...) run with extensions off (`course_data::set_extensions`, off by default in unit tests, always on in the app), so they
  stay bit-exact. New content tests call `set_extensions(true)`.
* **Engine**: same-course area swaps through pipes / warps / instant-warp floors / painting-warp floors (`flow.rs` `swappable`, areas
  listed in `game/sm64_areas.rs`), `successCourse` (VCutM -> grounds node 08, BBH -> courtyard), the 12-star gate of the BBH cage
  (`warpGates`), three cap switches with save flags 2 / 4 / 8 (`save.rs`, drawn by `progress/cap_view.rs`) and metal / vanish ! boxes
  (`wingBox` with param 1 / 2, the box kind of `EXCLAMATION_BOX_BP_*`).
* **Not modelled**: the moat drain (`SAVE_FLAG_MOAT_DRAINED`: the grills over the VCutM hole are not in the collision, so it is
  reachable at once), Toad and MIPS castle stars, the behaviors listed in [SM64_STARS.md](SM64_STARS.md).
* **Star audit**: `python3 scripts/sm64-star-audit.py` regenerates [SM64_STARS.md](SM64_STARS.md) (all 120 stars and 3 cap switches:
  completable or blocked by which behavior); `--check` fails when the file is stale.
* Tests: `src/game/sm64_warp_tests.rs` (every level exported; every decomp warp has a mechanism in the JSON; arrivals exist; reachability
  from the castle grounds; a way back everywhere; scripted warp steps through `GameSim` + `Progress`), `src/game/sm64_world_tests.rs`
  (spawn floors, walking, arrivals, cap levels, courtyard), `src/progress/sm64_progress_tests.rs` (120-star count, star doors 1 / 3 / 8 /
  30 / 50, key doors, cap switch flags and boxes, the BBH gate, star exits, coin records).

## Ocarina of Time enemies in the OoT courses

`scripts/export-oot-enemies.py` reads the room actor lists of every exported OoT scene (the same
collision-bounds transform as `export-oot-courses.py`) and writes `assets/levels/oot_enemies/<course>.json`
(placements: kind, position, yaw, params, room; `EnEncount1` spawners; the enemy-like actors it skips),
one skinned glb per kind (`actor_model` from the course exporter, ROM skeleton + clips) and the Rust tables
`native/sim/src/oot_enemy/{tables,drop_table}.rs` (every overlay's `DamageTable`, `sItemDropIds`,
`sDropQuantities`, parsed from the decomp C). The BYOR `do_oot` runs it after the courses.

* `native/sim/src/oot_enemy/` (engine-free, 24 unit tests): hit points, damage rows by weapon, drop rolls
  (`Item_DropCollectibleRandom`, age-aware), AI per kind (Deku Baba / Big / Withered, Gohma larva, Skulltula,
  Gold Skulltula, Peahat, Tektite blue/red, Octorok, Mad Scrub, Wolfos, Guay, Leever + the Leever spawner),
  Octorok/Scrub shots with shield reflection, active-radius sleeping (9000 units).
* `native/src/zelda_enemies/` (Bevy glue, 7 course tests): spawns from the placement file, steps the field after the
  player's tick, applies the player's blows, hurts the player, rolls drops (Link: hearts, rupees, ammo, magic;
  Mario/Banjo: wedges and coins), draws models (Baba stems are separate pieces), shots and drops, and publishes the
  enemies to Link's Z-focus. Link's projectiles reach them through `LinkEvent::HitExtra` (ids from `TARGET_BASE`).
* Who hits them: Link's `swing_damage` rows (sword, stick, hammer, spin, jump slash) and `Dmg` of arrows, seeds,
  boomerang, hookshot, bombs and magic; Mario and Banjo through the shared SM64 attack states (punch/kick/dive and so
  Beak Barge and Beak Bomb, slide kick, ground pound and so Beak Buster, stomping from above, Wonderwing) mapped to
  `Dmg` rows, plus Banjo's eggs. They hurt everyone through `take_damage` (Link's hearts lose exactly the C damage).
* Test hooks: none needed; walk to the placements (`assets/levels/oot_enemies/<course>.json`), e.g. `jumpman deku_tree`
  with `JUMPMAN_ZELDA_POS`, `JUMPMAN_CHARACTER=link|mario|banjo`.

## SM64 surface objects, Tick Tock Clock, the sky courses and the Bowser fights
`native/sim/src/solids/` is a small port of the decomp's surface-object model (`OBJ_LIST_SURFACE`): each object carries the `o*` fields of its behavior, collision is re-transformed every frame with `mtxf_rotate_zxy_and_translate` (s16-truncated vertices, `SURFACE_FLAG_DYNAMIC`) and Mario is carried by `apply_platform_displacement`. Behaviors: all nine Tick Tock Clock objects (`ttc_*.inc.c`: rotating cubes/prisms, hexagon/triangle cogs, clock hand and 2D gears, pendulums, spinners, treadmills, push blocks, pit block, elevators) driven by `gTTCSpeedSetting`; Rainbow Ride and Bowser in the Dark World / Fire Sea / Sky platforms (sliding platform 2, squarish path platforms, octagons, swinging platforms, ferris wheels, activated back-and-forth platforms, sinking and cage platforms, squishable platform, tilting pyramids, seesaws, elevator, rotating bridge, cruiser wings, platform-on-track carpets and BitFS grate, the purple switch with the collapsing staircases / tricky triangles); and the two Bowser arena parts (tilting lava platform, falling sky platforms). `scripts/export-sm64-solids.py` post-processes `assets/courses/<level>.json` (run it after `export-courses.py`) and writes `solids` plus the collision meshes; `native/src/objects/solids.rs` steps them before the main tick and draws them.

`behaviors/bowser_sm64.rs` is a faithful port of `bowser.inc.c` (the 20 actions with the animation-frame checks driven by the real `bowser_seg6_anims` lengths, tail grab and swing throw, mines, 3-health Bowser Sky, the BitFS tilt, the defeat sequence ending in the key / Grand Star event) plus bombs, breath/sky/floor flames, the BitS shock wave and `bhvFlamethrower` jets. It is its own kind (`sm64Bowser`) so the older simplified `bowser` and its golden stay untouched: the exported `objects` of the arenas keep `bowser` / `bowserMine` (and their static platform collision, tagged `STATIC_SOLID_TAG`) for the TypeScript goldens, and `native/src/game/sm64_upgrade.rs` swaps in the faithful kinds, spawns the `sm64Objects` (flame jets) and drops the static platform collision when the Bevy layer starts a course. Rainbow Ride's terrain was exported with both `#ifdef VERSION_JP` vertex lists (ghost triangles across the whole level); `export-courses.py` now keeps the US list (`us_version`) and `export-sm64-solids.py` re-exports rr, so rr is skipped in `longrun_matches_typescript` and `app_layer_matches_typescript` (their fixtures recorded the bad data). Lethal Lava Land (`lll`) has the same `#ifdef` in its collision and still needs a re-export.

## Offline
The native app is inherently offline; there is no service worker equivalent to `src/offline.ts` /
`scripts/build-offline.mjs` to port. The Rust code makes no network requests (no HTTP client dependency, no URL fetches;
Bevy's web asset sources are not enabled) and reads only files under the assets root (`JUMPMAN_ASSETS`, or the bundle's
`Contents/Resources/assets` + `public/models` made by `package-mac.sh`). Saves are local files.

## SM64 courses 7-13: Lethal Lava Land, Shifting Sand Land, Dire Dire Docks, Snowman's Land, Wet-Dry World, Tall Tall Mountain, Tiny-Huge Island

Behaviors live in `native/sim/src/behaviors/g2/` (one file per course family plus `obj.rs` / `phys.rs` / `dyn_collision.rs` /
`interact.rs` helpers) and are ported function by function from `src/game/behaviors/*.inc.c`; every function names its decomp source.
`scripts/export_sm64_g2.py` (called by `export-courses.py`; `JUMPMAN_EXPORT_ONLY=lll,ssl` limits a run) writes the placements,
the collision models (`extraCollision` keys `g2/<symbol>`) and the in-level warps, and exports the extra areas (LLL volcano, SSL pyramid,
SL igloo, WDW downtown, THI tiny island and Wiggler's cave). Platforms rebuild their collision each frame and carry Mario like
`platform_displacement.c`; areas are swapped in place by the existing linked-area machinery (`progress::flow::has_area`).
What each course has: LLL all platforms, fire, the Bowser puzzle, the volcano; SSL pyramid top / elevator / walls, Tox Boxes, Grindels, Spindel;
WDW the water-level puzzle (7 diamonds), arrow lifts, floating platforms, express elevator, hidden platforms; THI the huge/tiny islands joined by pipes,
the pool drain and the Fire Piranha Plants; DDD poles and Sushi sharks; amps in SL / WDW / SSL; the TTM rolling log; SL's Big Chill Bully (the Big Bully
stand-in). Not ported: Tweester, Eyerok, Skeeter, Wiggler, Bubba, Ukiki and its cage, Monty Moles, Manta Ray and rings, jet stream rings, Chirp Chirp,
Mr. I, the SL snowman wind / mound / walking penguin / igloo barrier, sounds and particles. Tests: `sim/tests/g2_lll.rs`, `sim/tests/g2_courses.rs`,
`src/game/g2_tests.rs`. Screenshots (`screenshots/sm64-group2/`): `JUMPMAN_TELEPORT=3968,200,700,0` (yaw in degrees) puts Mario on an LLL platform, `jumpman lll --act 5`
+ `JUMPMAN_TELEPORT=0,120,0` walks into the volcano warp. The group-2 objects, pipes, extra areas and warps load only with `CourseRequest::g2` (on in the game,
off under `cfg(test)` so the TypeScript goldens in `longrun_tests` / `warps_tests` replay the old object lists). Two app bugs found on the way and fixed:
`sim_plugin::tick` drained `sim.events` before `Progress` read them (no warp, star or area event ever reached the progression layer in the running app) and
`tag_new` / `rebuild_course_views` despawned Bevy resource entities (every course switch panicked).

## Architecture map
- `sim/src`: `math`, `surfaces`, `collision`, `mario_*`, `actions/*` (one file per TS action file), `object*`,
  `behaviors/*`, `characters`; no engine dependency.
- `src/game`: course/catalogue loading and `GameSim` (30 Hz tick). `sim_plugin.rs` drives it from `FixedUpdate`.
- `src/input.rs`, `camera/`, `render/`, `fx/`, `hud.rs`: presentation. `audio/`: SM64 sequence player (wasm in wasmi).
- `src/progress`: saves, warps, stars, doors, wipes. `src/shell`: title/pause/settings UI. `src/objects`, `zelda/`,
  `characters/`, `experiments/`: gameplay extras.

## Tests and golden fixtures
`cargo test --workspace --locked` (about 300 tests). Sim tests in `sim/tests/` compare against JSON fixtures
in `sim/tests/fixtures/` that are generated from the TypeScript code and committed; values must match bit-for-bit.
Regenerate from the repo root after changing TS sim code:

```sh
GEN_RUST_FIXTURES=1 pnpm vitest run tests/rustFixtures.gen.test.ts
cd native && cargo test --workspace
```

CI: `.github/workflows/rust.yml` runs tests (blocking) and clippy (non-blocking) on macOS for changes under `native/`.

## iOS / TestFlight

`ios/` holds an Xcode wrapper around the game as a Rust static library (`jumpman_game`, entry point `main_rs`).

```sh
# one-time
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
# simulator build (no signing)
xcodebuild -project ios/Jumpman.xcodeproj -scheme Jumpman -configuration Release -sdk iphonesimulator \
  -derivedDataPath /tmp/jumpman-ios CODE_SIGNING_ALLOWED=NO build
codesign --force --sign - /tmp/jumpman-ios/Build/Products/Release-iphonesimulator/Jumpman.app
xcrun simctl install booted /tmp/jumpman-ios/Build/Products/Release-iphonesimulator/Jumpman.app
SIMCTL_CHILD_JUMPMAN_TOUCH=1 xcrun simctl launch booted com.anf.jumpman
# TestFlight
TEAM=ABCDE12345 BUNDLE_ID=com.you.jumpman UPLOAD=1 ./package-ios.sh
```

Notes: iOS 26+ requires the UIScene life cycle, which winit 0.30 does not use, so `ios/Sources/main.m`
swizzles `UIWindow initWithFrame:` to attach winit's window to the connected scene. The window is
borderless fullscreen so Bevy sees the real size; menus use the compact phone layout (`shell::menu_layout`, see Menus).
Touch controls use fixed safe-area margins (`touch.rs`). Saves/settings live in the app container.

Universal app (iPhone + iPad, `TARGETED_DEVICE_FAMILY = "1,2"`): iPhone stays landscape-only; iPad rotates freely
(`UISupportedInterfaceOrientations~ipad`, all four). `UIRequiresFullScreen` stays YES, so Split View / Slide Over /
Stage Manager resizing is opted out (the window is always the full screen; rotation still resizes it and the menus,
touch controls and cameras re-layout from the window size). iPads use the desktop menu layout in landscape and the
compact one in portrait (width < 960). The single 1024 AppIcon covers the iPad icon sizes. Layout check without a
device: `JUMPMAN_WINDOW=1180x820 JUMPMAN_SAFE_AREA=0,0,20,0 JUMPMAN_TOUCH=1` on the desktop build. App Store Connect
(not TestFlight) needs iPad screenshots at submission.

### iOS with ROM import (JumpmanBYOR)

A second target in the same Xcode project, `JumpmanBYOR` (bundle id `com.anf.jumpman.byor`, "Jumpman Medley (BYOR)"), ships **no
ROM-derived assets**: the user imports their own ROMs on the device and everything is extracted in-process by the pure-Rust
`byor-rs` importer (no Python on the device); `xcodebuild -scheme JumpmanBYOR` as above. The existing `Jumpman`
target and `package-ios.sh` are untouched. Design, measurements, App Store risks and the one-time App Store Connect step:
`IOS_IMPORT.md`; user flow and test hook: `BYOR.md`.


## Mario Kart 64 free roam

Choose **Mario Kart 64** in the experiment menu, or launch directly:

```sh
cargo run --release -- playground --experiment kart
```

Uses the same `public/mk64/` export as the Three.js version. From the repository
root run `pnpm export:mk64 reference/roms/mk64-us-1.0.z64` once. The exporter
checks the US ROM checksum; the ROM is never copied or bundled. Mac and iOS
packaging copy the generated track, textures and sprite atlas.

**W/S** accelerate, brake and reverse; **A/D** steer. The gamepad or touch stick
also works. **F** or the dock's **Get out** button parks the kart
and switches to Mario's full native walking/jumping simulation. Return nearby
and press it again to get in. **R** or the **Reset** button resets both to the
starting line. **X** leaves the experiment.

Luigi Raceway geometry and textures and the occupied kart's directional sprites
come from MK64. Driving is a port of MK64's decompiled player physics (`kart_physics.rs`, matching
`kartPhysics.ts` via a shared golden trace in `kart_physics_trace.txt`), run at 60 Hz as two updates per sim tick;
**Space/A** hops and drifts. Ground contact follows the decomp (`func_8003F46C`/`func_8003E9EC` floor reaction,
`func_8003F734`/`func_8003FBAC`/`func_8002C954` wall bounces with the per-normal restitution values, `slopeAccel`
from the four tyre heights of `func_80029B4C`, the brake-hold force). Falling off the course triggers a Lakitu
rescue (`kart_rescue.rs`): fade to black, back on the nearest path node facing down the track, fade in. The empty
parked kart is a procedural mesh.

On phones (touch overlay showing, window under 520 px tall) the title card is compact and finger-worded and steps
aside after 12 s; the A button is relabelled **HOP/DRIFT** (gold while a drift charges, orange on the mini-turbo),
B **ITEM** (**GET IN** on foot), Z **BRAKE** (`touch::ButtonLabels`, set through `Host::labels`), the dock sits between the stick and
the A/B grid above the home indicator (`dock::touch_dock_insets`), and the status line shows `DRIFT [##] RELEASE` /
`MINI-TURBO!`. Verify at phone size with
`JUMPMAN_WINDOW=874x402 JUMPMAN_TOUCH=1 JUMPMAN_EXPERIMENT=kart JUMPMAN_SCREENSHOT=out.png JUMPMAN_EXIT_AFTER=7`. `cargo test --lib experiments::kart::tests` verifies driving and transfers;
the extracted-track test also runs when the local ROM export is present.

### Items, camera, effects and sound

You arrive in free roam **with item boxes** (the `Phase::Practice` of `kart_race.rs`: the player alone, six box stations along
the lap, no countdown, laps or CPUs; `R` restarts it). Drive through a box for the roulette in the item window (top right,
`KartHud`, icons from `public/mk64/item-*.png`), then **E**, **Shift**, gamepad **B** or the touch item button uses the mushroom,
banana or green shell; the gold **Race · T** dock button starts the race below. Test hooks for screenshots:
`JUMPMAN_KART_ITEM=mushroom|banana|shell` hands the free-roam player that item 0.5 s in, `JUMPMAN_KART_ITEM_USE=1` uses it at 1.5 s.

The chase camera is the one from MK64's `camera.c` (`kart_camera.rs`, the twin of `kartCamera.ts`, tested with the same numbers):
eye 50 behind and 9.5 up, look-at 70 ahead, 0.4/0.15 follow per 60 Hz frame, a lagging heading with the drift swing, vertical FOV 40
(48 mushroom, 58 spinout), mushroom push-in and wall-bump kick; two camera updates per sim tick, blended by `host.alpha`.
Kart presentation follows `render_player.c` / `kart_dma.c` / `code_80057C60.c`:

* **Sprites** (`kart_sprite.rs` engine-free tables + tests, `kart_sprite_view.rs` placement). Each racer is a 64 x 64 frame chosen
  from 321 per character (`<racer>-kart-frames.png`, 16 x 21 cells, exported for all 8 racers): `func_8002934C` picks the
  slope group (`func_80029200`, `slopeAccel` thresholds 2/3/7/10 degrees, 9 groups) and the view angle
  `camera heading + kart heading + unk_0C0` (the drift slip angle turns the sprite, there are no steering-lean frames) in 2.86 degree
  steps up to 57 degrees, then 9 degree steps (35 frames, frame 20 is never used for driving), mirrored for the other side;
  spin-outs use the `Table1` groups in 9 degree steps. The quad is 18 x 18 course units x 0.75 (`gCharacterSize`) = 108 sim units
  (it was 144), a vertical billboard (tilted to the camera only in the air) 4.5 course units towards the camera, rolled by the
  road's cross slope and pitch (`unk_0CC` / `unk_0D4`). Tumble frames 289-320 are exported but not used: the native race has no tumble.
* **Shadow**: `gTextureKartShadow` (64 x 64 kart-shaped I8, `mk64-kart-shadow.png`) on an 18 x 18 unit quad x 0.75, turned with
  the displayed heading, lying on the floor 1 unit up and 2 units towards the camera, scaled `1 - 0.02 * height` while airborne
  and dropped beyond 50 units (`render_player_shadow`, `render_player`). MK64 has no item shadows.
* **Particles** (`kart_puffs.rs`, ticked at 30 Hz as ring pools of 10 slots like the game, positions re-evaluated each frame from
  the interpolated kart): exhaust puffs behind the tailpipe on every kart (`func_80060504`: 3 in 5 chance per tick with the
  throttle, 3 in 14 without; 12 ticks; scale 0.5 + 0.07 per tick, alpha 112 minus 3 per tick; yellow and 128 under a mushroom),
  drift smoke from the outside back tyre every 3 ticks (white, yellow, orange by drift tier; 16 x 16 texture, 32 x 32 after 50
  drift ticks), tyre grass from the back tyres above 10 km/h, mushroom sparks circling the player. Asphalt kicks up no dust in
  MK64. `kart_fx.rs` keeps the stars of a spun-out kart and the item-box shards.
  Test hooks: `JUMPMAN_KART_FX=drift0|drift1|drift2|boost|grass|spin|turn` (`turn` walks the sprite through every view angle, `spin` through the
  spin-out table).

Music is the real thing (see **Mario Kart 64 music** below). Sound effects are synthesised (the MK64 SFX are not wired): `kart_audio.rs` streams a `KartSynth` as a Bevy audio source
while the experiment is active, playing the layer tables of `assets/audio/kart-voices.json` (shared with `kartAudio.ts`) plus a
looped engine note whose pitch follows the speed and a skid layer; it follows the global mute (`GameAudio::is_muted`). The
experiment reaches it through module functions (`kart_audio::set_engine/play/set_active`), so `Host` did not grow a field. Cue
logic is `kart_sound.rs`. `JUMPMAN_NO_AUDIO=1` skips the stream. Not verified by ear.

### Mario Kart 64 items and kart effects

All 15 MK64 items are ported from the decomp (`experiments/kart_items.rs`, engine-free, 60 Hz actor updates; the curve
tables in `kart_item_curves.rs`): banana, banana bunch (five trailing, Z drops / stick-up throws one), green shell (held
behind, swung to the front on release, stick down throws it back; bounces at speed 4), triple green / triple red (orbit
at radius 8, spawned at the decomp's parent angles, one fired per press), red shell (`RED_SHELL_LOCK_ON` on the kart one
place ahead after 30 frames; the leader's follows the road), blue spiny shell (follows the road to the leader, tumbles
anyone it touches, dies only on its target), thunderbolt (every other kart: strike spin, shrink to 0.7 for 460 frames,
thrust x 0.6), fake item box (held, dropped, grows, owner safe for 100 frames, vertical tumble), star (10 s, hits
nobody can land, grass drag off), boo (7 s fade to alpha 0x60, passes through items and karts; GP: 81 % chance of a fresh
item, versus: steals one), mushroom / double / triple (40-frame stack delay) and the super mushroom (600 frames of free
boosts). The roulette uses the ROM's `common_grand_prix_{human,cpu}_item_curve` rows (4-kart ranks mapped onto the 8
rows). What the items do to a kart is `experiments/kart_effects.rs`: `apply_triggers` with the `func_8002B5C0`
masks and the `apply_effect` set listed in `DECOMP_TALLY.md`, kart-vs-kart bumping `func_802903D8` (character weights,
a star wins), the rocket start (`func_8002A704`; the window is approximate) and the early-start wobble.

Controls: **E / Shift / B / touch ITEM** uses the item; B held keeps a banana, fake box or single shell trailing and
letting go drops / fires it (stick up throws forward, stick down backwards); a key or touch tap uses and releases at once.
The CPUs use items through the same pad: `kart_cpu::CpuItemStrategy` (`cpu_use_item_strategy`) draws from the CPU
curve on the decomp timer and calls `KartRace::cpu_item_use(i, ItemUse { press, release, stick_x, stick_y })`; like the
game, CPUs break item boxes but take nothing from them. An outside controller (tests) sets `external_cpu_items` to stop it. Sounds: race `Event`s map onto the synth cues in
`kart_sound.rs`; `KartRace::item_events` (`ItemEvent::{Roll, Got, Use, Release, Hit, Pop, Bounce, Thunder, Steal, LockOn,
Orbit}`) carries the finer cues for the SFX port. Exported by `scripts/export-mk64.py` (BYOR regenerates them):
`public/mk64/item-curves.json`, `public/mk64/mk64-red-shell.png` (green strip, `init_red_shell_texture` palette),
`public/mk64/mk64-blue-shell.png`; the HUD icons are the existing `hud-item-*.png`. Hooks: `JUMPMAN_KART_RACE=<icon>`
(e.g. `triple-green-shell`, `star`, `thunder-bolt`) hands the player that item 0.5 s after GO, `JUMPMAN_KART_ITEM=<icon>`
in free roam, `JUMPMAN_KART_ITEM=props` puts bananas, the three shells and a fake box on the track. Tests:
`cargo test --lib experiments::kart_`.

### Mario Kart 64 music

All 20 course themes, the start fanfare, the final-lap change, the finish fanfares and the results theme play through **the game's own sound
library**, not a re-composition. `reference/mk64/src/audio/*.c` (the sequence player, instrument/envelope/reverb code and `external.c`, the
game-side music logic) descends from SM64's EU audio code, so the SM64 wasm cannot play it (other sequence commands, other bank layout, a
different microcode). It is compiled to WebAssembly (WASI SDK 34) with only two textual fixes for little endian and a host layer
(`scripts/music/mk64/player.c`: libultra message queues, "DMA" = memcpy from the embedded ROM blobs, an AI buffer model) plus `rsp.c`, an
interpreter for the `Acmd` command list the library emits (what the console's RSP task would run) that feeds the portable mixer of sm64-port
(`src/pc/mixer.c`, the same microcode family). `native/src/mk64_music/` runs it in `wasmi` on its own thread next to the SM64 engine
(`audio/`): 26.8 kHz stereo, one video frame (1/60 s) per render call, the way the game's audio thread paces it.

* **Data (BYOR)**: no ROM bytes in the repository's code: `scripts/music/mk64-template.wasm` is the engine CODE with its four data blobs
  zero-filled (like `sm64-us-template.wasm`). `scripts/export-mk64-music.py <ROM>` (stdlib only; registered in `byor/pipeline.py` `do_mk64`
  after `export-mk64.py`) reads the sequence archive (30 sequences), the instrument banks (21 banks, 452 samples) and the VADPCM sample table
  from the US 1.0 ROM, converts the C structs the library walks to little endian (a field-by-field walk with range checks; envelopes stay
  big endian because the library byte-swaps them itself), patches them into the template and writes `assets/audio/music/mk64/mk64-audio.wasm`
  (2.6 MB) and `sequences.json` (per sequence: tempo, channels, loop / duration parsed from the sequence script, used by the tests). The full
  build commits both files; a BYOR install produces byte-identical ones. Engine rebuild (maintainers):
  `scripts/render-music-mk64.py --port <sm64-port @ 2b17d08> --wasi-sdk <34>` (patches: two struct layouts mirrored for little endian, the
  N64-pointer check in `get_drum`, `NO_SEGMENTED_MEMORY`).
* **Which theme**: the table of `play_music_for_current_track`: Mario/Luigi/Royal Raceway and Wario Stadium share the Raceway theme,
  Yoshi Valley and Moo Moo Farm the Farm theme, Choco Mountain, Block Fort and Double Deck the Mountain theme, Frappe Snowland and Sherbet
  Land the Snow theme, Skyscraper and Big Donut the Battle theme; Toad's Turnpike, Kalimari, Koopa Troopa Beach, Bowser's Castle, Banshee
  Boardwalk, Rainbow Road and D.K.'s Jungle Parkway have their own (`mk64_music/courses.rs`).
* **Walking** an `mk64_*` course (LEVELS tab) plays its theme; the SM64 course music is suppressed for those courses
  (`audio/mod.rs` `listener`) and handed back when you leave.
* **Kart mode** (`experiments/kart_music.rs`): free roam plays the track's theme; **T** fades it out and plays the start fanfare
  (`SEQ_EVENT_RACE_STARTING`, ~7.6 s); the theme begins when the fanfare ends (the kart 3-2-1 is shorter than the fanfare; in the original
  the fanfare is timed to the Lakitu lights); entering the last lap plays the final-lap jingle and brings the theme back 25 % faster (the
  library's tempo ramp, 140 -> 175 bpm on Raceway); crossing the line plays the winner's, "other" or losing fanfare for the place (four
  karts spread over the game's eight-kart thresholds), then loops the results theme; retry, **N** (back to free roam) and leaving the mode
  restart / fade out. `Cue::Star` / `Cue::Lightning` (star theme over the muted course theme and back, lightning volume/tempo dip) work and
  are tested, but the kart mode has no star or lightning item to trigger them; MK64 has no boo sequence.
* **Volume / mute**: the same master gain as the SM64 engine (0.24) and the global mute (**M**); `JUMPMAN_NO_AUDIO=1` skips the thread.
* **Logging / dumps**: `JUMPMAN_MUSIC_LOG=1` prints every cue, the sequence each course starts and both sequence players' state every 2 s
  (`mk64 music: course mk64_mario_raceway -> sequence 3`); `JUMPMAN_MUSIC_DUMP=f.raw` records the output (s16le stereo, 26.8 kHz).
  Examples: `JUMPMAN_COURSE=mk64_mario_raceway JUMPMAN_MUSIC_LOG=1 ...` and
  `JUMPMAN_EXPERIMENT=kart JUMPMAN_KART_COURSE=mario_raceway JUMPMAN_KART_RACE=finish JUMPMAN_MUSIC_LOG=1 ...` (race, last lap and finish at once).
* **Tests** (`cargo test --release --lib mk64_music`, 3 s): the theme table equals the 20 exported courses; each of the 20 themes starts the
  decomp's sequence with the tempo parsed from the ROM and renders 5 s audible (peak > 3000, RMS > 600, < 2 % clipped, no unknown microcode
  command); the 9 distinct themes tested for pitch have their loudest spectral peaks on the equal-tempered scale (< 35 cents), > 80 % of
  their energy below 5 kHz and an onset-envelope autocorrelation peak at the beat of their tempo (and none off-beat); jingles end when the
  parsed script says (+-1.5 s), the star theme loops; the race cues produce the decomp's sequence changes (fanfare -> theme, final lap
  jingle -> theme x1.25, star -> theme back, finish 1st -> seq 13 -> 16, last -> 15 -> 24); stop resets cleanly. `JUMPMAN_TEST_ASSETS=<data>/assets`
  tests a BYOR extraction.
* **Not verified by ear.** The mixer is sm64-port's "new microcode" (SH) implementation, not an emulation of MK64's exact ucode; the arithmetic
  of the reverb mix and envelope mixer was not compared with hardware. Evidence it is right: the sequences' tempos and beats, pitches on the
  scale, a plausible spectrum and loudness. Not used: title / menu / ceremony / VS sequences (they decode and play; nothing triggers them)
  and the game's SFX banks (sequence 0 loads and runs, no event requests sounds yet).

### Race mode

**T** (or the dock's **Race** button) starts a three-lap race against three CPU karts; **E**, **Shift**, gamepad **B** or the
round touch button (the first extra button above the A/B grid, labelled with the held item) uses the item, **R**
puts you back on the last checkpoint, **T** retries, **N** returns to free roam. Rules live in
`kart_race.rs` (engine-free: ordered gates derived from the track `path`, laps, ranking, the CPU drivers of `kart_cpu.rs` on
`kart_physics`, items), presentation in `kart_race_view.rs` (CPU sprites on their own ROM atlases - Luigi,
Peach, Toad with Mario, the next characters otherwise - pooled item boxes/bananas/shells, and the `KartHud` resource), with the MK64-style HUD in `kart_hud.rs`: the item window with
the ROM icons and roulette, the big `1st`..`4th`, `LAP 2/3`, the clock in MK64's yellow number font, a racer strip with the face portraits,
a minimap (the ROM outline with a marker per racer), Lakitu with the start lights / lap signs / chequered flag, and a results card with
faces and times, plus the touch item button through `ModeButtons`. All pictures are ROM textures exported by `scripts/export-mk64.py`
into `public/mk64` (`hud-*`, `lakitu-*`, `mk64-*`, `<name>-kart.png`). More hooks: `JUMPMAN_KART_AUTO=1|drift` lets the scripted player (`kart_cpu::Bot`) steer
the player, `JUMPMAN_KART_AUTO_ITEM=<ticks>` uses the held item then, `JUMPMAN_KART_ITEM=props` drops bananas and a shell on the track. Bests are saved to `kart.json` in the data dir (`JUMPMAN_SAVE_DIR`). Test hooks:
`JUMPMAN_KART_RACE=1|item|banana|shell|finish` starts a race at launch (`item`/`banana`/`shell` hand the player that
item 0.5 s after GO, `finish` runs the player through all laps 1.5 s after GO to show the results card; use
`JUMPMAN_SAVE_DIR=<tmp>` so the fake times are not saved), `JUMPMAN_XP_KEYS="4.0:KeyE"` presses E,
`JUMPMAN_WINDOW=874x402 JUMPMAN_TOUCH=1` for the phone layout. `cargo test --lib kart_race` runs the rules plus the real-track
tests (three CPUs lap Luigi Raceway on the asphalt, replay per seed).

### CPU drivers, engine classes and racers

The CPU karts are a port of the game's own driver (`kart_cpu.rs`, from `cpu_vehicles_camera_path.c` and its
`path_calc` / `path_utils` / `behaviour_utils` / `cpu_speed_control` includes; decomp function names are cited above each port):

* **Path analysis** (`PathInfo`): the lap path (`d_course_*_track_path`) gets left/right boundaries at the course's
  `cpu_CourseMaximumSeparation` (`calculate_track_boundaries`), curve types and leaning approaches (`analyze_track_sections`),
  expected headings (`analyze_path_angle`) and consecutive-curve counts (`analyze_curved_path`).
* **Driving** (`CpuDriver::control`, once per 30 Hz tick like the game's every-other-frame decision): nearest path point in a
  -3..+6 window (`update_path_index`), the lateral "track position factor", a look-ahead of 6-20 path points by curve length
  (`determine_ideal_cpu_position_offset`), lane changes past slower karts (`func_8000B140`, not for the heavyweights), steering
  clamped to 1.5 degrees times `cpu_SteeringSensitivity` and fed to the kart as `apply_cpu_turn` (a `Kart::cpu_turn` path in
  `kart_physics.rs` next to the human stick filter), target speeds per CC from the course tables (normal / curve / off-track,
  `regulate_cpu_speed`), the course's `CPUBehaviour` list (drift into a curve with a hop, hop, keep left/centre/outside, speed modes)
  and the rubber band `func_800088D8` against the human (`D_800DCAF4` thresholds; CPUs far from you get the `CPU_FAST_EFFECT` thrust,
  close ones coast). `CpuItemStrategy` ports `cpu_use_item_strategy`: after `playerId * 20 + 100` path points and every `0x259`
  frames, up to three a lap and not on the final lap, a CPU draws from the CPU curve; `cpu_decisions_branch_item` maps only the
  banana, fake box (dragged 10-50 frames, then dropped), thunderbolt, star, boo and mushroom, anything else is redrawn next frame.
  The race feeds those decisions to the real item system (`kart_items.rs`) through `KartRace::cpu_item_use`.
* **Data**: `scripts/export-mk64-cpu.py <ROM>` (run by `byor/pipeline.py` `do_mk64`) writes `public/mk64/cpu-ai.json`: per course the
  separations, steering sensitivity, the four CC speed tables (`yamls/courses/*_metadata.yml`) and the `CPUBehaviour` rows read from the
  ROM (common data segment, MIO0 at 0x132B50), plus the racer tables of `src/data/kart_attributes.c`.
* **Not in the game, needed here** (our CPUs steer through the human physics, the game turns their heading directly, and ramp boosts are
  not ported): an edge guard (`look_for_edges`: when the floor ends just ahead beside the lap path the CPU aims back at the middle and eases
  to `D_0D0096B8`), Lakitu drops a kart on solid road next to the path point where it left (`func_80090778`), carries it past an
  obstacle it failed twice or a jump gap (one rescue per jump on Wario Stadium, Royal Raceway, D.K.'s Jungle Parkway), and picks up a
  kart that made no headway for 12 s. Multi-path sections (Yoshi Valley's side paths) and vehicles are not modelled.
* **Kart setup** (`kart_setup.rs`, dock **Class · C** and **Racer · H** in free roam): 50cc / 100cc / 150cc / Extra. Each class sets the
  CPU speed tables and every kart's `topSpeed`, grip (`D_800E2400`, `D_800E24B4`) from `kart_attributes.c`; Extra is the mirrored
  100cc cup: the course reloads flipped (`Raceway::mirrored`: path, collision, Luigi Raceway's meshes; the glb by a mirrored scene
  transform; the minimap outline flipped). The racer sets acceleration, top speed, handling and turn-speed tables (`kart_stats.rs`;
  light Yoshi/Toad/Peach, heavy D.K./Wario/Bowser) for the player, and the CPUs take the next three characters (Luigi, Peach, Toad for
  Mario) with their sprites, faces and minimap markers. `JUMPMAN_KART_CC=50|100|150|extra`, `JUMPMAN_KART_RACER=<name|0..7>` preset it.
* **Tests** (`cargo test --release --lib kart_cpu`): path analysis, the item strategy, `every_track_can_be_raced_for_three_laps` (all 16
  tracks, scripted player `Bot` + 3 CPUs at 150cc with the real items on: everyone finishes 3 laps, the CPUs use items, at most 10 Lakitu rescues per CPU, CPU mean best lap within
  15 % of the player's, more than one winner), `engine_classes_set_the_pace`, `the_mirrored_course_is_raced_too`, `racers_drive_differently`,
  and `kart_stats` (tables equal the decomp's, Mario/150cc equals the traced default). Debug: `JUMPMAN_TRACE_TRACK=<dir>
  JUMPMAN_TRACE_RACER=<0..3> cargo test --release --lib trace_first_rescue -- --ignored --nocapture`.

### Mario Kart 64 courses: kart tracks and walkable levels

`scripts/export-mk64.py` (with the table in `scripts/mk64_courses.py`) exports **all 20 courses** of the decomp's `courses/`
tree (16 race tracks and the 4 battle arenas Big Donut, Block Fort, Double Deck, Skyscraper) from the same ROM:

* `assets/courses/mk64_<dir>.json` + `assets/levels/mk64_<dir>/terrain.glb`: the course as an ordinary walkable course.
  They appear in the LEVELS tab as the **Mario Kart** series (red chips) and work with every hero (Mario, Link, Young Link,
  Banjo). Collision is what the game itself builds at load time (`course_generate_collision_mesh`): the triangles of the
  display lists named by the course's `TrackSections` table (plus the few per-course extra lists in `course_generate_collision_mesh`),
  honouring the section flags (wall-only / floor-only lists, vertex flag 4 = no collision). The MK64 surface type maps to an
  SM64 surface kind: snow is slippery, Sherbet Land ice is very slippery, `OUT_OF_BOUNDS` is a death plane, everything else
  is not slippery. Floors are made upright, steep or downward triangles get a ceiling twin and walls are solid from both sides,
  so the guard walls of the tracks stop Mario from either side while the real edges (Rainbow Road, cliffs) still drop him.
  Scale is 8 world units per course unit (`mk64.unit`, the same `UNIT` as the kart): a track is about 12-20 Marios wide.
  Spawn is the first lap-path node, facing down the track (battle arenas: the item box nearest the middle). The visual is one
  glTF primitive per material (texture, wrap/mirror/clamp mode, translucent or not), textures embedded as PNG, vertex colours
  baked in, unlit; coplanar overdraw (road kerbs, lane paint, sand over grass) is resolved at export by stacking decal layers
  0.9 world units apart; the water / glass lists whose vertex alpha the game sets at load (`find_vtx_and_set_colours`) are blended.
  `explorationOnly` is set (no star), sky colours and fog come from the `mk64` block of the json (`fx/sky.rs` `CourseLook`);
  the palettes are hand-picked, the game computes its sky at run time.
* `public/mk64/<dir>.json`: kart-mode data. Luigi Raceway keeps the original display-list groups and PNG textures
  (byte-identical to the earlier export); the other 15 tracks carry only the lap path, the item boxes and a `model` pointing at
  their glb, plus `hud-minimap-<dir>.png` drawn from the path. Their kart collision is the walkable course's collision.
* The Mario Kart 64 mode has a **track picker**: **V** (dock button **Track**) cycles the 16 tracks in cup order (Mushroom, Flower,
  Star, Special); the mode restarts on the new track. `JUMPMAN_KART_COURSE=<dir>` (e.g. `mario_raceway`) picks the first track.
  The four battle arenas have no lap path and are walk-only (LEVELS tab). Race rules, grid, item boxes and Lakitu rescue derive
  from the lap path, so every track can be driven and raced by the player, and the three CPU karts (the decomp's driver, see
  **CPU drivers** below) race all 16 (`every_track_can_be_raced_for_three_laps`).

Checks: `cargo test --release --lib game::mk64` (all 20 courses load; Mario dropped on the start line lands, stands and walks 8
compass directions), `cargo test --release --lib kart_cpu`. Screenshots:
`JUMPMAN_COURSE=mk64_mario_raceway JUMPMAN_CHARACTER=banjo JUMPMAN_SCREENSHOT=out.png JUMPMAN_EXIT_AFTER=8`.
Not ported: course props and objects (trees, signs animation, cows, trains, traffic, thwomps, boats, bats), water as a swimmable
volume (Koopa Troopa Beach, DK's Jungle Parkway water is walkable ground or a visual only), lava as a hazard, the in-game minimaps
for the other 15 tracks.

## SM64 cutscene and special actions

`native/sim/src/cutscene_ext.rs` ports the cutscene actions of `mario_actions_cutscene.c` that were missing (every `ACT_*` of the
file now has a handler): disappeared, electrocution (after `ACT_SHOCKED`), suffocation, eaten by Bubba, squished (needs a dynamic
floor / ceiling gap of at most 150, `INPUT_SQUISHED`), head / butt / feet stuck in ground (snow terrain), putting on cap
(`cut.cap_cutscene`, off by default), warp-door spawn, emerge from pipe, BBH enter jump / spin, key / star door unlocking, entering
star door, pulling / pushing door, reading automatic dialog, waiting for dialog, debug free move, and the intro, credits and
end-waving actions. Animation-driven timers use `AnimClock` over `mario_anim_meta.rs` (all 209 Mario animation headers from the
decomp). Everything the app must do is a `CutCue` in `MarioRuntime::cut.cues` (warps, dialogs, time stop, camera events, HUD, the
intro pipe), re-published as `CutCueMsg` by `progress/cutscene_glue.rs`. `sm64_dialogs.rs` is the full US dialog table (170 entries).

Classic SM64 extras (Settings, off by default; the shell menus stay the way in; also turns on the cap pickup cutscene and getting stuck in snow, which the TypeScript golden runs never do): on a fresh castle-grounds load Peach's letter
(DIALOG_020) is shown while the camera pushes toward the warp pipe, which rises, Mario jumps out and the pipe sinks
(`ACT_INTRO_CUTSCENE`). After the Peach cake scene the credits roll through 20 course spots with the staff names and the shrinking
viewport, end on the castle roof (`ACT_END_WAVING_CUTSCENE`) and show the cake "Thank You" screen. Not ported: the Lakitu flight and
camera splines, the credits camera, sound / particle effects of these actions, time stop, the title and file-select levels.
