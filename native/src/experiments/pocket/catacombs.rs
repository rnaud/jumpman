//! Each row is eight squares. Runes open bars, paired wells move the
//! landing and bombs chain into other bombs and cracked masonry.
use super::*;

pub(super) struct Room {
    pub name: &'static str,
    pub par: i32,
    pub boss: i32,
    rows: [&'static str; 5],
}
const fn room(name: &'static str, par: i32, boss: i32, rows: [&'static str; 5]) -> Room {
    Room { name, par, boss, rows }
}
pub(super) const ROOMS: [Room; 12] = [
    room("TORCH HALL", 2, 0, ["..bbrr.k", "r.rrbb..", "srr.b.rr", "bb.vvv.r", "*Gv..!.D"]),
    room("FUSE MINE", 3, 0, ["srr!%bbk", ".Gv!%bv.", "##v#%#v.", "*vv.#.rr", "D..k..rG"]),
    room("CINDER JAW", 4, 6, ["*rrk#v.G", "r#.b%v!.", "s#.b%!.D", "b#vb#r.r", "Gv.krrr."]),
    room("FROST LOCK", 4, 0, ["D.bb|vvk", "r##b#v#.", "*G#b#v#r", ".##.#.#r", "srrP.bbr"]),
    room("ICEBOUND", 5, 0, ["krr.s#*b", "b#.###.b", "b#G!%v.P", "v###%v##", "vvk..|rD"]),
    room("TWIN FANG", 4, 7, [".rrP#bb*", "r##G#b#v", "s#vk|b#k", "v#v##.#r", "vvv.!rrD"]),
    room("MOON WELL", 3, 0, ["srrO#bbk", "v#G##b#.", "v####O#v", "*v.##G#v", ".!b##Dvv"]),
    room("LOST CHOIR", 6, 0, ["Obbk#rr*", "v#G##r#v", "v####.#v", "P##s#G#k", ".##rO.|D"]),
    room("WRAITH", 4, 8, ["sbbk#Orr", "v##b##.r", "vv#O#*Gk", "G!###v#b", "#.###Dbb"]),
    room("HIGH VOLT", 4, 0, ["srr^kvv*", "b##v###.", "bG#v.#bb", ".##!%#^#", "Drr^k.bb"]),
    room("BLACK SUN", 6, 0, ["PbbO#rk*", "^#G##r#v", "v####!%v", "k###s.#^", ".###bO|D"]),
    room("THE ECLIPSE", 5, 10, ["*vvk#Orr", "v#P^#P#r", "s#Gb#^bk", "r##b#v#b", "rr!O#v|D"]),
];
pub(super) fn orientation(rng: &mut Rng, room: usize) -> usize {
    if room == 0 {
        0
    } else {
        rng.below(4) as usize
    }
}
pub(super) fn reflect(j: usize, flip: usize) -> usize {
    let row = if flip & 2 != 0 { 4 - j / 8 } else { j / 8 };
    row * 8 + (j % 8) ^ (7 * (flip & 1))
}
pub(super) fn board(seed: u64, room: usize) -> [u8; 40] {
    let mut rng = Rng::new(seed.wrapping_add(room as u64 * 3571));
    let flip = orientation(&mut rng, room);
    let offset = if room == 0 { 0 } else { rng.below(3) as usize };
    let mut tiles = [b'.'; 40];
    for (j, c) in ROOMS[room].rows.iter().flat_map(|s| s.bytes()).enumerate() {
        tiles[reflect(j, flip)] = match TYPES.iter().position(|&v| v == c) {
            Some(k) => TYPES[(k + offset) % 3],
            None => c,
        };
    }
    tiles
}
