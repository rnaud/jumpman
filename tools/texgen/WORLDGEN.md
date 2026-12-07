# Worlds made from a number

Five of the entries under Object > Test worlds are generated: **Generated: meadow, ruins, snow, foundry** and
**Generated: depot**. Each is a different place for every world number. Change the number in the "World number"
box, press **New world**, or open a link such as `#asset=gen_snow&wseed=42`. The hand-built worlds are unchanged.

The code is `worldgen.js` (the planners and the dressing) and a few lines in `worlds.js` and `app.js`. Nothing is
stored: the same number always gives the same world.

## The idea

A level that reads as designed is built in a fixed order, and decoration never decides where you can go. The
order here is taken from the hand-built worlds (WORLDS.md) and from the 2D generator in `game-skills`
(`experiments/feel-ab/world`): named number streams per stage, places chosen by their relation to each other,
whole places reserved before roads are routed, roads by cheapest path, and a walk-through check before any
world is accepted.

1. **Land.** An 18 x 18 grid of 5 m cells. Smooth noise is rounded to shelves, pushed up to a summit at the far
   end and flattened round the start, then single-cell shelves are filled in so the forms stay big. The wall
   round the edge has an uneven thickness and rises and falls, so the world is not a square box.
2. **Water.** One pond with a wavy edge in the meadow and ruins, a frozen lake in the snow (you can walk on
   it), four to six lava pools in the foundry. The shore is always the lowest shelf.
3. **Places**, each a reserved 3 x 3 flat: the start low at one end; the camp about four cells from it; the
   landmark on high ground far from the start; a switch puzzle about half way and off the line between them.
4. **Roads** from start to camp, camp to landmark, and a branch to the puzzle. The cheapest path is found over
   the ground, where a change of shelf costs more. A cliff of two shelves or more on the way is notched down
   to one. Each change of shelf gets a ramp.
5. **A ramp is a corridor.** A road comes onto a ramp straight and leaves it straight, and never steps on or
   off its side. This rule came from walking the roads in play: a road that turned onto a ramp met half a
   wall where the slope cut the edge.
6. **Check.** Every place must be reachable from the start and the start from every place (up only by ramp,
   down by dropping), at least 60% of the land must be reachable, and the landmark must be a real walk away.
   If not, the next attempt is tried; the first that passes is the world.
7. **The secret** goes on the walkable cell furthest from any road, with a chest.
8. **Dressing**, last, and never on a road, a ramp or a reserved place: trees in clumps with clearings,
   stones, things to break, coins that lead along the road and arc over each ramp, lamps at the verge,
   creatures away from the start, gems on the cells furthest off the road, birds and butterflies.

The camp puts its two buildings on the corners no road passes, its centrepiece beside the crossing, people in
the middle and a guard. The landmark is laid out along the road you arrive by: tower at the back, chest in
front of it.

## The four kinds of country

One table, `BIOMES`, holds what differs: look, sky, fog and light, shelf heights, ground and cliff textures,
the path texture, kinds and density of trees, stones, breakables, creatures, townsfolk, the landmark, the camp's
buildings and furniture, and what people say. The same number gives a different layout in each.

| | Look | Ground | Water | Camp | Creatures |
|---|---|---|---|---|---|
| Meadow | Mario 64 | grass, dirt cliffs with a grass edge | pond | house, well, stall, cart | critter, beetle, worm, slime, digger, spitter, plant |
| Ruins | Ocarina | grass and flagstone, mossy blocks | pond | arch, statue, brazier, tomb | ghoul, skeleton, bat, ghost |
| Snow | Banjo-Kazooie | snow, cracked rock | frozen lake | igloo, tent, campfire, sled | critter, slime, beetle |
| Foundry | Banjo-Kazooie | cracked crust, plate walkways | lava pools | tank, crane, flame jet | ember, slime, chomper |

## The depot

A building is planned differently: a corridor from the front door with two or three rooms down each side, the
walls between them at uneven places. The deepest room is a locked store; its floor switch is just inside the
door of a room you reach earlier, and the sign in the yard says which. Each room has a tint and a job
(barracks, control room, store, machine room, office) that decides its furniture and who works there.

## Checking

- `node worldgen.test.mjs` plans 1,000 worlds of each kind without drawing anything (about 25 seconds) and
  checks: every place reachable both ways, every road step at most one shelf and on a ramp facing the right
  way, no road crossing the side of a ramp, no ramp on a reserved place, the secret at least three cells from
  a road, the same number giving the same world twice. Last run: all passed, 1,000 different worlds per kind,
  1.7 to 2.4 retries on average (worst 26), 13 ramps on average (8 in the foundry), 93 to 97% of the land
  reachable, main road about 21 cells.
- In play, a script steered the player on foot along the real roads with the real collision: start to camp,
  camp to landmark, back down to the fork, out to the puzzle and home. 40 worlds (8 numbers of each outdoor kind
  and 8 more of the meadow) all completed. Before the fixes below, half did not.
- The same script found three faults, now fixed: roads turning onto the side of a ramp (rule 5), a roadside
  lamp standing on the incoming road at a bend, and the camp's well standing where the roads meet.
- In the depot, a script walked from the yard through the front door into every room of 6 buildings, pressing
  the switch first. Tried without the switch, the store door stayed shut.

## Not done

- The check assumes you only go up by ramp. The player can also grab ledges and wall kick, so some high ground
  the plan counts as unreachable can be reached, and the outer wall can be climbed in places.
- The script walks the roads; it does not test that the secret, every gem or every coin can be collected.
- One layout family per kind: start at one end, landmark at the other. No islands, bridges, caves, moving
  platforms or ladders are generated, and outdoor buildings still have no insides.
- The depot is always one corridor; no second floor, no side passages.
- A generated world uses 110 to 190 textures, like the hand-built ones, and takes a few seconds to appear.
- Looked at on a desktop only.
