//! Board markings, labels and fallback art for missing exports.
pub(super) use crate::shell::retro::fb::{mix, rgb, with_alpha, Fb, IRect as R, Rgba};
pub const INK: Rgba = rgb(0x100f29);
pub const PAPER: Rgba = rgb(0xfff7de);
pub const GOLD: Rgba = rgb(0xffce4a);
pub const ICE: Rgba = rgb(0x66f7ef);
pub const ROSE: Rgba = rgb(0xff5571);
pub const VIOLET: Rgba = rgb(0xb395ff);

pub fn rect(f: &mut Fb, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
    f.rect(R::new(x, y, w, h), c)
}
pub fn panel(f: &mut Fb, r: R, c: Rgba) {
    rect(f, r.x, r.y + 3, r.w, r.h, INK);
    f.rect(r, mix(INK, c, 0.55));
    f.rect(r.inflate(-2), mix(INK, c, 0.09));
    f.hline(r.x + 5, r.y, r.w - 10, c);
}
pub fn label(f: &mut Fb, x: i32, y: i32, s: &str, k: i32, c: Rgba) {
    f.text_outlined(x - Fb::text_width(s, k) / 2, y, s, k, INK, &|_| c)
}
pub fn hint(f: &mut Fb, s: &str) {
    let k = if s.len() > 48 { 1 } else { 2 };
    label(f, 320, 291, s, k, PAPER);
}
pub fn button(f: &mut Fb, r: R, s: &str, c: Rgba) {
    panel(f, r, c);
    let (x, y) = r.center();
    label(f, x, y - 7, s, 2, c)
}
pub fn gradient(f: &mut Fb, y: i32, h: i32, a: Rgba, b: Rgba) {
    for i in 0..h {
        f.hline(0, y + i, 640, mix(a, b, i as f32 / h as f32));
    }
}
pub fn star(f: &mut Fb, x: i32, y: i32, r: i32, c: Rgba) {
    for i in -r..=r {
        let w = r / (i.abs() + 1);
        f.hline(x - w, y + i, 2 * w + 1, c);
    }
    f.px(x, y, PAPER)
}
pub fn jewel(f: &mut Fb, x: i32, y: i32, n: i32, c: Rgba) {
    for i in -n..=n {
        let w = (n - i.abs()).min(n * 2 / 3);
        f.hline(x - w - 1, y + i, 2 * w + 3, INK);
        f.hline(x - w, y + i, w + 1, mix(c, PAPER, 0.4));
        f.hline(x + 1, y + i, w, if i > 0 { mix(c, INK, 0.3) } else { c });
    }
    star(f, x - 2, y - n / 3, n / 3, PAPER);
}
fn sprite(f: &mut Fb, x: i32, y: i32, k: i32, c: Rgba, rows: &[&str]) {
    let ox = x - rows[0].len() as i32 * k / 2;
    let oy = y - rows.len() as i32 * k / 2;
    for (j, row) in rows.iter().enumerate() {
        for (i, b) in row.bytes().enumerate() {
            let ink = match b {
                b'#' => INK,
                b'o' => mix(c, INK, 0.45),
                b'+' => mix(c, PAPER, 0.5),
                b'w' => PAPER,
                b'*' => GOLD,
                b'=' => c,
                _ => continue,
            };
            rect(f, ox + i as i32 * k, oy + j as i32 * k, k, k, ink)
        }
    }
}
pub fn hero(f: &mut Fb, x: i32, y: i32, k: i32, c: Rgba) {
    sprite(
        f,
        x,
        y,
        k,
        c,
        &[
            "....####....",
            "..##++++##..",
            ".#+====*=o#.",
            ".#===*****#.",
            "#o=#######o#",
            "#o##w##w##o#",
            "#o##w##w##o#",
            ".#o######o#.",
            "..#******#..",
            ".#=o=++=o=#.",
            "#wo#====#ow#",
            ".##oooooo##.",
            "..#oo##oo#..",
            "..###..###..",
        ],
    )
}
pub fn imp(f: &mut Fb, x: i32, y: i32, k: i32, c: Rgba) {
    let rows = if c == ICE {
        [
            ".....##.....",
            "....#++#....",
            "..##+==o##..",
            ".#+======o#.",
            "#+========o#",
            "#==##==##=o#",
            "#==#w==#w=o#",
            "#o========o#",
            ".#o=oooo=o#.",
            "..##....##..",
        ]
    } else if c == VIOLET {
        [
            "#..........#",
            "##..####..##",
            "#=##++++##=#",
            "#==#====#==#",
            "#o=#====#=o#",
            ".#o#w##w#o#.",
            "..#======#..",
            "..#ow==wo#..",
            "...#oooo#...",
            "....####....",
        ]
    } else {
        [
            ".##......##.",
            ".#*######*#.",
            ".#*++++++*#.",
            ".#========#.",
            "#o##====##o#",
            "#o=w#==#w=o#",
            "#o========o#",
            ".#ooo**ooo#.",
            "..########..",
            "..##....##..",
        ]
    };
    sprite(f, x, y, k, c, &rows)
}
/// Distant illuminated keep, battlements and drifting embers.
pub fn keep(f: &mut Fb, c: Rgba, t: f32) {
    gradient(f, 0, 260, INK, mix(c, INK, 0.46));
    gradient(f, 260, 60, mix(c, INK, 0.46), INK);
    for i in 0..70 {
        let x = (i * 137 + 13) % 640;
        let y = (i * 37 - (t * 5.) as i32).rem_euclid(260);
        star(f, x, y, if i % 9 == 0 { 2 } else { 0 }, mix(c, PAPER, 0.3));
    }
    for (x, y) in [(49, 96), (591, 76)] {
        let a = mix(INK, c, 0.21);
        f.poly(&[(x as f32 - 46., y as f32), (x as f32, y as f32 - 70.), (x as f32 + 46., y as f32)], a);
        rect(f, x - 36, y, 72, 320 - y, a);
        rect(f, x + 10, y, 26, 320 - y, mix(INK, c, 0.1));
        for j in 0..3 {
            for i in -1..=1 {
                rect(f, x + i * 21 - 4, y + 15 + j * 37, 8, 18, INK);
                rect(f, x + i * 21 - 2, y + 18 + j * 37, 4, 14, if (i + j) % 2 == 0 { GOLD } else { c });
            }
        }
    }
    rect(f, 0, 236, 640, 84, INK);
    for i in 0..32 {
        rect(f, 20 * i, 225, 12, 12, INK)
    }
    for j in 0..5 {
        for i in 0..20 {
            rect(f, i * 35 - 16 * (j % 2), 238 + j * 17, 33, 15, mix(INK, c, 0.11));
        }
    }
}
pub fn hearts(f: &mut Fb, n: i32) {
    for i in 0..n {
        sprite(
            f,
            555 - i * 21,
            17,
            2,
            ROSE,
            &[".##..##.", "#++##==#", "#======#", "#======#", ".#====#.", "..#oo#..", "...##..."],
        )
    }
}
pub fn bar(f: &mut Fb, title: &str, score: u32, lives: i32) {
    rect(f, 0, 0, 640, 33, INK);
    f.text(48, 10, title, 2, PAPER);
    f.text(360, 10, &format!("{score:06}"), 2, GOLD);
    hearts(f, lives);
}
