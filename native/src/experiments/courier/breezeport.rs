use super::*;
use cc::District;

#[derive(Default)]
pub(super) struct Shift {
    pub voice_until: f64,
    pub quote: String,
    pub air: u32,
    pub drift_ticks: u32,
    pub fast: bool,
    pub limit: f64,
    pub next_call: f64,
    active: Option<(usize, bool, f64)>,
    pub visited: u8,
    pub passes: u32,
    pub next_pass: f64,
}

impl Shift {
    // Must stay in the corridor between the two gates. Going back and forth never farms tips.
    pub fn shortcut(&mut self, [x, y, z]: V3, t: f64) -> Option<&'static str> {
        for (i, r) in cc::SHORTCUTS.iter().enumerate() {
            if self.visited & (1 << i) != 0 {
                continue;
            }
            let (dx, dz) = (r.end[0] - r.start[0], r.end[1] - r.start[1]);
            let len = dx.hypot(dz);
            let (a, b) = (x - r.start[0], z - r.start[1]);
            let s = (a * dx + b * dz) / len;
            let inside = (a * dz - b * dx).abs() / len <= r.half_width
                && (-200.0..=len + 200.).contains(&s)
                && y < cc::city().terrain.at(x, z) + if i == 0 { cc::CEILING } else { 1000. };
            if let Some((k, reverse, start)) = self.active {
                if k != i {
                    continue;
                }
                if !inside || t - start > 8. {
                    self.active = None;
                    continue;
                }
                if (if reverse { s } else { len - s }) <= 150. {
                    self.active = None;
                    self.visited |= 1 << i;
                    return Some(r.name);
                }
            } else if inside && (s < 150. || len - s < 150.) {
                self.active = Some((i, s > len / 2., t));
            }
        }
        None
    }

    pub fn drift_voice(&mut self, host: &mut Host, i: usize, t: f64) {
        self.say(
            host,
            i,
            t,
            [
                "Another slide!",
                "Light the fuse!",
                "Perfect drift!",
                "Like ice skating!",
                "Catch me now!",
            ][i],
        );
    }

    pub fn say(&mut self, host: &mut Host, i: usize, t: f64, line: &'static str) {
        self.quote = format!("{}  \"{}\"", PASSENGERS[i].name, line);
        self.voice_until = t + 1.9;
        self.next_call = t + 6.;
        #[cfg(target_os = "ios")]
        {
            host.courier.direction = Some((line, [1.4, 0.88, 1.05, 1.52, 1.24][i]));
        }
        #[cfg(not(target_os = "ios"))]
        {
            let voice = [
                "GENERAL_YOSHI_TALK",
                "OBJ_BOBOMB_BUDDY_TALK",
                "OBJ_KOOPA_TALK",
                "OBJ2_BABY_PENGUIN_YELL",
                "OBJ_MIPS_RABBIT",
            ][i];
            host.shell.cues.push(SfxCue::Sound {
                name: voice,
                pos: None,
            });
        }
    }
}

fn neighborhood(d: District) -> (&'static str, &'static str) {
    match d {
        District::Downtown => ("DOWNTOWN", "bob"),
        District::OldTown => ("OLD TOWN", "castle_inside"),
        District::Harbor => ("HARBOR", "hmc"),
        District::Beach => ("BEACH", "jrb"),
        District::Cliffs => ("CLIFFS", "ttc"),
        District::Hillside => ("HILLSIDE", "ccm"),
        District::Wilds => ("OUTSKIRTS", "bob"),
    }
}
#[derive(Default)]
pub(super) struct Radio {
    pub playing: Option<&'static str>,
    candidate: &'static str,
    since: f64,
    hold: f64,
}
impl Radio {
    fn tune(&mut self, d: District, t: f64) -> Option<&'static str> {
        let (_, song) = neighborhood(d);
        if self.candidate != song {
            self.candidate = song;
            self.since = t;
        }
        if self.playing == Some(song)
            || t < self.hold
            || self.playing.is_some() && t - self.since < 1.35
        {
            return None;
        }
        self.playing = Some(song);
        self.hold = t + 6.;
        Some(song)
    }
}
impl KartCourierExperiment {
    pub(super) fn city_frame(&mut self, host: &mut Host) {
        use crate::fx::sky::SkyPalette;
        let (pos, yaw) = host.sim.mario_at(host.alpha);
        let pier = cc::city().pier.iter().any(|r| r.contains(pos[0], pos[2]));
        let district = if pier {
            District::Harbor
        } else {
            cc::district(pos[0], pos[2])
        };
        if self.phase == Phase::Run {
            if let Some(song) = self.radio.tune(district, self.t) {
                host.shell
                    .cues
                    .push(SfxCue::StartMusic(crate::audio::course_music(song, 1)));
            }
            let xz = |n| {
                let p = self.map.pos(n);
                [p[0], p[2]]
            };
            host.courier.radar = Some(super::super::courier_view::Radar {
                pos: [pos[0], pos[2]],
                yaw: yaw * PI / 32768.,
                fares: self.run.waiting.iter().map(|f| xz(f.pickup)).collect(),
                focus: self
                    .bearing
                    .map(|(n, _)| xz(n))
                    .filter(|_| !self.run.waiting.is_empty()),
                events: self
                    .traffic
                    .as_ref()
                    .map_or_else(Vec::new, |t| self.street.markers(t)),
                goal: self
                    .sprint
                    .target()
                    .filter(|_| self.drive == Drive::Sprint)
                    .map(xz)
                    .or_else(|| {
                        self.run
                            .job
                            .as_ref()
                            .filter(|j| j.carrying)
                            .map(|j| xz(j.drop))
                    }),
                district: if pier {
                    "THE PIER"
                } else {
                    neighborhood(district).0
                },
            });
        } else {
            host.courier.radar = None;
        }
        let t = ((self.t + self.sun_offset) % 96.) as f32;
        let ramp = |a: f32, b: f32| {
            let f = ((t - a) / (b - a)).clamp(0., 1.);
            f * f * (3. - 2. * f)
        };
        let night = ramp(39., 57.) - ramp(72., 90.);
        let dusk = (ramp(18., 39.) - ramp(39., 57.)) + (ramp(72., 82.) - ramp(82., 96.)) * 0.55;
        let mut sky = SkyPalette::from_hex(0x3377df, 0x79c4ff, 0xfff7dc).with_clouds(0.49);
        sky.lerp_to(
            &SkyPalette::from_hex(0x543982, 0xf6785f, 0xffcd7e).with_clouds(0.62),
            dusk,
        );
        sky.lerp_to(
            &SkyPalette::from_hex(0x090e33, 0x253160, 0x674568).with_clouds(0.20),
            night,
        );
        host.cam.fog = Some((
            Color::srgb(0.78, 0.88, 0.98)
                .mix(&Color::srgb(1., 0.55, 0.35), dusk)
                .mix(&Color::srgb(0.15, 0.18, 0.36), night),
            14000.,
            42000.,
        ));
        host.courier.daylight = Some((dusk, night));
        host.set_sky(sky);
    }

    pub(super) fn react(&mut self, host: &mut Host, grounded: bool) {
        let s = &mut self.shift;
        if self.city.is_some() {
            if let Some(cut) = s.shortcut(self.kart, self.t) {
                if self.drive == Drive::Shift {
                    self.run.score += 25;
                    self.run.style(Trick::Cut, 10);
                }
                if let Some(j) = self.run.job.as_ref().filter(|j| j.carrying) {
                    s.say(
                        host,
                        j.passenger,
                        self.t,
                        [
                            "A secret street!",
                            "Sneaky!",
                            "Great racing line!",
                            "A hidden slide!",
                            "My kind of shortcut!",
                        ][j.passenger],
                    );
                }
                host.courier.banner(
                    cut.to_uppercase(),
                    if self.drive == Drive::Free {
                        "SHORTCUT FOUND"
                    } else {
                        "+25   SHORTCUT"
                    },
                    [0.35, 1., 0.95],
                );
                host.shell.cues.push(SfxCue::Effect {
                    kind: "coin",
                    pos: None,
                });
            }
        }
        s.air = if grounded { 0 } else { s.air + 1 };
        let Some(j) = self.run.job.as_ref().filter(|j| j.carrying) else {
            return;
        };
        let i = j.passenger;
        if s.air == 5 && self.t > s.voice_until {
            s.say(
                host,
                i,
                self.t,
                [
                    "We're flying!",
                    "Boom!",
                    "Nice jump!",
                    "I can fly!",
                    "Higher!",
                ][i],
            );
        } else if self.t > s.next_call && grounded {
            let goal = self.map.pos(j.drop);
            let (dx, dz) = (goal[0] - self.kart[0], goal[2] - self.kart[2]);
            let diff = (dx.atan2(dz) - self.yaw + PI).rem_euclid(2. * PI) - PI;
            let line = if dx.hypot(dz) < 1050. {
                "Right here!"
            } else if diff.abs() > 2.25 {
                "Back that way!"
            } else if diff > 0.85 {
                "To the left!"
            } else if diff < -0.85 {
                "To the right!"
            } else if j.left < 5. {
                "Step on it!"
            } else {
                return;
            };
            s.say(host, i, self.t, line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn discovery_needs_both_gates_and_only_pays_once() {
        for r in &cc::SHORTCUTS {
            let mut shift = Shift::default();
            let at = |f: f64| {
                let x = r.start[0] + f * (r.end[0] - r.start[0]);
                let z = r.start[1] + f * (r.end[1] - r.start[1]);
                [x, cc::city().terrain.at(x, z), z]
            };
            assert_eq!(shift.shortcut(at(0.), 0.), None);
            assert_eq!(shift.shortcut(at(1.), 9.), None);
            assert_eq!(shift.shortcut(at(1.), 10.), None);
            assert_eq!(shift.shortcut(at(0.5), 11.), None);
            assert_eq!(shift.shortcut(at(0.), 12.), Some(r.name));
            assert_eq!(shift.shortcut(at(1.), 14.), None);
        }
    }
    #[test]
    fn music_ignores_brief_border_crossings() {
        let mut radio = Radio::default();
        assert_eq!(radio.tune(District::Beach, 0.), Some("jrb"));
        assert_eq!(radio.tune(District::Harbor, 7.), None);
        assert_eq!(radio.tune(District::Beach, 8.), None);
        assert_eq!(radio.tune(District::Harbor, 9.), None);
        assert_eq!(radio.tune(District::Harbor, 11.), Some("hmc"));
    }
}
