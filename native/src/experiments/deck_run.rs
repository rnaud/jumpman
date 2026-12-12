//! Star Deck, run structure: the branching map, encounters, rewards, shops, rest sites, events and
//! treasure, all engine-free and seeded. [`Run`] owns the persistent state between fights (health,
//! coins, deck, relics, potions) and hands a [`Combat`] its inputs.
use super::deck_core::*;

pub const ROW_WIDTHS: [usize; 6] = [2, 3, 3, 3, 2, 2];
pub const BOSS_ROW: usize = ROW_WIDTHS.len();
pub const START_COINS: i32 = 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum NodeKind {
    Battle,
    Elite,
    Shop,
    Rest,
    Event,
    Treasure,
    Boss,
}

impl NodeKind {
    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Battle => "Battle",
            NodeKind::Elite => "Elite",
            NodeKind::Shop => "Shop",
            NodeKind::Rest => "Campfire",
            NodeKind::Event => "Mystery",
            NodeKind::Treasure => "Treasure",
            NodeKind::Boss => "Boss",
        }
    }
}

/// A visible choice on the route. Keep scenery and its optional reward independent of combat RNG.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arena {
    Garden,
    Festival,
    Pines,
    Crystal,
    Foundry,
    Citadel,
    Hive,
    Tempest,
}

pub const ARENA_BONUS: i32 = 5;

pub struct Goal {
    pub short: &'static str,
    pub label: &'static str,
    pub met: fn(&Combat) -> bool,
}

impl Arena {
    pub fn name(self) -> &'static str {
        match self {
            Self::Garden => "Bloom Garden",
            Self::Festival => "Lantern Fair",
            Self::Pines => "Frost Pines",
            Self::Crystal => "Prism Pass",
            Self::Foundry => "King's Forge",
            Self::Citadel => "Ice Citadel",
            Self::Hive => "Amber Hive",
            Self::Tempest => "Storm Peak",
        }
    }

    /// Compact map caption, combat objective, and the matching victory condition.
    pub fn goal(self) -> Goal {
        match self {
            Self::Garden => Goal { short: "Chain 2", label: "Chain 2 moves", met: |c| c.best_chain >= 1 },
            Self::Festival => Goal { short: "4 cards", label: "Play 4 in one turn", met: |c| c.most_cards_in_turn >= 4 },
            Self::Pines => Goal { short: "8 Shell", label: "Hold 8 Shell", met: |c| c.peak_shell >= 8 },
            Self::Crystal => Goal { short: "Chain 3", label: "Chain 3 moves", met: |c| c.best_chain >= 2 },
            Self::Foundry | Self::Citadel | Self::Hive | Self::Tempest => Goal { short: "Boss", label: "Win by turn 8", met: |c| c.outcome == Outcome::Won && c.turn <= 8 },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub id: usize,
    pub row: usize,
    /// Horizontal position within the row, 0..1.
    pub x: f32,
    pub kind: NodeKind,
    pub next: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct Map {
    pub nodes: Vec<Node>,
    pub rows: Vec<Vec<usize>>,
}

impl Map {
    pub fn generate(rng: &mut Rng) -> Map {
        let mut nodes: Vec<Node> = vec![];
        let mut rows: Vec<Vec<usize>> = vec![];
        for (r, w) in ROW_WIDTHS.iter().enumerate() {
            let mut row = vec![];
            for i in 0..*w {
                // A little jitter so the map does not look like a grid.
                let x = ((i as f32 + 0.5) / *w as f32 + (rng.f32() - 0.5) * 0.08).clamp(0.05, 0.95);
                nodes.push(Node { id: nodes.len(), row: r, x, kind: NodeKind::Battle, next: vec![] });
                row.push(nodes.len() - 1);
            }
            rows.push(row);
        }
        let first = nodes.len();
        for x in [0.25, 0.75] {
            nodes.push(Node { id: nodes.len(), row: BOSS_ROW, x, kind: NodeKind::Boss, next: vec![] });
        }
        rows.push(vec![first, first + 1]);
        // Edges: each node reaches its nearest next-row node(s), then orphans get a parent.
        for r in 0..BOSS_ROW {
            let (cur, nxt) = (rows[r].clone(), rows[r + 1].clone());
            if r + 1 == BOSS_ROW {
                for c in &cur {
                    nodes[*c].next.extend_from_slice(&nxt);
                }
                continue;
            }
            for c in &cur {
                let cx = nodes[*c].x;
                let mut order: Vec<usize> = nxt.clone();
                order.sort_by(|a, b| (nodes[*a].x - cx).abs().partial_cmp(&(nodes[*b].x - cx).abs()).unwrap());
                nodes[*c].next.push(order[0]);
                if order.len() > 1 && rng.chance(0.55) && (nodes[order[1]].x - cx).abs() < 0.5 {
                    nodes[*c].next.push(order[1]);
                }
            }
            for n in &nxt {
                if !cur.iter().any(|c| nodes[*c].next.contains(n)) {
                    let nx = nodes[*n].x;
                    let parent = *cur.iter().min_by(|a, b| (nodes[**a].x - nx).abs().partial_cmp(&(nodes[**b].x - nx).abs()).unwrap()).unwrap();
                    nodes[parent].next.push(*n);
                }
            }
            for c in &cur {
                let mut next = std::mem::take(&mut nodes[*c].next);
                next.sort_by(|a, b| nodes[*a].x.partial_cmp(&nodes[*b].x).unwrap());
                next.dedup();
                nodes[*c].next = next;
            }
        }
        // Kinds.
        for r in 1..BOSS_ROW {
            for id in rows[r].clone() {
                let roll = rng.below(100);
                nodes[id].kind = if r == BOSS_ROW - 1 {
                    NodeKind::Rest
                } else if roll < 44 {
                    NodeKind::Battle
                } else if roll < 62 {
                    NodeKind::Event
                } else if roll < 72 {
                    NodeKind::Shop
                } else if roll < 82 {
                    NodeKind::Rest
                } else if roll < 92 && r >= 2 {
                    NodeKind::Elite
                } else if r >= 2 {
                    NodeKind::Treasure
                } else {
                    NodeKind::Battle
                };
            }
        }
        // The last row before the boss: a campfire and a shop.
        let last = rows[BOSS_ROW - 1].clone();
        nodes[last[0]].kind = NodeKind::Rest;
        nodes[last[1]].kind = NodeKind::Shop;
        if rng.chance(0.5) {
            let (a, b) = (nodes[last[0]].kind, nodes[last[1]].kind);
            nodes[last[0]].kind = b;
            nodes[last[1]].kind = a;
        }
        // Guarantees: at least one of each special kind, each on its own node (rows 1..=4).
        let mut locked: Vec<usize> = vec![];
        for (kind, rlo, rhi) in [(NodeKind::Elite, 3, 4), (NodeKind::Treasure, 2, 3), (NodeKind::Event, 1, 3), (NodeKind::Shop, 1, 3), (NodeKind::Rest, 1, 3)] {
            let have = (1..=BOSS_ROW - 1).any(|r| rows[r].iter().any(|id| nodes[*id].kind == kind));
            if !have {
                let count = |nodes: &Vec<Node>, k: NodeKind| (1..BOSS_ROW).map(|r| rows[r].iter().filter(|id| nodes[**id].kind == k).count()).sum::<usize>();
                let cands: Vec<usize> = (rlo..=rhi).flat_map(|r| rows[r].iter().copied()).filter(|id| !locked.contains(id) && (!matches!(nodes[*id].kind, NodeKind::Elite | NodeKind::Treasure | NodeKind::Event | NodeKind::Shop | NodeKind::Rest) || count(&nodes, nodes[*id].kind) > 1)).collect();
                let id = cands[rng.below(cands.len() as u32) as usize];
                nodes[id].kind = kind;
                locked.push(id);
            }
        }
        Map { nodes, rows }
    }

    pub fn boss(&self) -> usize {
        self.rows[BOSS_ROW][0]
    }

    pub fn start_nodes(&self) -> &[usize] {
        &self.rows[0]
    }

    /// Whether `from` can reach the boss (every node must).
    pub fn reaches_boss(&self, from: usize) -> bool {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack = vec![from];
        while let Some(n) = stack.pop() {
            if self.nodes[n].kind == NodeKind::Boss {
                return true;
            }
            if std::mem::replace(&mut seen[n], true) {
                continue;
            }
            stack.extend(self.nodes[n].next.iter().copied());
        }
        false
    }

    /// Nodes reachable from the start row.
    pub fn reachable(&self) -> Vec<bool> {
        let mut seen = vec![false; self.nodes.len()];
        let mut stack: Vec<usize> = self.rows[0].clone();
        while let Some(n) = stack.pop() {
            if std::mem::replace(&mut seen[n], true) {
                continue;
            }
            stack.extend(self.nodes[n].next.iter().copied());
        }
        seen
    }
}

// ---------------------------------------------------------------------------------------------
// Encounters, rewards, shop pricing
// ---------------------------------------------------------------------------------------------

pub fn encounter(kind: NodeKind, row: usize, rng: &mut Rng) -> Vec<EnemyKind> {
    encounter_in(1, kind, row, rng)
}

/// Foes for a node of `act`: the first act's lawn crowd, or the second act's high-country set.
pub fn encounter_in(act: u8, kind: NodeKind, row: usize, rng: &mut Rng) -> Vec<EnemyKind> {
    use EnemyKind::*;
    if act >= 2 {
        return match kind {
            NodeKind::Boss => vec![Bulwark],
            NodeKind::Elite => vec![if rng.chance(0.5) { Grabber } else { IvoryKeys }],
            _ => {
                let easy: &[&[EnemyKind]] = &[&[Creepmite, Creepmite], &[Peeper], &[Glider, Creepmite], &[Frostkite, Frostkite], &[Puffcap, Swooper]];
                let hard: &[&[EnemyKind]] = &[&[Burrower, Frostkite], &[Peeper, Glider], &[Puffcap, Creepmite], &[Burrower], &[Glider, Creepmite], &[Peeper, Swooper], &[Frostkite, Puffcap], &[Creepmite, Creepmite, Swooper]];
                let pool = if row <= 1 || (row == 2 && rng.chance(0.4)) { easy } else { hard };
                pool[rng.below(pool.len() as u32) as usize].to_vec()
            }
        };
    }
    match kind {
        NodeKind::Boss => vec![FuseKing],
        NodeKind::Elite => vec![if rng.chance(0.5) { TetherHound } else { HornCaptain }],
        _ => {
            let easy: &[&[EnemyKind]] = &[&[Scuttler, Scuttler], &[Scuttler, Swooper], &[Prickle], &[Swooper, Swooper, Swooper], &[FusePup, Scuttler], &[Scuttler, Scuttler, Swooper]];
            let hard: &[&[EnemyKind]] = &[&[Rammer, Scuttler], &[Snapvine, Zapper], &[Gloomwisp, FusePup], &[Shellback, Prickle], &[Slab], &[Zapper, Swooper, Swooper], &[Rammer, Gloomwisp], &[Snapvine, Scuttler, FusePup], &[Shellback, Gloomwisp]];
            let pool = if row <= 1 { easy } else if row == 2 && rng.chance(0.4) { easy } else { hard };
            pool[rng.below(pool.len() as u32) as usize].to_vec()
        }
    }
}

/// Rarity weights (per 100) for card rewards: normal fights, elites, shop stock.
pub fn rarity_weights(kind: NodeKind) -> [u32; 3] {
    match kind {
        NodeKind::Elite | NodeKind::Boss => [45, 40, 15],
        NodeKind::Shop => [55, 35, 10],
        _ => [60, 33, 7],
    }
}

pub fn roll_rarity(w: [u32; 3], rng: &mut Rng) -> Rarity {
    let r = rng.below(w[0] + w[1] + w[2]);
    if r < w[0] {
        Rarity::Common
    } else if r < w[0] + w[1] {
        Rarity::Uncommon
    } else {
        Rarity::Rare
    }
}

/// `n` distinct card choices.
pub fn roll_cards(n: usize, kind: NodeKind, rng: &mut Rng) -> Vec<Card> {
    roll_cards_in(n, kind, 1, rng)
}

pub fn roll_cards_in(n: usize, kind: NodeKind, act: u8, rng: &mut Rng) -> Vec<Card> {
    let mut out: Vec<Card> = vec![];
    let w = rarity_weights(kind);
    let mut guard = 0;
    while out.len() < n && guard < 100 {
        guard += 1;
        let pool = reward_pool_in(roll_rarity(w, rng), act);
        let id = pool[rng.below(pool.len() as u32) as usize];
        if !out.iter().any(|c| c.id == id) {
            out.push(Card::new(id));
        }
    }
    out
}

pub fn card_price(c: Card, rng: &mut Rng) -> i32 {
    let base = match c.def().rarity {
        Rarity::Common => 45,
        Rarity::Uncommon => 75,
        Rarity::Rare => 150,
        _ => 30,
    };
    let jitter = 90 + rng.below(21) as i32;
    base * jitter / 100
}

pub fn remove_price(removed: u32) -> i32 {
    75 + 25 * removed as i32
}

#[derive(Clone, Debug, Default)]
pub struct Reward {
    pub gold: i32,
    pub arena_bonus: bool,
    pub cards: Vec<Card>,
    pub relic: Option<Relic>,
    pub potion: Option<Potion>,
    pub gold_taken: bool,
    pub relic_taken: bool,
    pub potion_taken: bool,
    pub card_done: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Shop {
    pub cards: Vec<(Card, i32, bool)>,
    pub relics: Vec<(Relic, i32, bool)>,
    pub potions: Vec<(Potion, i32, bool)>,
    pub removed: u32,
    pub removal_used: bool,
}

// ---------------------------------------------------------------------------------------------
// Events
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EventId {
    WarpPipe,
    ToadStall,
    MushroomRing,
    StarFountain,
    CannonAlcove,
}

pub const EVENTS: [EventId; 5] = [EventId::WarpPipe, EventId::ToadStall, EventId::MushroomRing, EventId::StarFountain, EventId::CannonAlcove];

impl EventId {
    pub fn title(self) -> &'static str {
        match self {
            EventId::WarpPipe => "The Humming Pipe",
            EventId::ToadStall => "Toad's Back-Alley Stall",
            EventId::MushroomRing => "Ring of Mushrooms",
            EventId::StarFountain => "The Star Fountain",
            EventId::CannonAlcove => "Cannon Alcove",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            EventId::WarpPipe => "A green pipe hums with warm light. Something rattles deep inside.",
            EventId::ToadStall => "A hooded Toad lays out wares on a crate. \"Psst. Cheap. Don't ask.\"",
            EventId::MushroomRing => "Two toadstools glow in a fairy ring: one red, one blue-spotted.",
            EventId::StarFountain => "Star-water trickles over mossy stone. Coins glint at the bottom.",
            EventId::CannonAlcove => "An old cannon points at a distant ledge, fuse still dry.",
        }
    }
    /// (label, detail) per option; `Run::event_enabled` says which can be chosen.
    pub fn options(self) -> Vec<(&'static str, &'static str)> {
        match self {
            EventId::WarpPipe => vec![("Jump in", "50%: a relic. 50%: lose 10 HP, find 30 coins."), ("Peek inside", "Gain 15 coins."), ("Leave", "Walk away.")],
            EventId::ToadStall => vec![("Buy a card (25 coins)", "A random uncommon card."), ("Haggle", "Gain 12 coins. Add a Bruise to your deck."), ("Leave", "Walk away.")],
            EventId::MushroomRing => vec![("Eat the red one", "Heal 25% of max HP."), ("Eat the blue-spotted one", "+6 max HP, take 6 damage."), ("Leave", "Walk away.")],
            EventId::StarFountain => vec![("Toss in 30 coins", "Upgrade a random card."), ("Drink deeply", "Heal 10 HP. Add a Bruise."), ("Leave", "Walk away.")],
            EventId::CannonAlcove => vec![("Fire yourself", "Lose 12 HP. Gain a random rare card."), ("Scrap the cannon", "Gain 40 coins, lose 5 HP."), ("Leave", "Walk away.")],
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The run
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Map,
    Combat,
    Reward,
    Shop,
    Rest,
    Event,
    Treasure,
    /// The Act 1 boss is down: the road climbs to the second act.
    ActClear,
    Won,
    Lost,
}

/// Acts in a full run.
pub const ACTS: u8 = 2;

/// The Ascension ladder: each level adds one modifier on top of all the lower ones, and winning a run at the highest
/// unlocked level opens the next.
pub const ASCENSIONS: u8 = 6;

pub fn ascension_text(level: u8) -> &'static str {
    match level {
        0 => "The standard climb.",
        1 => "Foes have 10% more health.",
        2 => "Elites and bosses start every fight Pumped 1.",
        3 => "You start with a Bruise in your deck.",
        4 => "Campfires heal 20% instead of 30%.",
        5 => "Start with 8 less max health.",
        _ => "Bosses have 20% more health and 10 Shell.",
    }
}

/// Short title of an Ascension level (picker chips, the results card).
pub fn ascension_name(level: u8) -> String {
    if level == 0 { "Standard".into() } else { format!("Ascension {level}") }
}

/// The combat side of the Ascension ladder: foe health, elite and boss Pumped, boss health and Shell.
pub fn hp_percent(level: u8, boss: bool) -> i32 {
    100 + 10 * i32::from(level >= 1) + 20 * i32::from(level >= 6 && boss)
}

pub fn apply_ascension(c: &mut Combat, level: u8) {
    for f in c.foes.iter_mut() {
        let info = f.kind.info();
        let pct = hp_percent(level, info.boss);
        if level >= 6 && info.boss {
            f.shell += 10;
        }
        if pct != 100 {
            f.max_hp = f.max_hp * pct / 100;
            f.hp = (f.hp * pct / 100).max(1);
        }
        if level >= 2 && (info.elite || info.boss) {
            f.st.add(Status::Pumped, 1);
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Stats {
    /// Bosses beaten (one per act).
    pub bosses: u32,
    pub nodes_cleared: u32,
    pub battles: u32,
    pub elites: u32,
    pub cards_played: u32,
    pub damage: i32,
    pub best_chain: i32,
    pub coins_earned: i32,
}

#[derive(Clone, Debug)]
pub struct Run {
    pub seed: u64,
    pub hero: Hero,
    pub rng: Rng,
    pub hp: i32,
    pub max_hp: i32,
    pub coins: i32,
    pub deck: Vec<Card>,
    pub relics: Vec<Relic>,
    pub potions: [Option<Potion>; POTION_SLOTS],
    pub map: Map,
    pub pos: Option<usize>,
    pub cleared: Vec<usize>,
    pub screen: Screen,
    pub combat: Option<Combat>,
    pub reward: Option<Reward>,
    pub shop: Option<Shop>,
    pub event: Option<EventId>,
    pub event_result: Option<String>,
    pub treasure: Option<Relic>,
    pub rested: bool,
    pub seen_events: Vec<EventId>,
    pub stats: Stats,
    /// 1 or 2: which act's map the hero walks.
    pub act: u8,
    /// Ascension level the run was started on (0 = standard).
    pub ascension: u8,
    /// Node being fought (kind, row) for rewards.
    fight_node: Option<usize>,
}

impl Run {
    pub fn new(seed: u64, hero: Hero) -> Run {
        Run::with(seed, hero, 0)
    }

    pub fn with(seed: u64, hero: Hero, ascension: u8) -> Run {
        let mut rng = Rng::new(seed ^ 0x57A2_DEC4);
        let map = Map::generate(&mut rng);
        let ascension = ascension.min(ASCENSIONS);
        let max_hp = hero.max_hp() - if ascension >= 5 { 8 } else { 0 };
        let mut deck = hero.starter_deck();
        if ascension >= 3 {
            deck.push(Card::new(card_id("bruise")));
        }
        Run {
            act: 1,
            ascension,
            seed,
            hero,
            rng,
            hp: max_hp,
            max_hp,
            coins: START_COINS,
            deck,
            relics: vec![],
            potions: [None; POTION_SLOTS],
            map,
            pos: None,
            cleared: vec![],
            screen: Screen::Map,
            combat: None,
            reward: None,
            shop: None,
            event: None,
            event_result: None,
            treasure: None,
            rested: false,
            seen_events: vec![],
            stats: Stats::default(),
            fight_node: None,
        }
    }

    pub fn has(&self, r: Relic) -> bool {
        self.relics.contains(&r)
    }

    /// Nodes you may step to now.
    pub fn available(&self) -> Vec<usize> {
        match self.pos {
            None => self.map.rows[0].clone(),
            Some(p) => self.map.nodes[p].next.clone(),
        }
    }

    pub fn add_relic(&mut self, r: Relic) {
        if self.has(r) {
            return;
        }
        self.relics.push(r);
        match r {
            Relic::BigMushroom => {
                self.max_hp += 12;
                self.hp += 12;
            }
            Relic::CoinPouch => {
                self.coins += 30;
                self.stats.coins_earned += 30;
            }
            _ => {}
        }
    }

    pub fn random_relic(&mut self) -> Option<Relic> {
        let pool: Vec<Relic> = RELICS.iter().copied().filter(|r| !self.has(*r) && r.act() <= self.act).collect();
        if pool.is_empty() {
            return None;
        }
        Some(pool[self.rng.below(pool.len() as u32) as usize])
    }

    pub fn gain_coins(&mut self, n: i32) {
        self.coins += n;
        if n > 0 {
            self.stats.coins_earned += n;
        }
    }

    pub fn heal(&mut self, n: i32) {
        self.hp = (self.hp + n).min(self.max_hp);
    }

    pub fn add_potion(&mut self, p: Potion) -> bool {
        if let Some(slot) = self.potions.iter_mut().find(|s| s.is_none()) {
            *slot = Some(p);
            true
        } else {
            false
        }
    }

    pub fn boss_kind(&self, id: usize) -> EnemyKind {
        debug_assert_eq!(self.map.nodes[id].kind, NodeKind::Boss);
        match (self.act, id == self.map.boss()) {
            (1, true) => EnemyKind::FuseKing,
            (1, false) => EnemyKind::HoneyQueen,
            (_, true) => EnemyKind::Bulwark,
            (_, false) => EnemyKind::StormOwl,
        }
    }

    pub fn arena(&self, id: usize) -> Arena {
        let node = &self.map.nodes[id];
        // Neighbouring lanes offer different objectives. Rotate the pair between rows and seeds.
        let lane = id - self.map.rows[node.row][0];
        let alternate = (lane + node.row + (self.seed & 1) as usize) % 2 == 1;
        match (self.act, node.kind, alternate) {
            (1, NodeKind::Boss, _) if lane == 1 => Arena::Hive,
            (_, NodeKind::Boss, _) if lane == 1 => Arena::Tempest,
            (1, NodeKind::Boss, _) => Arena::Foundry,
            (_, NodeKind::Boss, _) => Arena::Citadel,
            (1, _, false) => Arena::Garden,
            (1, _, true) => Arena::Festival,
            (_, _, false) => Arena::Pines,
            (_, _, true) => Arena::Crystal,
        }
    }

    pub fn enter_node(&mut self, id: usize) -> Result<(), &'static str> {
        if self.screen != Screen::Map {
            return Err("not on the map");
        }
        if !self.available().contains(&id) {
            return Err("not reachable");
        }
        self.pos = Some(id);
        let node = self.map.nodes[id].clone();
        match node.kind {
            NodeKind::Battle | NodeKind::Elite | NodeKind::Boss => {
                let foes = if node.kind == NodeKind::Boss {
                    vec![self.boss_kind(id)]
                } else {
                    encounter_in(self.act, node.kind, node.row, &mut self.rng)
                };
                self.start_combat(&foes);
                self.fight_node = Some(id);
            }
            NodeKind::Shop => {
                self.shop = Some(self.stock_shop());
                self.screen = Screen::Shop;
            }
            NodeKind::Rest => {
                self.rested = false;
                self.screen = Screen::Rest;
            }
            NodeKind::Event => {
                let pool: Vec<EventId> = EVENTS.iter().copied().filter(|e| !self.seen_events.contains(e)).collect();
                let pool = if pool.is_empty() { EVENTS.to_vec() } else { pool };
                let ev = pool[self.rng.below(pool.len() as u32) as usize];
                self.seen_events.push(ev);
                self.event = Some(ev);
                self.event_result = None;
                self.screen = Screen::Event;
            }
            NodeKind::Treasure => {
                self.treasure = self.random_relic();
                self.screen = Screen::Treasure;
            }
        }
        Ok(())
    }

    /// Start a fight with an explicit foe list (also used by test hooks).
    pub fn start_combat(&mut self, foes: &[EnemyKind]) {
        let seed = self.rng.next_u32() as u64 | (self.rng.next_u32() as u64) << 32;
        let mut c = Combat::new(seed, self.hero, self.hp, self.max_hp, &self.deck, &self.relics, self.potions, foes);
        apply_ascension(&mut c, self.ascension);
        self.combat = Some(c);
        self.screen = Screen::Combat;
    }

    /// Call when the combat is over: banks health and potions, builds rewards or ends the run.
    pub fn finish_combat(&mut self) {
        let Some(c) = self.combat.take() else { return };
        self.hp = c.hp.max(0);
        self.potions = c.potions;
        self.stats.cards_played += c.cards_played;
        self.stats.damage += c.damage_dealt;
        self.stats.best_chain = self.stats.best_chain.max(c.best_chain);
        if c.outcome == Outcome::Lost {
            self.screen = Screen::Lost;
            return;
        }
        let node = self.fight_node.take().map(|i| self.map.nodes[i].clone());
        let kind = node.as_ref().map_or(NodeKind::Battle, |n| n.kind);
        self.stats.battles += 1;
        if self.has(Relic::HeartLocket) {
            self.heal(6);
        }
        let mut gold = match kind {
            NodeKind::Elite => 28 + self.rng.below(12) as i32,
            NodeKind::Boss => 60,
            _ => 12 + self.rng.below(10) as i32,
        };
        // The high country pays better.
        if self.act >= 2 {
            gold = gold * 3 / 2;
        }
        if kind == NodeKind::Boss {
            self.stats.bosses += 1;
        }
        if self.has(Relic::CoinPouch) {
            gold += 6;
        }
        if kind == NodeKind::Elite {
            self.stats.elites += 1;
        }
        let arena_bonus = node.as_ref().is_some_and(|n| (self.arena(n.id).goal().met)(&c));
        if arena_bonus {
            gold += ARENA_BONUS;
        }
        let mut r = Reward { gold, arena_bonus, cards: roll_cards_in(3, kind, self.act, &mut self.rng), ..Default::default() };
        if kind == NodeKind::Elite {
            r.relic = self.random_relic();
        }
        if kind != NodeKind::Boss && self.rng.chance(0.4) && self.potions.iter().any(|p| p.is_none()) {
            r.potion = Some(POTIONS[self.rng.below(POTIONS.len() as u32) as usize]);
        }
        if kind == NodeKind::Boss && self.act >= ACTS {
            r.cards.clear();
            r.card_done = true;
        } else if kind == NodeKind::Boss {
            // The Act 1 boss drops a rare pick and a relic for the climb ahead.
            let pool = reward_pool_in(Rarity::Rare, 2);
            r.cards.clear();
            let mut guard = 0;
            while r.cards.len() < 3 && guard < 60 {
                guard += 1;
                let c = Card::new(pool[self.rng.below(pool.len() as u32) as usize]);
                if !r.cards.contains(&c) {
                    r.cards.push(c);
                }
            }
            r.relic = self.random_relic();
        }
        self.reward = Some(r);
        self.screen = Screen::Reward;
    }

    fn node_done(&mut self) {
        if let Some(p) = self.pos {
            self.cleared.push(p);
            self.stats.nodes_cleared += 1;
            if self.map.nodes[p].kind == NodeKind::Boss {
                self.screen = if self.act >= ACTS { Screen::Won } else { Screen::ActClear };
                return;
            }
        }
        self.screen = Screen::Map;
    }

    /// Leave the act-clear screen: a fresh map for the next act, and a rest on the way up (heal three quarters of what is missing).
    pub fn begin_next_act(&mut self) -> bool {
        if self.screen != Screen::ActClear {
            return false;
        }
        self.act += 1;
        self.map = Map::generate(&mut self.rng);
        self.pos = None;
        self.cleared.clear();
        let missing = self.max_hp - self.hp;
        self.heal((missing * 3 + 3) / 4);
        self.screen = Screen::Map;
        true
    }

    // Rewards -------------------------------------------------------------------------------

    pub fn take_card(&mut self, i: usize) -> bool {
        let Some(r) = self.reward.as_mut() else { return false };
        if r.card_done || i >= r.cards.len() {
            return false;
        }
        let c = r.cards[i];
        r.card_done = true;
        self.deck.push(c);
        true
    }
    pub fn skip_card(&mut self) {
        if let Some(r) = self.reward.as_mut() {
            r.card_done = true;
        }
    }
    pub fn take_gold(&mut self) {
        let Some(r) = self.reward.as_mut() else { return };
        if !r.gold_taken {
            r.gold_taken = true;
            let g = r.gold;
            self.gain_coins(g);
        }
    }
    pub fn take_relic(&mut self) {
        let Some(r) = self.reward.as_mut() else { return };
        if !r.relic_taken {
            if let Some(x) = r.relic {
                r.relic_taken = true;
                self.add_relic(x);
            }
        }
    }
    pub fn take_potion(&mut self) -> bool {
        let Some(r) = self.reward.as_mut() else { return false };
        let Some(p) = r.potion else { return false };
        if r.potion_taken {
            return false;
        }
        if self.potions.iter().any(|s| s.is_none()) {
            r.potion_taken = true;
            self.add_potion(p);
            true
        } else {
            false
        }
    }
    /// Collect everything left (gold/relic) and move on.
    pub fn leave_reward(&mut self) {
        self.take_gold();
        self.take_relic();
        self.reward = None;
        self.node_done();
    }

    // Shop ----------------------------------------------------------------------------------

    fn stock_shop(&mut self) -> Shop {
        let cards = roll_cards_in(5, NodeKind::Shop, self.act, &mut self.rng);
        let mut shop = Shop::default();
        for c in cards {
            let p = card_price(c, &mut self.rng);
            shop.cards.push((c, p, false));
        }
        for _ in 0..2 {
            if let Some(r) = self.random_relic() {
                if !shop.relics.iter().any(|(x, _, _)| *x == r) {
                    shop.relics.push((r, r.price(), false));
                }
            }
        }
        for _ in 0..2 {
            let p = POTIONS[self.rng.below(POTIONS.len() as u32) as usize];
            shop.potions.push((p, p.price(), false));
        }
        shop
    }

    pub fn buy_card(&mut self, i: usize) -> bool {
        let Some(shop) = self.shop.as_mut() else { return false };
        let Some(&(c, price, sold)) = shop.cards.get(i) else { return false };
        if sold || self.coins < price {
            return false;
        }
        shop.cards[i].2 = true;
        self.coins -= price;
        self.deck.push(c);
        true
    }
    pub fn buy_relic(&mut self, i: usize) -> bool {
        let Some(shop) = self.shop.as_mut() else { return false };
        let Some(&(r, price, sold)) = shop.relics.get(i) else { return false };
        if sold || self.coins < price {
            return false;
        }
        shop.relics[i].2 = true;
        self.coins -= price;
        self.add_relic(r);
        true
    }
    pub fn buy_potion(&mut self, i: usize) -> bool {
        let Some(shop) = self.shop.as_mut() else { return false };
        let Some(&(p, price, sold)) = shop.potions.get(i) else { return false };
        if sold || self.coins < price || !self.potions.iter().any(|s| s.is_none()) {
            return false;
        }
        shop.potions[i].2 = true;
        self.coins -= price;
        self.add_potion(p);
        true
    }
    pub fn removal_price(&self) -> i32 {
        remove_price(self.shop.as_ref().map_or(0, |s| s.removed) + self.stats_removed())
    }
    fn stats_removed(&self) -> u32 {
        0
    }
    /// Pay to remove deck card `i` (one removal per visit).
    pub fn remove_card(&mut self, i: usize) -> bool {
        let price = self.removal_price();
        let Some(shop) = self.shop.as_mut() else { return false };
        if shop.removal_used || self.coins < price || i >= self.deck.len() || self.deck.len() <= 5 {
            return false;
        }
        shop.removal_used = true;
        shop.removed += 1;
        self.coins -= price;
        self.deck.remove(i);
        true
    }
    pub fn leave_shop(&mut self) {
        self.shop = None;
        self.node_done();
    }

    // Rest ----------------------------------------------------------------------------------

    pub fn rest_heal(&mut self) -> bool {
        if self.rested {
            return false;
        }
        self.rested = true;
        let n = (self.max_hp as f32 * self.rest_fraction()).round() as i32;
        self.heal(n);
        true
    }
    /// Share of max health a campfire rest heals (less from Ascension 4).
    pub fn rest_fraction(&self) -> f32 {
        if self.ascension >= 4 { 0.2 } else { 0.3 }
    }
    pub fn rest_upgrade(&mut self, i: usize) -> bool {
        if self.rested || i >= self.deck.len() || !self.deck[i].can_upgrade() {
            return false;
        }
        self.rested = true;
        self.deck[i].up = true;
        true
    }
    pub fn leave_rest(&mut self) {
        self.node_done();
    }

    // Events --------------------------------------------------------------------------------

    pub fn event_enabled(&self, i: usize) -> bool {
        match (self.event, i) {
            (Some(EventId::ToadStall), 0) => self.coins >= 25,
            (Some(EventId::StarFountain), 0) => self.coins >= 30 && self.deck.iter().any(|c| c.can_upgrade()),
            _ => true,
        }
    }

    pub fn event_choose(&mut self, i: usize) -> bool {
        let Some(ev) = self.event else { return false };
        if self.event_result.is_some() || i >= ev.options().len() || !self.event_enabled(i) {
            return false;
        }
        let msg: String = match (ev, i) {
            (EventId::WarpPipe, 0) => {
                if self.rng.chance(0.5) {
                    match self.random_relic() {
                        Some(r) => {
                            self.add_relic(r);
                            format!("A trinket tumbles out: {}!", r.name())
                        }
                        None => {
                            self.gain_coins(30);
                            "Only coins this time: +30.".into()
                        }
                    }
                } else {
                    self.hp = (self.hp - 10).max(1);
                    self.gain_coins(30);
                    "Something bites! -10 HP, but you grab 30 coins.".into()
                }
            }
            (EventId::WarpPipe, 1) => {
                self.gain_coins(15);
                "You fish out 15 coins.".into()
            }
            (EventId::ToadStall, 0) => {
                self.coins -= 25;
                let pool = reward_pool(Rarity::Uncommon);
                let c = Card::new(pool[self.rng.below(pool.len() as u32) as usize]);
                self.deck.push(c);
                format!("Toad slips you {}.", c.name())
            }
            (EventId::ToadStall, 1) => {
                self.gain_coins(12);
                self.deck.push(Card::new(card_id("bruise")));
                "+12 coins, and a Bruise from the scuffle.".into()
            }
            (EventId::MushroomRing, 0) => {
                let n = (self.max_hp as f32 * 0.25).round() as i32;
                self.heal(n);
                format!("Sweet and warm. Healed {n}.")
            }
            (EventId::MushroomRing, 1) => {
                self.max_hp += 6;
                self.hp = (self.hp - 6).max(1);
                "Bitter! +6 max HP, -6 HP.".into()
            }
            (EventId::StarFountain, 0) => {
                self.coins -= 30;
                let idx: Vec<usize> = (0..self.deck.len()).filter(|i| self.deck[*i].can_upgrade()).collect();
                let k = idx[self.rng.below(idx.len() as u32) as usize];
                self.deck[k].up = true;
                format!("The water glows. {} is upgraded.", self.deck[k].name())
            }
            (EventId::StarFountain, 1) => {
                self.heal(10);
                self.deck.push(Card::new(card_id("bruise")));
                "Refreshing, but it leaves a Bruise. Healed 10.".into()
            }
            (EventId::CannonAlcove, 0) => {
                self.hp = (self.hp - 12).max(1);
                let pool = reward_pool(Rarity::Rare);
                let c = Card::new(pool[self.rng.below(pool.len() as u32) as usize]);
                self.deck.push(c);
                format!("BOOM! -12 HP. On the ledge: {}.", c.name())
            }
            (EventId::CannonAlcove, 1) => {
                self.gain_coins(40);
                self.hp = (self.hp - 5).max(1);
                "Scrap sells well: +40 coins, -5 HP.".into()
            }
            _ => "You walk on.".into(),
        };
        self.event_result = Some(msg);
        true
    }

    pub fn leave_event(&mut self) {
        self.event = None;
        self.event_result = None;
        self.node_done();
    }

    // Treasure ------------------------------------------------------------------------------

    pub fn take_treasure(&mut self) {
        if let Some(r) = self.treasure.take() {
            self.add_relic(r);
        }
        let g = 25 + self.rng.below(16) as i32;
        self.gain_coins(g);
        self.node_done();
    }

    // Potions outside combat ---------------------------------------------------------------

    pub fn drink_tonic(&mut self, slot: usize) -> bool {
        if self.potions.get(slot).copied().flatten() == Some(Potion::Tonic) && self.screen != Screen::Combat {
            self.potions[slot] = None;
            self.heal(15);
            true
        } else {
            false
        }
    }

    pub fn discard_potion(&mut self, slot: usize) {
        if slot < POTION_SLOTS && self.screen != Screen::Combat {
            self.potions[slot] = None;
        }
    }

    /// Score shown on the summary.
    pub fn score(&self) -> i32 {
        let s = &self.stats;
        let boss = s.bosses as i32 * 250 + (self.screen == Screen::Won) as i32 * 150;
        let base = s.nodes_cleared as i32 * 15 + s.elites as i32 * 25 + s.battles as i32 * 10 + s.best_chain * 5 + self.coins / 2 + self.hp + boss;
        // Each Ascension level is worth a tenth more.
        base * (10 + self.ascension as i32) / 10
    }

    pub fn won(&self) -> bool {
        self.screen == Screen::Won
    }
    pub fn lost(&self) -> bool {
        self.screen == Screen::Lost
    }
    pub fn ended(&self) -> bool {
        self.won() || self.lost()
    }
    /// How deep the run got (1-based stops cleared).
    pub fn depth(&self) -> u32 {
        self.stats.nodes_cleared + (self.screen == Screen::Combat) as u32
    }

    /// A simple automatic policy used by tests and `JUMPMAN_DECK_AUTOPLAY`: take the first safe route, add the
    /// first reward card, heal at rest, buy nothing.
    pub fn bot_act(&mut self) {
        match self.screen {
            Screen::Map => {
                let av = self.available();
                // Prefer rest/shop/battle over elites when hurt.
                let pick = av.iter().copied().min_by_key(|id| {
                    let k = self.map.nodes[*id].kind;
                    let weight = match k {
                        NodeKind::Rest => 0,
                        NodeKind::Treasure => 1,
                        NodeKind::Event => 2,
                        NodeKind::Shop => 3,
                        NodeKind::Battle => 4,
                        NodeKind::Elite => 6,
                        NodeKind::Boss => 0,
                    };
                    weight + if self.hp * 2 < self.max_hp && k == NodeKind::Elite { 10 } else { 0 }
                });
                if let Some(id) = pick {
                    let _ = self.enter_node(id);
                }
            }
            Screen::Combat => {
                if let Some(c) = self.combat.as_mut() {
                    c.bot_fight(80);
                }
                self.finish_combat();
            }
            Screen::Reward => {
                let pick = self.reward.as_ref().and_then(|r| {
                    r.cards.iter().position(|c| matches!(c.def().kind, Kind::Attack) && c.def().rarity != Rarity::Common).or_else(|| r.cards.iter().position(|c| c.def().kind != Kind::Power && c.def().cost <= 1))
                });
                match pick {
                    Some(i) => {
                        self.take_card(i);
                    }
                    None => self.skip_card(),
                }
                self.take_potion();
                self.leave_reward();
            }
            Screen::Shop => {
                // Spend on the cheapest relic or removal of a Bruise/punch.
                for i in 0..self.shop.as_ref().map_or(0, |s| s.relics.len()) {
                    self.buy_relic(i);
                }
                self.leave_shop();
            }
            Screen::Rest => {
                if self.hp * 10 < self.max_hp * 7 {
                    self.rest_heal();
                } else if let Some(i) = (0..self.deck.len()).find(|i| self.deck[*i].can_upgrade() && self.deck[*i].def().rarity != Rarity::Starter).or_else(|| (0..self.deck.len()).find(|i| self.deck[*i].can_upgrade())) {
                    self.rest_upgrade(i);
                }
                self.leave_rest();
            }
            Screen::Event => {
                let last = self.event.map_or(0, |e| e.options().len() - 1);
                self.event_choose(last);
                self.leave_event();
            }
            Screen::Treasure => self.take_treasure(),
            Screen::ActClear => {
                self.begin_next_act();
            }
            Screen::Won | Screen::Lost => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_are_connected_and_varied() {
        let mut kinds_seen = std::collections::HashSet::new();
        for seed in 0..300u64 {
            let mut rng = Rng::new(seed);
            let m = Map::generate(&mut rng);
            let total = ROW_WIDTHS.iter().sum::<usize>() + 2;
            assert_eq!(m.nodes.len(), total);
            assert_eq!(m.rows[BOSS_ROW].len(), 2);
            let reach = m.reachable();
            for n in &m.nodes {
                assert!(reach[n.id], "seed {seed}: node {} unreachable", n.id);
                assert!(m.reaches_boss(n.id), "seed {seed}: node {} is a dead end", n.id);
                if n.row < BOSS_ROW {
                    assert!(!n.next.is_empty() && n.next.len() <= 2);
                    for t in &n.next {
                        assert_eq!(m.nodes[*t].row, n.row + 1);
                    }
                }
                kinds_seen.insert(n.kind);
            }
            assert!(m.rows[0].iter().all(|id| m.nodes[*id].kind == NodeKind::Battle), "the first row is all battles");
            assert_eq!(m.nodes[m.boss()].kind, NodeKind::Boss);
            for k in [NodeKind::Elite, NodeKind::Shop, NodeKind::Rest, NodeKind::Event, NodeKind::Treasure] {
                assert!(m.nodes.iter().any(|n| n.kind == k), "seed {seed}: no {k:?}");
            }
            assert!(m.nodes.iter().all(|n| (n.kind == NodeKind::Boss) == m.rows[BOSS_ROW].contains(&n.id)));
            assert!(m.rows[BOSS_ROW - 1].iter().all(|id| m.nodes[*id].next == m.rows[BOSS_ROW]));
            let pre = &m.rows[BOSS_ROW - 1];
            assert!(pre.iter().any(|id| m.nodes[*id].kind == NodeKind::Rest));
        }
        assert_eq!(kinds_seen.len(), 7);
    }

    #[test]
    fn maps_are_deterministic() {
        let a = Map::generate(&mut Rng::new(42));
        let b = Map::generate(&mut Rng::new(42));
        let sig = |m: &Map| m.nodes.iter().map(|n| (n.kind, n.next.clone())).collect::<Vec<_>>();
        assert_eq!(sig(&a), sig(&b));
        let c = Map::generate(&mut Rng::new(43));
        assert_ne!(sig(&a), sig(&c));
    }

    #[test]
    fn reward_rarity_weights_hold() {
        let mut rng = Rng::new(7);
        let mut counts = [0u32; 3];
        let n = 20000;
        for _ in 0..n {
            match roll_rarity(rarity_weights(NodeKind::Battle), &mut rng) {
                Rarity::Common => counts[0] += 1,
                Rarity::Uncommon => counts[1] += 1,
                _ => counts[2] += 1,
            }
        }
        let f = |c: u32| c as f32 / n as f32;
        assert!((f(counts[0]) - 0.60).abs() < 0.02, "{counts:?}");
        assert!((f(counts[1]) - 0.33).abs() < 0.02);
        assert!((f(counts[2]) - 0.07).abs() < 0.015);
        // Elites are richer.
        let mut rare = 0;
        for _ in 0..n {
            rare += (roll_rarity(rarity_weights(NodeKind::Elite), &mut rng) == Rarity::Rare) as u32;
        }
        assert!(f(rare) > 0.12);
    }

    #[test]
    fn card_offers_are_distinct_and_valid() {
        let mut rng = Rng::new(5);
        for _ in 0..200 {
            let offer = roll_cards(3, NodeKind::Battle, &mut rng);
            assert_eq!(offer.len(), 3);
            assert!(offer[0].id != offer[1].id && offer[1].id != offer[2].id && offer[0].id != offer[2].id);
            assert!(offer.iter().all(|c| !c.up && matches!(c.def().rarity, Rarity::Common | Rarity::Uncommon | Rarity::Rare)));
        }
    }

    #[test]
    fn shop_prices_scale_with_rarity() {
        let mut rng = Rng::new(1);
        let price = |k: &str, rng: &mut Rng| card_price(Card::new(card_id(k)), rng);
        for _ in 0..50 {
            let (c, u, r) = (price("cap_throw", &mut rng), price("twirl", &mut rng), price("mega_quake", &mut rng));
            assert!((40..=55).contains(&c), "{c}");
            assert!((67..=91).contains(&u), "{u}");
            assert!((135..=181).contains(&r), "{r}");
            assert!(c < u && u < r);
        }
        assert_eq!(remove_price(0), 75);
        assert_eq!(remove_price(2), 125);
    }

    #[test]
    fn shop_buying_rules() {
        let mut run = Run::new(3, Hero::Mario);
        run.pos = Some(0);
        run.screen = Screen::Map;
        run.shop = Some(run.stock_shop());
        run.screen = Screen::Shop;
        let shop = run.shop.clone().unwrap();
        assert_eq!(shop.cards.len(), 5);
        assert!(!shop.relics.is_empty());
        run.coins = 0;
        assert!(!run.buy_card(0), "cannot afford");
        run.coins = 1000;
        let deck = run.deck.len();
        assert!(run.buy_card(0));
        assert!(!run.buy_card(0), "already sold");
        assert_eq!(run.deck.len(), deck + 1);
        assert_eq!(run.coins, 1000 - shop.cards[0].1);
        assert!(run.buy_relic(0));
        assert!(run.has(shop.relics[0].0));
        // Removal: once per visit, costs 75.
        let before = run.coins;
        assert!(run.remove_card(0));
        assert_eq!(run.coins, before - 75);
        assert!(!run.remove_card(0));
        // Potion slots fill up.
        run.potions = [Some(Potion::Tonic); 3];
        assert!(!run.buy_potion(0), "no room");
    }

    #[test]
    fn rest_site_heals_or_upgrades_once() {
        let mut run = Run::new(3, Hero::Mario);
        run.screen = Screen::Rest;
        run.hp = 10;
        assert!(run.rest_heal());
        assert_eq!(run.hp, 10 + (72.0f32 * 0.3).round() as i32);
        assert!(!run.rest_heal() && !run.rest_upgrade(0), "one action per campfire");
        run.rested = false;
        assert!(run.rest_upgrade(0));
        assert!(run.deck[0].up);
        run.rested = false;
        assert!(!run.rest_upgrade(0), "already upgraded");
    }

    #[test]
    fn every_event_option_resolves() {
        for ev in EVENTS {
            assert!(ev.options().len() >= 2);
            for i in 0..ev.options().len() {
                let mut run = Run::new(9, Hero::Link);
                run.coins = 100;
                run.hp = 40;
                run.event = Some(ev);
                run.screen = Screen::Event;
                let deck = run.deck.len();
                assert!(run.event_choose(i), "{ev:?} option {i}");
                assert!(run.event_result.is_some());
                assert!(!run.event_choose(i), "only one choice per event");
                assert!(run.hp >= 1 && run.deck.len() >= deck);
                run.pos = Some(0);
                run.leave_event();
                assert_eq!(run.screen, Screen::Map);
            }
        }
        // A fountain needs the coins.
        let mut run = Run::new(1, Hero::Link);
        run.coins = 5;
        run.event = Some(EventId::StarFountain);
        assert!(!run.event_enabled(0) && run.event_enabled(1));
        let count = EVENTS.len();
        assert!((3..=5).contains(&count));
    }

    #[test]
    fn lanes_preview_different_goals_and_bonus_is_paid_once() {
        for seed in 0..16 {
            let mut run = Run::new(seed, Hero::Mario);
            let lanes = run.available();
            let a = run.arena(lanes[0]);
            let b = run.arena(lanes[1]);
            assert_ne!(a, b);
            let garden = if a == Arena::Garden { lanes[0] } else { lanes[1] };
            run.enter_node(garden).unwrap();
            assert_eq!(run.arena(run.pos.unwrap()), Arena::Garden);
            let c = run.combat.as_mut().unwrap();
            c.hand[0].card = Card::new(card_id("hop"));
            c.hand[1].card = Card::new(card_id("dive"));
            c.play(0, Some(0)).unwrap();
            c.play(0, Some(0)).unwrap();
            assert_eq!(c.best_chain, 1);
            c.bot_fight(60);
            assert_eq!(c.outcome, Outcome::Won);
            let mut missed = run.clone();
            missed.combat.as_mut().unwrap().best_chain = 0;
            missed.finish_combat();
            run.finish_combat();
            let normal = missed.reward.unwrap();
            let reward = run.reward.as_ref().unwrap();
            assert!(reward.arena_bonus && !normal.arena_bonus);
            assert_eq!(reward.gold, normal.gold + ARENA_BONUS);
            assert_eq!(reward.cards, normal.cards);
            let total = run.coins + reward.gold;
            run.take_gold();
            run.leave_reward();
            assert_eq!(run.coins, total);
            assert_eq!(run.screen, Screen::Map);
        }
    }

    #[test]
    fn arena_records_survive_turn_end_without_combining_turns() {
        let mut run = Run::new(6, Hero::Mario);
        run.start_combat(&[EnemyKind::Slab]);
        let c = run.combat.as_mut().unwrap();
        for n in [2, 3, 4] {
            for i in 0..n {
                c.hand[0].card = Card::new(card_id(if i < 2 { "crouch" } else { "punch" }));
                c.play(0, Some(0)).unwrap();
            }
            c.end_turn();
            assert_eq!(c.peak_shell, 10);
            assert_eq!(c.most_cards_in_turn, n);
            assert!((Arena::Pines.goal().met)(c));
            assert_eq!((Arena::Festival.goal().met)(c), n == 4);
        }
    }

    #[test]
    fn rewards_and_flow_through_a_battle() {
        let mut run = Run::new(21, Hero::Mario);
        let first = run.map.rows[0][0];
        run.enter_node(first).unwrap();
        assert_eq!(run.screen, Screen::Combat);
        assert!(run.enter_node(first).is_err(), "cannot walk during a fight");
        run.combat.as_mut().unwrap().bot_fight(60);
        run.finish_combat();
        assert_eq!(run.screen, Screen::Reward);
        let r = run.reward.clone().unwrap();
        assert_eq!(r.cards.len(), 3);
        let coins = run.coins;
        assert!(run.take_card(1));
        assert!(!run.take_card(0), "pick one of three");
        run.leave_reward();
        assert_eq!(run.screen, Screen::Map);
        assert_eq!(run.coins, coins + r.gold);
        assert_eq!(run.deck.len(), 11);
        assert_eq!(run.cleared, vec![first]);
        assert!(run.available().iter().all(|n| run.map.nodes[first].next.contains(n)));
    }

    #[test]
    fn relic_pickups_apply() {
        let mut run = Run::new(1, Hero::Banjo);
        run.add_relic(Relic::BigMushroom);
        let big = Hero::Banjo.max_hp() + 12;
        assert_eq!((run.max_hp, run.hp), (big, big));
        run.add_relic(Relic::CoinPouch);
        assert_eq!(run.coins, 90);
        run.add_relic(Relic::CoinPouch);
        assert_eq!(run.coins, 90, "relics do not stack");
    }

    #[test]
    fn full_runs_are_deterministic_and_terminate() {
        let run_once = |seed: u64, hero: Hero| {
            let mut run = Run::new(seed, hero);
            let mut steps = 0;
            while !run.ended() && steps < 900 {
                run.bot_act();
                steps += 1;
            }
            assert!(run.ended(), "seed {seed} did not finish");
            (run.screen, run.stats, run.hp, run.coins, run.deck.len(), run.relics.clone(), run.score())
        };
        let mut wins = 0;
        let mut finished_depth = 0;
        for seed in 0..12u64 {
            let hero = Hero::ALL[seed as usize % 4];
            let a = run_once(seed, hero);
            let b = run_once(seed, hero);
            assert_eq!(a, b, "same seed, same run");
            wins += (a.0 == Screen::Won) as u32;
            finished_depth += a.1.nodes_cleared;
        }
        assert!(finished_depth >= 12 * 3, "the bot gets somewhere ({finished_depth})");
        assert!(wins <= 12);
    }

    /// The four heroes stay within a healthy band for the policy bot (a lopsided hero spread was a known problem):
    /// the Act 1 boss falls in a third to two thirds of runs, and the second act is a real step up but winnable.
    #[test]
    fn every_hero_has_a_healthy_bot_win_rate() {
        let n = 600u64;
        let mut rates = [0.0f64; 4];
        let mut act1 = [0u32; 4];
        let mut wins = [0u32; 4];
        for seed in 0..n {
            let h = (seed % 4) as usize;
            let mut run = Run::new(seed, Hero::ALL[h]);
            let mut steps = 0;
            while !run.ended() && steps < 900 {
                run.bot_act();
                steps += 1;
            }
            assert!(run.ended(), "{:?} seed {seed} never ended", Hero::ALL[h]);
            act1[h] += (run.stats.bosses >= 1) as u32;
            wins[h] += run.won() as u32;
        }
        for h in 0..4 {
            rates[h] = act1[h] as f64 / (n / 4) as f64;
        }
        let full: Vec<f64> = (0..4).map(|h| wins[h] as f64 / act1[h].max(1) as f64).collect();
        eprintln!("hero act 1 clear rates: {rates:?}; act 2 wins of those: {full:?}");
        for (h, r) in rates.iter().enumerate() {
            assert!((0.33..=0.67).contains(r), "{:?} clears act 1 {:.0}% (all: {rates:?})", Hero::ALL[h], r * 100.0);
        }
        let total_full = wins.iter().sum::<u32>() as f64 / act1.iter().sum::<u32>().max(1) as f64;
        assert!((0.15..=0.8).contains(&total_full), "act 2 win rate of act 1 clears: {:.0}% ({full:?})", total_full * 100.0);
    }

    /// The autoplayer clears Act 1, walks into the second act and fights its foes.
    #[test]
    fn the_autoplayer_reaches_act_two() {
        let mut reached = 0;
        for seed in 0..40u64 {
            let mut run = Run::new(seed, Hero::ALL[seed as usize % 4]);
            let mut steps = 0;
            let mut fought_act2 = false;
            while !run.ended() && steps < 900 {
                run.bot_act();
                if run.act == 2 && run.combat.as_ref().is_some_and(|c| c.foes.iter().all(|f| f.kind.act() == 2 || f.kind == EnemyKind::Swooper)) {
                    fought_act2 = true;
                }
                steps += 1;
            }
            if run.act == 2 {
                reached += 1;
                assert!(run.stats.bosses >= 1);
                assert!(fought_act2 || run.stats.nodes_cleared <= ROW_WIDTHS.len() as u32 + 1, "seed {seed}: no Act 2 fight");
            }
        }
        assert!(reached >= 10, "the bot reaches Act 2 in {reached}/40 runs");
    }

    /// `cargo test --release deck_run::tests::win_rate_report -- --ignored --nocapture`: the policy bot's results over many seeds.
    #[test]
    #[ignore]
    fn win_rate_report() {
        let n = 1200u64;
        let mut per_hero = [(0u32, 0u32); 4];
        let mut depth = 0u32;
        for seed in 0..n {
            let h = (seed % 4) as usize;
            let mut run = Run::new(seed, Hero::ALL[h]);
            let mut steps = 0;
            while !run.ended() && steps < 900 {
                run.bot_act();
                steps += 1;
            }
            per_hero[h].0 += run.won() as u32;
            per_hero[h].1 += 1;
            depth += run.stats.nodes_cleared;
        }
        let wins: u32 = per_hero.iter().map(|p| p.0).sum();
        println!("star deck bot: {wins}/{n} wins ({:.1}%), avg stops cleared {:.2}", wins as f64 * 100.0 / n as f64, depth as f64 / n as f64);
        for (i, p) in per_hero.iter().enumerate() {
            println!("  hero {i}: {}/{} ({:.1}%)", p.0, p.1, p.0 as f64 * 100.0 / p.1 as f64);
        }
    }

    #[test]
    fn both_new_routes_pay_the_bonus_and_advance_the_run() {
        let mut run = Run::new(42, Hero::Mario);
        for (boss, arena) in [(EnemyKind::HoneyQueen, Arena::Hive), (EnemyKind::StormOwl, Arena::Tempest)] {
            let id = run.map.rows[BOSS_ROW][1];
            assert!(run.enter_node(id).is_err());
            run.pos = Some(run.map.rows[BOSS_ROW - 1][1]);
            assert_eq!(run.arena(id), arena);
            run.enter_node(id).unwrap();
            let c = run.combat.as_mut().unwrap();
            assert_eq!(c.foes[0].kind, boss);
            c.foes[0].hp = 1;
            c.hand = vec![Inst { card: Card::new(card_id("punch")), uid: 77 }];
            c.play(0, None).unwrap();
            run.finish_combat();
            assert_eq!(run.stats.bosses, run.act as u32);
            assert_eq!(run.reward.as_ref().unwrap().gold, (if run.act == 1 { 60 } else { 90 }) + ARENA_BONUS);
            run.leave_reward();
            if run.act == 1 {
                assert!(run.begin_next_act());
            } else {
                assert!(run.won());
            }
        }
    }

    #[test]
    fn boss_victory_ends_the_run_with_a_score() {
        let mut run = Run::new(4, Hero::Mario);
        let boss = run.map.boss();
        run.pos = Some(run.map.rows[BOSS_ROW - 1][0]);
        run.enter_node(boss).unwrap();
        let c = run.combat.as_mut().unwrap();
        c.foes[0].hp = 1;
        c.hand.clear();
        c.hand.push(Inst { card: Card::new(card_id("punch")), uid: 77 });
        c.play(0, Some(0)).unwrap();
        assert_eq!(c.outcome, Outcome::Won);
        run.finish_combat();
        assert_eq!(run.screen, Screen::Reward);
        let r = run.reward.clone().unwrap();
        assert!(r.cards.len() == 3 && r.cards.iter().all(|c| c.def().rarity == Rarity::Rare), "the Act 1 boss offers rares");
        assert!(r.relic.is_some());
        run.leave_reward();
        assert_eq!(run.screen, Screen::ActClear, "the first boss opens the second act");
        assert!(!run.won() && !run.ended());
        assert!(run.score() > 250);
        run.hp = 20;
        assert!(run.begin_next_act());
        assert_eq!((run.act, run.screen, run.pos), (2, Screen::Map, None));
        assert!(run.cleared.is_empty());
        assert_eq!(run.hp, 20 + ((run.max_hp - 20) * 3 + 3) / 4, "most of the missing health back on the climb");
        assert!(!run.begin_next_act(), "only from the act-clear screen");
        // The Act 2 boss ends the run.
        let boss = run.map.boss();
        run.pos = Some(run.map.rows[BOSS_ROW - 1][0]);
        run.enter_node(boss).unwrap();
        let c = run.combat.as_mut().unwrap();
        assert_eq!(c.foes[0].kind, EnemyKind::Bulwark);
        c.foes[0].hp = 1;
        c.foes[0].shell = 0;
        c.hand.clear();
        c.hand.push(Inst { card: Card::new(card_id("punch")), uid: 77 });
        c.play(0, Some(0)).unwrap();
        run.finish_combat();
        let r = run.reward.clone().unwrap();
        assert!(r.cards.is_empty());
        run.leave_reward();
        assert!(run.won());
        assert!(run.score() > 650);
    }

    #[test]
    fn act_two_has_its_own_foes_elites_boss_cards_and_relics() {
        let mut rng = Rng::new(9);
        for row in 0..BOSS_ROW {
            for _ in 0..40 {
                let e = encounter_in(2, NodeKind::Battle, row, &mut rng);
                assert!((1..=3).contains(&e.len()) && e.iter().all(|k| !k.info().elite && !k.info().boss));
                assert!(e.iter().filter(|k| k.act() == 2).count() * 2 >= e.len(), "mostly Act 2 foes: {e:?}");
            }
        }
        for _ in 0..20 {
            let e = encounter_in(2, NodeKind::Elite, 3, &mut rng);
            assert!(e[0].info().elite && e[0].act() == 2);
        }
        assert_eq!(encounter_in(2, NodeKind::Boss, BOSS_ROW, &mut rng), vec![EnemyKind::Bulwark]);
        assert!(ENEMY_KINDS.iter().filter(|k| k.act() == 2 && !k.info().elite && !k.info().boss).count() >= 6);
        // The Act 2 finds are not offered in Act 1, and are in Act 2.
        let act2: Vec<u8> = ACT2_CARDS.iter().map(|k| card_id(k)).collect();
        let (mut seen1, mut seen2) = (false, false);
        for _ in 0..600 {
            seen1 |= roll_cards_in(3, NodeKind::Elite, 1, &mut rng).iter().any(|c| act2.contains(&c.id));
            seen2 |= roll_cards_in(3, NodeKind::Elite, 2, &mut rng).iter().any(|c| act2.contains(&c.id));
        }
        assert!(!seen1 && seen2);
        let mut run = Run::new(5, Hero::Mario);
        for _ in 0..40 {
            if let Some(r) = run.random_relic() {
                assert_eq!(r.act(), 1);
            }
        }
        run.act = 2;
        let mut found = false;
        for _ in 0..200 {
            found |= run.random_relic().is_some_and(|r| r.act() == 2);
        }
        assert!(found, "Act 2 relics turn up in Act 2");
        // Act 2 pays better.
        let mut a = Run::new(8, Hero::Mario);
        let mut b = Run::new(8, Hero::Mario);
        b.act = 2;
        for run in [&mut a, &mut b] {
            let first = run.map.rows[0][0];
            run.enter_node(first).unwrap();
            run.combat.as_mut().unwrap().outcome = Outcome::Won;
            run.finish_combat();
        }
        assert!(b.reward.as_ref().unwrap().gold > a.reward.as_ref().unwrap().gold);
    }

    #[test]
    fn ascension_modifiers_apply() {
        assert!(ASCENSIONS >= 5);
        for l in 0..=ASCENSIONS {
            assert!(!ascension_text(l).is_empty() && !ascension_name(l).is_empty());
        }
        let base = Run::with(3, Hero::Mario, 0);
        let a3 = Run::with(3, Hero::Mario, 3);
        let a5 = Run::with(3, Hero::Mario, 5);
        assert_eq!(a3.deck.len(), base.deck.len() + 1, "A3 adds a Bruise");
        assert!(a3.deck.iter().any(|c| c.def().key == "bruise"));
        assert_eq!(a5.max_hp, base.max_hp - 8);
        assert_eq!(a5.hp, a5.max_hp);
        assert_eq!(Run::with(3, Hero::Mario, 99).ascension, ASCENSIONS);
        // Rest: 30% normally, 20% from A4.
        let mut r = Run::with(3, Hero::Mario, 4);
        r.screen = Screen::Rest;
        r.hp = 10;
        r.rest_heal();
        assert_eq!(r.hp, 10 + (r.max_hp as f32 * 0.2).round() as i32);
        // Combat: A1 foe health, A2 elite Pumped, A6 boss health and Shell.
        let fight = |level: u8, foes: &[EnemyKind]| {
            let mut c = Combat::new(77, Hero::Mario, 60, 60, &Hero::Mario.starter_deck(), &[], [None; POTION_SLOTS], foes);
            apply_ascension(&mut c, level);
            c
        };
        let (c0, c1) = (fight(0, &[EnemyKind::Scuttler]), fight(1, &[EnemyKind::Scuttler]));
        assert_eq!(c1.foes[0].max_hp, c0.foes[0].max_hp * 110 / 100);
        assert_eq!(c1.foes[0].st.get(Status::Pumped), c0.foes[0].st.get(Status::Pumped));
        let (e1, e2) = (fight(1, &[EnemyKind::Grabber]), fight(2, &[EnemyKind::Grabber]));
        assert_eq!(e2.foes[0].st.get(Status::Pumped), e1.foes[0].st.get(Status::Pumped) + 1);
        let (b5, b6) = (fight(5, &[EnemyKind::FuseKing]), fight(6, &[EnemyKind::FuseKing]));
        assert!(b6.foes[0].max_hp > b5.foes[0].max_hp && b6.foes[0].shell >= b5.foes[0].shell + 10);
        // The ladder raises the score.
        let mut s0 = Run::with(3, Hero::Mario, 0);
        let mut s6 = Run::with(3, Hero::Mario, 6);
        s0.stats.nodes_cleared = 10;
        s6.stats.nodes_cleared = 10;
        s6.hp = s0.hp;
        assert!(s6.score() > s0.score());
    }

    #[test]
    fn losing_ends_the_run() {
        let mut run = Run::new(4, Hero::Mario);
        let n = run.map.rows[0][0];
        run.enter_node(n).unwrap();
        run.combat.as_mut().unwrap().hp = 0;
        run.combat.as_mut().unwrap().outcome = Outcome::Lost;
        run.finish_combat();
        assert!(run.lost() && run.ended());
    }

    #[test]
    fn encounters_scale_with_depth() {
        let mut rng = Rng::new(1);
        for _ in 0..100 {
            let e = encounter(NodeKind::Battle, 0, &mut rng);
            assert!((1..=3).contains(&e.len()));
            assert!(e.iter().all(|k| !k.info().elite && !k.info().boss));
        }
        assert!(encounter(NodeKind::Elite, 3, &mut rng)[0].info().elite);
        assert_eq!(encounter(NodeKind::Boss, 6, &mut rng), vec![EnemyKind::FuseKing]);
        let used: std::collections::HashSet<_> = (0..400).flat_map(|i| encounter(NodeKind::Battle, 1 + i % 5, &mut rng)).collect();
        assert!(used.len() >= 10, "ten regular enemy types appear: {}", used.len());
    }
}
