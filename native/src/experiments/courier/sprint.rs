//! A repeatable three-stop sprint. Save the entire run only when all gates were
//! reached in order. Playback is a visual only and never enters the collision world.
use super::*;
use crate::experiments::kart_ghost::{Ghost, Recorder, Sample, STRIDE};

pub(super) fn time(ticks: u32) -> String {
    let cs = (ticks * 100 + 15) / 30;
    format!("{}:{:02}.{:02}", cs / 6000, cs / 100 % 60, cs % 100)
}

fn path(route: usize) -> std::path::PathBuf {
    let name = format!("courier-sprint-v1-{}.ghost", COURSES[route].0);
    // Follow the native save location (Application Support on iOS). Keep
    // headless runs separate when the experiment store is redirected.
    if let Some(file) = std::env::var_os("JUMPMAN_STORE") {
        return std::path::PathBuf::from(file).with_extension(name);
    }
    crate::progress::save::data_dir().join(name)
}

fn save(file: &std::path::Path, g: &Ghost) -> std::io::Result<()> {
    use std::fs;
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("pending");
    fs::write(&tmp, g.encode())?;
    if decode(&fs::read_to_string(&tmp)?).as_ref() != Some(g) {
        return Err(std::io::Error::other("invalid ghost replay"));
    }
    fs::rename(tmp, file)
}

fn decode(data: &str) -> Option<Ghost> {
    let g = Ghost::decode(data)?;
    (g.storable() && g.samples.len() == g.total.div_ceil(STRIDE) as usize).then_some(g)
}

#[derive(Default)]
pub(super) struct Sprint {
    pub best: Option<Ghost>,
    pub ticks: u32,
    pub gates: Vec<(u32, &'static str)>,
    pub splits: Vec<u32>,
    recording: Recorder,
    model: Option<Entity>,
}

impl Sprint {
    pub fn load(&mut self, route: usize, map: &RoadMap, dests: &[u32]) {
        self.best = std::fs::read_to_string(path(route))
            .ok()
            .and_then(|data| decode(&data));
        self.gates.clear();
        if route == 0 {
            for kind in [cc::Kind::Market, cc::Kind::Station, cc::Kind::Clocktower] {
                if let Some((i, l)) = cc::city()
                    .landmarks
                    .iter()
                    .enumerate()
                    .find(|(_, l)| l.kind == kind)
                {
                    if let Some(&n) = dests.get(i) {
                        self.gates.push((n, l.name));
                    }
                }
            }
        } else if !map.nodes.is_empty() {
            // The map is flooded from spawn. Pick two distinct, reachable stops
            // separated by a real drive and return to the start.
            let far = |a| {
                let field = map.distances(a);
                (0..map.len() as u32)
                    .filter(|&n| map.nodes[n as usize].stop && field[n as usize].is_finite())
                    .max_by(|&x, &y| field[x as usize].total_cmp(&field[y as usize]))
            };
            if let Some(a) = far(0) {
                if let Some(b) = far(a) {
                    let field = map.distances(0);
                    let c = if field[b as usize] > 900. {
                        b
                    } else {
                        map.ahead(
                            &field,
                            a,
                            (field[a as usize] / map.cell as f32 * 0.5) as usize,
                        )
                    };
                    if c != 0 && c != a {
                        self.gates
                            .extend([(a, "Gate A"), (c, "Gate B"), (0, "Home")]);
                    }
                }
            }
        }
    }

    pub fn target(&self) -> Option<u32> {
        self.gates.get(self.splits.len()).map(|g| g.0)
    }

    pub fn restart(&mut self) {
        self.recording.reset();
        self.ticks = 0;
        self.splits.clear();
    }

    fn step(&mut self, p: V3, yaw: f64, goal: V3) -> bool {
        self.recording.record(self.ticks, Sample::new(p, yaw, 0, 0));
        self.ticks += 1;
        if (goal[0] - p[0]).hypot(goal[2] - p[2]) < 340. && (goal[1] - p[1]).abs() < 260. {
            self.splits.push(self.ticks);
            return true;
        }
        false
    }

    fn improved(&self) -> Option<Ghost> {
        if self.splits.len() != 3 || self.best.as_ref().is_some_and(|g| g.total <= self.ticks) {
            return None;
        }
        self.recording.finish(0, self.ticks)
    }

    pub fn draw(&mut self, host: &mut Host, active: bool, player: V3) {
        let tick = self.ticks as f64 - 2. + host.alpha;
        let pose = self
            .best
            .as_ref()
            .filter(|g| active && tick < g.total as f64)
            .and_then(|g| g.pose_at(tick))
            .filter(|g| (g.pos[0] - player[0]).hypot(g.pos[2] - player[2]) > 130.);
        let Some(pose) = pose else {
            if let Some(e) = self.model {
                host.commands.entity(e).insert(Visibility::Hidden);
            }
            return;
        };
        let root = *self.model.get_or_insert_with(|| ghost_model(host));
        let tf = Transform::from_translation(to_bevy(pose.pos))
            .with_rotation(Quat::from_rotation_y(pose.yaw as f32))
            .with_scale(Vec3::splat(crate::kart_anywhere::kart_scale(
                host.character,
            )));
        host.commands
            .entity(root)
            .insert((tf, Visibility::Inherited));
    }
}

// Cyan, translucent, with a helmet, visor, side pods, spoiler and four round tyres.
fn ghost_model(host: &mut Host) -> Entity {
    let root = host.spawn((Transform::default(), Visibility::Hidden));
    let [ice, ink, light] =
        [[0.14, 0.92, 1.], [0.09, 0.32, 0.57], [0.83, 1., 1.]].map(|[r, g, b]| {
            host.materials.add(StandardMaterial {
                base_color: Color::srgba(r, g, b, 0.49),
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            })
        });
    let mut parts = vec![];
    for (at, size, mat) in [
        ([0., 27., 0.], [98., 25., 180.], &ice),
        ([0., 40., 78.], [62., 15., 42.], &light),
        ([0., 59., -65.], [98., 12., 24.], &light),
        ([0., 55., -12.], [58., 42., 54.], &ice),
        ([0., 92., 20.], [58., 16., 18.], &ink),
        ([-47., 43., -8.], [12., 18., 82.], &light),
        ([47., 43., -8.], [12., 18., 82.], &light),
    ] {
        let m = host
            .meshes
            .add(Cuboid::from_size(Vec3::from_array(size) * SCALE));
        parts.push(host.spawn((
            Mesh3d(m),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(to_bevy(at)),
            bevy::light::NotShadowCaster,
        )));
    }
    let helmet = host.meshes.add(Sphere::new(35. * SCALE).mesh().uv(10, 6));
    parts.push(host.spawn((
        Mesh3d(helmet),
        MeshMaterial3d(ice),
        Transform::from_translation(to_bevy([0., 98., -4.])),
        bevy::light::NotShadowCaster,
    )));
    let tyre = host.meshes.add(
        Cylinder::new(25. * SCALE, 26. * SCALE)
            .mesh()
            .resolution(10),
    );
    for x in [-61., 61.] {
        for z in [-59., 59.] {
            parts.push(
                host.spawn((
                    Mesh3d(tyre.clone()),
                    MeshMaterial3d(ink.clone()),
                    Transform::from_translation(to_bevy([x, 25., z]))
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                    bevy::light::NotShadowCaster,
                )),
            );
        }
    }
    host.commands.entity(root).add_children(&parts);
    root
}

impl KartCourierExperiment {
    pub(super) fn sprint_tick(&mut self, host: &mut Host) {
        let s = &mut self.sprint;
        let Some(target) = s.target() else { return };
        if !s.step(self.kart, self.yaw, self.map.pos(target)) {
            return;
        }
        host.shell
            .cues
            .push(SfxCue::RedCoin(s.splits.len() as u32 - 1));
        if let Some(next) = s.target() {
            self.run.field = self.map.distances(next);
            host.courier.banner(
                time(s.ticks),
                format!("NEXT   {}", s.gates[s.splits.len()].1.to_uppercase()),
                GREEN,
            );
            return;
        }
        let previous = s.best.as_ref().map(|g| g.total);
        let mut record = false;
        let mut verdict = "FINISH";
        if self.auto.is_none() {
            if let Some(g) = s.improved() {
                if save(&path(self.route), &g).is_ok() {
                    record = true;
                    verdict = "NEW BEST   GHOST SAVED";
                    s.best = Some(g);
                } else {
                    verdict = "FINISH   SAVE FAILED";
                }
            } else if s.ticks > crate::experiments::kart_ghost::MAX_TICKS {
                verdict = "FINISH   OVER 8 MINUTE REPLAY LIMIT";
            }
        }
        let mut rows: Vec<_> = s
            .gates
            .iter()
            .zip(&s.splits)
            .map(|(g, &t)| (g.1.to_string(), time(t)))
            .collect();
        if let Some(t) = previous {
            rows.push(("Previous best".into(), time(t)));
        }
        host.courier.results = ResultsView {
            sprint: Some(time(s.ticks)),
            score: 0,
            verdict: verdict.into(),
            record,
            rows,
        };
        host.courier.screen = Screen::Results;
        self.phase = Phase::Over;
        self.phase_t = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn city_sprint_reaches_every_gate_and_replays_the_finish() {
        use crate::game::{runner::GameSim, world::CourseRequest};
        use crate::kart_anywhere::ride::Ride;
        let city = cc::city();
        let mut sim = GameSim::new(cc::load(CourseRequest::new(cc::COURSE_ID)), &[]);
        for _ in 0..20 {
            sim.tick(&ControllerSnapshot::default());
        }
        let map = RoadMap::build_with(
            &sim.course.world,
            sim.mario.pos,
            CELL,
            40000,
            cc::KART_ROOM,
            &|p| city.shut_in(p),
        );
        let mut s = Sprint::default();
        s.load(0, &map, &town_dests(&map));
        assert_eq!(s.gates.len(), 3);
        let mut bot = AutoDriver::default();
        let mut ride = Ride::summon(&mut sim).unwrap();
        let mut traffic = Traffic::new(city);
        let mut field = map.distances(s.target().unwrap());
        while let Some(n) = s.target() {
            assert!(
                s.ticks < 30 * 180,
                "gate {} at {:?}",
                s.splits.len() + 1,
                ride.pos()
            );
            let (x, y, _) = bot.steer(
                &map,
                &field,
                ride.pos(),
                ride.yaw() * PI / 32768.,
                ride.speed(),
            );
            let pad = ControllerSnapshot {
                stick_x: x,
                stick_y: y,
                stick_mag: x.hypot(y).min(64.),
                ..default()
            };
            assert!(!matches!(ride.pre_tick(&mut sim, &pad), Tick::Ended(_)));
            traffic.drive(city, ride.pos(), ride.speed(), &[], 1. / HZ);
            if let Some(push) = traffic.bump(ride.pos()) {
                bump_kart(&mut ride.kart, push);
            }
            if s.step(ride.pos(), ride.yaw() * PI / 32768., map.pos(n)) {
                if let Some(next) = s.target() {
                    field = map.distances(next);
                }
            }
            sim.tick(&ControllerSnapshot::default());
        }
        // No live record is read as a performance threshold for this test.
        s.best = None;
        let g = decode(&s.improved().unwrap().encode()).unwrap();
        for (&tick, &(n, _)) in s.splits.iter().zip(&s.gates) {
            let p = g.pose_at((tick - 1) as f64).unwrap().pos;
            let q = map.pos(n);
            assert!((q[0] - p[0]).hypot(q[2] - p[2]) < 450.);
        }
        eprintln!("Breezeport gate splits {:?}", s.splits);
        let file =
            std::env::temp_dir().join(format!("jumpman-sprint-test-{}.ghost", std::process::id()));
        save(&file, &g).unwrap();
        let read = std::fs::read_to_string(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(decode(&read), Some(g));
    }

    #[test]
    fn temporary_event_sites_have_drivable_floors() {
        use crate::game::{runner::GameSim, world::CourseRequest};
        let city = cc::city();
        let mut sim = GameSim::new(cc::load(CourseRequest::new(cc::COURSE_ID)), &[]);
        for _ in 0..20 {
            sim.tick(&ControllerSnapshot::default());
        }
        for [x, z] in cc::SLALOM.into_iter().chain([cc::LINK, cc::LINK_EXIT]) {
            let y = city.road_y(x, z);
            assert!(!city.shut_in([x, y, z]));
            crate::kart_anywhere::ride::walk_up(&mut sim, [x, y + 10., z], 16384.);
            assert!(
                crate::kart_anywhere::ride::can_summon(&sim).is_ok(),
                "{x},{z}"
            );
            assert!((sim.mario.pos[1] - y).abs() < 20.);
        }
    }

    #[test]
    fn only_a_completed_faster_sprint_replaces_the_ghost() {
        let mut s = Sprint::default();
        let goal = [0.; 3];
        assert!(!s.step([0., 400., 0.], 0., goal));
        for _ in 0..2 {
            assert!(s.step(goal, 1., goal));
        }
        assert!(s.improved().is_none());
        assert!(s.step(goal, 1., goal));
        let g = s.improved().unwrap();
        assert_eq!(decode(&g.encode()), Some(g.clone()));
        assert!(decode("invalid").is_none());
        assert!(g.pose_at(1.).unwrap().pos[1] > 100.);
        s.best = Some(g);
        assert!(s.improved().is_none());
        s.restart();
        for _ in 0..3 {
            s.step(goal, 1., goal);
        }
        assert_eq!(s.improved().unwrap().total, 3);
        assert_eq!(time(1801), "1:00.03");
    }
}
