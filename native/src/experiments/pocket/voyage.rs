//! Common one-thumb course selection and local records.
use super::{art::*, store, Input};
use crate::characters::Character;
use serde::{de::DeserializeOwned, Serialize};

pub(super) const LEFT: R = R::new(51, 45, 58, 43);
pub(super) const RIGHT: R = R::new(531, 45, 58, 43);
pub(super) fn option(i: usize) -> R {
    R::new(50 + 183 * i as i32, 225, 174, 47)
}
pub(super) fn course(i: Input, current: usize, count: usize) -> Option<usize> {
    if i.hit(LEFT) || i.choice == Some(3) {
        Some((current + count - 1) % count)
    } else if i.hit(RIGHT) || i.choice == Some(4) {
        Some((current + 1) % count)
    } else {
        None
    }
}
pub(super) fn header(f: &mut Fb, name: &str, best: &str, accent: Rgba) {
    rect(f, 0, 0, 640, 92, with_alpha(INK, 180));
    button(f, LEFT, "<", accent);
    button(f, RIGHT, ">", accent);
    label(f, 320, 14, name, 3, PAPER);
    label(f, 320, 53, best, 2, accent);
}
pub(super) fn talent(c: Character) -> usize {
    match c {
        Character::Mario => 0,
        Character::Bowser => 1,
        Character::Link => 2,
        Character::YoungLink => 3,
        Character::Banjo => 4,
        Character::Smash(_) => 5,
    }
}
pub(super) fn read<T: Default + DeserializeOwned>(key: &str) -> T {
    if cfg!(test) {
        return T::default();
    }
    store::get(key).and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}
pub(super) fn save(key: &str, data: &impl Serialize) {
    if !cfg!(test) {
        store::set(key, serde_json::json!(data));
    }
}
