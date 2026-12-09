//! Pint-Size Peak: everyone shrunk on a giant battlefield (the Shrink Ray's scaled course: Mario keeps his size and
//! physics while the course grows around him), racing up the slope from the start to the bridge, a climb a normal Mario
//! runs in five seconds. First to the star wins; the rest by finish time, then by how far up they got. 40 seconds at most.
use super::race::*;
use super::*;

/// How much bigger the battlefield is.
pub const SCALE: f64 = 4.0;
pub const SECS: f32 = 40.0;
/// Gap between the guide studs along the route.
const STUD_GAP: f64 = 700.0;

pub struct TinyPeak {
    pub race: Race,
    rng: Rng,
    field: Arc<Field>,
    bots: [bool; 4],
}

impl TinyPeak {
    pub fn new(seed: u64, active: [bool; 4], field: Arc<Field>) -> Self {
        // A real (scaled) course carries its route; on a stand-in disc the race is played at normal scale.
        let k = if field.route.len() >= 2 { SCALE } else { 1.0 };
        TinyPeak { race: Race::new(active, &field, SECS, k), rng: Rng::new(seed), field, bots: [false; 4] }
    }
}

impl MiniGame for TinyPeak {
    fn start(&self, p: usize) -> [f64; 3] {
        self.race.start(p)
    }

    fn step(&mut self, dt: f32, bodies: &[Body; 4], _drives: &[Drive; 4]) {
        self.race.step(dt, bodies, &self.field, self.bots);
    }

    fn bot(&mut self, p: usize, lvl: Level, bodies: &[Body; 4]) -> Drive {
        self.bots[p] = true;
        self.race.bot(p, lvl, &bodies[p], &self.field, &mut self.rng)
    }

    fn events(&mut self) -> Vec<MiniEv> {
        std::mem::take(&mut self.race.evs)
    }

    fn done(&self) -> bool {
        self.race.done()
    }

    fn time_left(&self) -> f32 {
        (self.race.secs - self.race.t).max(0.0)
    }

    fn scores(&self) -> [f32; 4] {
        self.race.scores()
    }

    fn view(&self) -> View {
        View::Chase
    }

    fn chase(&self, pos: [f64; 3]) -> Option<(usize, [f64; 2])> {
        Some((self.race.leader(), self.race.heading(pos)))
    }

    fn scene(&self, out: &mut Stage) {
        let end = self.race.rail.at(self.race.total()).point;
        // The star on its plinth at the top, big enough to see from the bottom of the giant slope.
        out.star_at = Some([end[0], end[1] + 160.0 + 20.0 * (self.race.t * 3.0).sin() as f64, end[2]]);
        out.star_scale = 2.6;
        let r = (2.2 * self.race.k.sqrt()) as f32;
        out.shape_w(Sh::Disc, [end[0], end[1] + 2.0, end[2]], [r, 0.06, r], 0xffffff);
        out.shape_w(Sh::Disc, [end[0], end[1] + 5.0, end[2]], [r * 0.82, 0.06, r * 0.82], 0xffd21f);
        let from = self.race.r.ids().filter(|&p| !self.race.finished(p)).map(|p| self.race.best[p]).fold(f64::MAX, f64::min);
        self.race.studs(out, if from == f64::MAX { self.race.total() } else { from }, STUD_GAP * self.race.k / SCALE, self.race.t, 0xffd21f);
        self.race.tags(out);
        if self.race.t < 1.2 {
            out.banner = "RACE TO THE STAR!".into();
        } else if self.race.order.len() == 1 && self.race.t - self.race.finish[self.race.order[0]].unwrap_or(0.0) < 1.5 {
            out.banner = "FIRST TO THE STAR!".into();
        } else if self.time_left() < 5.0 {
            out.banner = format!("{}", self.time_left().ceil() as i32);
        }
    }
}
