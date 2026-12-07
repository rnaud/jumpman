# Animation

The figures with a skeleton (hero, sprout, robot, carpenter, townswoman, elder, guard, ghoul) are animated without
keyframes. `anim.js` holds everything; `app.js` places the meshes.

Pick an animation under **Animation** in the Shape panel, or press **Show all animations** for a sheet of every one.
Deep links: `#asset=woman&clip=dance` plays one, `&ct=0.4` freezes it at that second, `&sheet=3` opens the sheet.

## What the games have, and what we had

Counted from the models' own animation lists (the models themselves are not in this repository):

| | Clips | Families |
|---|---|---|
| Mario | 209 | idle and fidgets, walk, run, tiptoe, turn and skid, single/double/triple jump, backflip, side flip, long jump, dive and slide, punches and kick, ground pound, landings, ledge hang and climb, wall kick, crawl, swim, fly, carry and throw, hurt and die |
| Ocarina townsfolk (32 figures) | 1 each | a standing idle (talking and gestures are played by the game on top) |
| Ocarina enemies (39 figures) | 100 | idle, walk, run, jump, land, attack (slash, bite, grab, shoot, throw), block, hit, damaged, death, burrow |

We had one walk swing for every figure. The gap was everything else.

## How it works

After a study of procedural motion (a gait clock, foot placement, two-bone IK, springs, squash and stretch):

- **Skeleton.** root, hips, chest, head, upper arm / forearm / hand / held thing, thigh / shin / foot, plus a skirt and
  a tail (the hero's scarf). The builder reports the joints (`parts.rig`); every piece names its bone. Rings shared
  across a joint are weighted between the two bones, so elbows, knees, waist and neck bend without opening.
- **A clip is a function of time** that fills a pose: where each hand and foot should be, how hips, chest and head
  turn, squash, and flags (on the ground or in the air, held things aimed or put away). Hands are given in arm
  lengths and feet in leg lengths, so one clip fits a lanky guard and a round sprout.
- **The solver** places hips, chest and head, then each leg and arm by two-bone IK. Feet do not cross, soles stay on
  the floor, hands and forearms are pushed out of the trunk, head, legs and skirt, a one-piece toon leg only lifts as
  far as the belly allows, and a figure lying, sitting or rolling rests on its real lowest point.
- **Gait.** Walks and runs come from a gait clock driven by ground speed, so feet do not slide: a foot stands for
  part of the cycle and moves back with the ground, then swings forward on an arc.
- **Skirts** hang: each ring is pushed out by the leg above it, cloth is only so long, and the hem lies on the floor.
  In a long skirt a figure kneels to sit.
- **Overlap.** Hands, head, chest twist and squash follow through springs; clips cross-fade over 0.16 s; the head
  and chest turn to look at a point (the player, in the worlds).
- **Held things** stay upright in a hand that carries them, and that hand gestures less; a one-handed gesture is
  mirrored to the free hand.

## The clips (65)

- **Moving:** idle, walk, run, tiptoe, walk backwards, sidestep, lurch, chase, push, carry overhead, hold overhead, turn on the spot, yawn, stretch, crouch, crawl, skid.
- **Jumping:** jump, double jump, triple jump, backflip, side flip, long jump, fall, land, ground pound, wall kick, ledge hang, climb up, dive, belly slide, slide kick.
- **Fighting:** punch, kick, slash, overhead chop, thrust, block, roll, throw, pick up, hurt, fall down.
- **People:** talk, wave, nod, shake head, bow, cheer, hold up a find, point, think, clap, laugh, look around, cower, stamp, shiver, dance, play a flute, sit, sleep.
- **Swimming, climbing:** tread water, swim, climb a ladder.

In the worlds the avatar picks its clip from the movement state (run, the three jumps, backflip, side flip, long
jump, ground pound, wall kick, ledge and climb, land, skid, crouch, hurt, and the moves listed under "Moves the
player has"). Townsfolk idle, talk and look at you; ghouls lurch, chase and slash; the skeleton blocks and slashes;
the ogre chops.

## Moves the player has

`player.js` is the movement; `stepWalk` in `app.js` picks the clip that goes with what it is doing.

| Move | How | Clip |
|---|---|---|
| Crawl | crouch and push the stick | `crawl` |
| Punch | action button, standing or walking | `punch` |
| Dive | action button at a run, or in the air | `dive`, then `slide` on the belly until it wears off; jump rolls out of it |
| Slide kick | crouch and action at a run | `slidekick` |
| Pick up, carry, throw | action button in front of a crate or barrel; again to throw | `pickup`, `hold`, `carry`, `throw` |
| Swim | walk or fall into deep water (village pond, castle moat) | `tread` when still, `swim` when moving; jump leaps out |
| Ladder | walk into one (village, castle, snow) | `ladder`, timed by how far you have climbed; jump kicks off |
| Turn on the spot | reverse the stick from rest | `turn` |
| Left alone | six seconds without input | `search`, `yawn`, `stretch` in turn, and after 36 seconds `sit` |

A punch, a dive or a slide kick beats an enemy as landing on it does, with the same rules: armour stops it, spikes
hurt you. A thrown crate strikes whatever it hits. While carrying you walk slower and only jump plainly; being hurt
knocks the crate out of your hands.

Mouths move in talk: the mouth is its own texture on the face, and an open drawing of it is swapped in and out
while its owner plays `talk`, `laugh`, `cheer`, `yawn`, `scared` or `angry`, as the eyelids are swapped to blink.

## Creatures

A monster is a few rigid pieces, so it gets a simpler rig than a person: a small tree of joints, no solver. A build
returns `parts.rig = { H, nodes, clips, loose }`. `nodes` maps a joint's name to `[parent, x, y, z]`; each piece names
its joint in `bone`. A clip is `{ label, dur, move, fn(n, t, c) }`: `n('jaw')` is that joint's pose (`x y z` in body
heights, `rx ry rz`, `s sx sy sz`), `t` is seconds, `c.ph` is distance travelled in body heights (for steps), and
`c.inp` is what the world passes in (a spitter's shot position). `move: 1` makes the clip run on distance, not time.
The same viewer, contact sheet, deep links and checks work for them (`makeBeast`, `updateBeast` in `anim.js`).

Every monster has the clips its behaviour needs and no others: a wait, a way of moving, what it does to you, being
hit, and its own end (the burr is flattened, the slime becomes a puddle, the caterpillar goes segment by segment,
the plant wilts, the beetle spins on its back). Things that hide shrink into the ground; they are not moved under it.

How each one behaves is `brain` in `app.js`, one case per `ai`: walker, stalker, shell, charger, hopper, swooper,
biter, dropper, fader, shooter, burrower, leaper, fighter, brute. A behaviour is a few named states with timers. Each
frame it returns a speed, a way to face, a clip, and how the enemy can be touched: `hot` (it hurts), `armour`
(landing on it does nothing), `spiky` (landing on it hurts), `gone` (not there), `strike` (the reach of a blow this
frame). Enemies have hit points (`hp`), and beaten ones play their `die` clip before they vanish.

## Fixes found by playing (run and jumps)

Watching the hero in the worlds rather than on the turntable showed four faults, all fixed in `anim.js`:

- **Run.** Step rate was worked out from speed over leg length. The cartoon hero's legs are 0.17 m long, so
  at a run his legs cycled almost nine times a second. The rate now levels off (about 3.3 cycles a second
  running, 2.2 walking).
- **Jumps.** Each jump clip played on a one-second clock, but a jump lasts as long as the physics says. A long
  jump was upright again before it landed. Jump, double, triple, backflip, side flip, long jump and wall kick
  now take their place in the clip from the real rise and fall (`air: [t0, t1]` on the clip, `inp.air` from
  the player).
- **Landing a flip.** A flip ends a whole turn round; blending back to standing unwound that turn. The turn is
  now dropped before the blend.
- **Arms and legs.** On the big-headed hero the raised arms went through the head, and the legs barely moved.
  Arms now go out past the head, and the jump and double jump lean and kick.

Checked in play with strips of frames for run, jump, double, long jump, side flip, backflip and landings on the
cartoon hero, and walk, run and jump on the realistic adult. Wall kick, dive and ground pound were not looked
at again after the change.

## Checking

- `__texgen.collide(name)` in the console: for every clip at six moments, how deep any piece sits inside another
  beyond the modelled overlap, how many edges of an open piece cut another, and how far anything is under the floor.
- `__texgen.audit(name, tweaks, clips)` with `#audit`: inside faces showing, from 24 directions.
- `__texgen.sheet(which, yaw)`: the contact sheet.

## Not done

- Still missing against Mario's list: flying, tree climbing (poles can be climbed, see WORLDS.md), swimming under water (you float; there is no
  diving down), hanging from a ceiling, separate start and stop steps.
- Enemies do not use the new moves, and nobody but the player swims, climbs or carries.
- Creatures fight each other and townsfolk run away (see CHARACTERS.md, twelfth pass), but nobody dodges, calls for
  help or fights in a group.
- Fingers do not move: a hand is open, curled or a fist as built. The ghoul's and skeleton's fanged mouths have no
  open drawing, so they do not move.
- An elder's staff aimed in a thrust still touches the robe; long hair and a scarf can touch a head tipped far
  back; a short tabard splays stiffly in a deep crouch.
- Seen from under the floor, a knee folded right up in a roll shows a sliver of the inside of the leg.
- The foundry has no ladder.
