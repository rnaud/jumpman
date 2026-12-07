# What the N64 games put in a level, and what the test worlds now have

Counted from the object lists of the decompiled levels of Super Mario 64 (46 areas), Ocarina of Time (43 areas) and
Banjo-Kazooie (106 maps), from a local asset export. Nothing from the games is stored here; the numbers below are
counts of placements, by kind.

## What they place

| | Mario 64 | Ocarina of Time | Banjo-Kazooie |
|---|---|---|---|
| Placed things per area, typical | about 60 | about 55 | 10 in a side room |
| In the big outdoor levels | 90 to 115, of 20 to 30 kinds | 120 to 210, of 11 to 22 kinds | 120 to 260 |
| Largest group | things to collect, 41% | plants and rocks to cut, lift or blow up, about 35% | things to collect, 75% |
| Second | level set pieces and moving platforms, 33% | containers: pots, crates, chests, about 30% | doors, switches and warps, 13% |
| Enemies | 7% | under 5% of placements | 10% |

What stands out:

- **Mario 64 leads you with things to collect.** 155 coin formations (lines, rings, arcs over a jump), 236 single
  coins, 184 red coins, 59 hidden blue ones behind a switch. The next most common things all answer a move: 83
  signposts, 55 prize boxes, 48 climbable trees, 36 flames, 22 breakable boxes, 19 cannons, 18 poles, 12 chests,
  and 205 moving solids (spinners, see-saws, tracks, sinking and falling platforms). There is almost no
  decoration that does nothing.
- **Ocarina fills a place with small things you can do something to.** 240 pots, 300 bushes and grass tufts, 190
  rocks and boulders, 137 chests, 109 torches, 80 doors, 59 signs, 45 crates. A town is these plus a few animals
  (chickens, a cow, horses) and one or two unique set pieces (a windmill, a well, a construction site). Kakariko
  village: 11 pots, 9 doors, 8 bushes, 7 chickens, 5 crates, 4 signs, the windmill sails.
- **Banjo puts a collectable on every ledge.** 112 in Mumbo's Mountain, 259 in Treasure Trove Cove, against 11 to 46
  enemies. Its props are modelled into the level itself (43 triangles per 100 PH² of ground against Mario's 10,
  see GEOMETRY.md), so its worlds look dressed without separate objects.

So a level feels lived in for three reasons, in this order: there is always something a few steps away that
answers when you touch it; collectables draw the route for you; and each place has a handful of unique props that
say what people do there. Sheer scenery count is not one of the reasons.

## What the test worlds had

About 50 things each: gems, enemies, a few people, two crates, a sign, a lift. 33 prop kinds, nearly all
scenery that did nothing. Nothing broke, opened, bounced, burned or hid anything.

## What was added

**Things that answer** (`props3.js` for the models, `thing`, `ambient` and `hen` in `app.js` for the behaviour,
one line each to place from `worlds.js`):

| Thing | What it does | Placed with |
|---|---|---|
| Coins | Collected on touch, counted in the HUD. Formations: line, ring, arc, stack | `w.coin`, `w.coins(shape, ...)` |
| Hearts | Give back one health | `w.heart`, or as loot |
| Pots, jars, crates, tall grass, bone piles, snowmen, ice spikes, oil drums | Break when punched, kicked, dived into, pounded or hit by a throw; shards fly; what was inside hops out. Back after 40 s | `w.breakable(name, ..., { loot })` |
| Pots | Also lifted and thrown; smash where they land | `w.pot` |
| Treasure chest | A punch or a pound opens the lid; the loot hops out in front | `w.chest` |
| Prize block | Hit from below, pounded or punched: it bumps, drops its loot and goes dull | `w.prize` |
| Wooden post | Three ground pounds drive it in and release what is under it | `w.post` |
| Floor button | Sets a flag for good, on a ticking timer, or only while something stands on it (a carried crate counts) | `w.button(x, y, z, flag, hold)` |
| Gate | Rises while its flag is set | `w.gate` |
| Hidden coins | Appear while a flag is set | `w.coins(..., { flag })` |
| Spring pad | Throws you about 4.7 m up | `w.spring` |
| Pole | Climbed from any side, jump to let go | `w.pole` |
| Turntable, falling plate | Carries you round; shakes for 0.7 s, drops, returns after 3 s | `w.mover(..., { kind: 'spin' or 'fall' })` |
| Campfire, brazier, flame jet | Burn; a jet can run on a timer | `w.fire` |
| Hen | Wanders, runs from you, can be carried and thrown, and lets you fall slowly if you jump holding it | `w.hen` |
| Butterflies, fireflies, birds, fish | No part in the game. Birds fly off when you come near and return; fish jump | `w.flock` |
| Smoke, steam, sparks | One pool of 400 square points, also used for shards and sparkles | `w.smoke` |

**Dressing** (static, 12 to 250 triangles each): village kit (hay bale, haystack, hand cart, wood pile, stump,
log, giant mushroom, scarecrow, windmill with turning sails, flag, flower box, washing line, dock, rowing boat,
lily pad, reeds, field gate, sacks, anvil, crate of fruit); castle kit (banner, statue, broken pillar, rubble,
cage, coffin, bone pile, dead tree, spiked fence, cobweb, candle stand, tomb, weapon rack, iron gate); snow kit
(snowman, igloo, ice spikes, sled, tent, snow drift); foundry kit (gear that turns, tank, chimney, girder, valve,
hook on a chain, control desk, oil drum, steam vent). 68 new props in all, 8 new sprite and surface textures.

## The worlds now

| | Village | Castle | Snow | Foundry |
|---|---|---|---|---|
| Placed things that move or react (was about 50) | 260 | 203 | 159 | 155 |
| Coins | 109 | 93 | 94 | 93 |
| Things that break | 46 and 6 pots | 33 and 6 pots | 17 and 2 pots | 6 |
| Small animals | 30 and 3 hens | 17 fireflies | 4 birds | none |
| Triangles drawn, on foot at the start | 16,600 | 17,100 | 14,300 | 6,000 |
| Time to draw a frame (M-series Mac) | 2.4 ms | 2.3 ms | 0.8 ms | 0.9 ms |

Each world also has one small puzzle: a timed ring of coins behind a button (village, snow, foundry) and, in the
castle graveyard, a vault whose gate stays up only while a crate rests on the button. The foundry has a route of
three falling plates to a turntable over the lava.

## Checking

Scripted play, all four worlds: collecting a coin; smashing a pot by punch and by throw and collecting what was in
it; cutting grass; opening the chest; hitting a prize block with a real jump; pounding a post three times; the
timed button showing 8 hidden coins and hiding them again after 9 s; the spring; the campfire costing a heart;
picking up, gliding with and throwing a hen; birds flying off; climbing the pole and collecting its stack of 5;
a falling plate going through shake, drop and return; the turntable carrying the player round; the vault gate
rising with a crate on the button and falling when it is taken off. Every placed thing was checked against the
ground under it (three of about 780 sit on another prop). A minute of each world with the player parked: no
errors. The enemy behaviour run from the eleventh pass gives the same results.

## Generated worlds

Five more worlds are generated from a number instead of built by hand, one for each kind of country and one
indoors. They use the same pieces and the same rules as the worlds above. See [WORLDGEN.md](WORLDGEN.md).

## Not done

- No sound beyond beeps; no pick-up animation for chests; a broken thing simply vanishes in a burst of points.
- People use little of it: one man sits on the village bench, a keeper stands behind the stall and sentries hold
  the castle gate and the depot (see GOLDENEYE.md, second pass), but nobody tends the fire or chases the hens.
- Enemies do not break things and are not burned by fire.
- Buildings in the four outdoor worlds still have no insides. The fifth world, the depot, is a building with rooms
  and working doors (see GOLDENEYE.md, "What was built from this").
- The big draw-call count comes from every reacting thing being its own mesh (458 draw calls in the village,
  down from about 800 since each person became one mesh: GOLDENEYE.md, fourth pass). Fine on a desktop; not
  measured on a phone.
- A flame jet's timer runs on the wall clock, so it is not exercised by the scripted run beyond "it burns when lit".
- Scattered props are placed by seed, not by hand: now and then one lands against a tree.
