//! Chapter 2: The Clocktower Workshop. E2.1 chessboard, E2.2 valves, E2.3 automaton teeth, E2.4 Morse chime.
use super::{rng::Rng, *};

/// Board is 5x5, index = row * 5 + col. Row 0 is nearest the Curator's (Black) edge, row 4 nearest the Archivist's (White).
pub const BOARD_N: u8 = 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clocktower {
    #[serde(default)]
    pub(crate) seal: Seal,
    // E2.1. White moves are listed on B's chalkboard, legible once A has wiped the window (3 wipes).
    // Turn order per round: B plays white move k, then A plays its mirror image (row -> 4 - row, same col) with the same piece kind.
    pub wipes: u8,
    /// (glyph, from, to) in White squares, 3 rounds.
    pub chess_moves: [(Glyph, u8, u8); 3],
    pub black: [(Glyph, u8); 3],
    pub white: [(Glyph, u8); 3],
    /// Selected square per era.
    pub selected: [Option<u8>; 2],
    /// Half moves completed, 0..=6. Even => White (B) to move.
    pub chess_step: u8,
    pub chess_done: bool,
    // E2.2. Three two-position valves (labelled Triangle / Wave / Spiral) => 8 configs => lit cylinder via `routing`.
    pub valves: [bool; 3],
    /// routing[bits] = cylinder index 0..4 that glows (each cylinder reachable).
    pub routing: [u8; 8],
    pub cylinder_glyph: [Glyph; 4],
    /// Which cylinder matches the maker's crest on A's boiler plate.
    pub crest: u8,
    /// Order of 3 reagents (dispenser index 0..4) printed on each cylinder, only legible while it glows.
    pub recipes: [[u8; 3]; 4],
    pub reagent_glyph: [Glyph; 4],
    pub poured: Vec<u8>,
    pub cog_free: bool,
    // E2.3. Needs cartridge in the oscilloscope and the escape gear free.
    pub scope_on: bool,
    pub jaw_open: bool,
    /// Per beat: (tooth A must press, shown on B's scope; button B must press, shown on the automaton's forehead).
    pub beats: [(u8, u8); 5],
    pub beat: u8,
    /// false: A's half of the beat, true: B's half.
    pub beat_b: bool,
    pub automaton_done: bool,
    // E2.4. A's bell card shows the pattern (true = long); ringing records onto B's seismograph if the fork is fitted.
    pub fork_sent: bool,
    pub fork_fitted: bool,
    pub bell_wound: bool,
    pub pattern: [bool; 5],
    pub rung: Vec<bool>,
    /// Time of the last pull, for the rope animation.
    pub last_ring: Option<(u64, bool)>,
    pub keyed: Vec<bool>,
    pub elevator_open: bool,
    pub levers: [Option<u64>; 2],
    pub done: bool,
}

/// Glyph names of the three valves.
const VALVES: [&str; 3] = ["Triangle", "Wave", "Spiral"];
const TEETH: u8 = 6;
const BUTTONS: u8 = 6;
const CHALK_LEGEND: &str = "Columns a to e. Rows 1 to 5, counted from White's edge: row 1 is nearest 1994.";

/// Name of a square: column letter, then row counted from White's (1994) edge. Identical in both eras.
pub fn square_name(sq: u8) -> String { format!("{}{}", (b'a' + sq % BOARD_N) as char, BOARD_N - sq / BOARD_N) }
/// The square Black must use when White uses `sq`: same column, opposite row.
pub fn mirror(sq: u8) -> u8 { (BOARD_N - 1 - sq / BOARD_N) * BOARD_N + sq % BOARD_N }

fn pull_name(long: bool) -> &'static str { if long { "long" } else { "short" } }
fn pull_glyph(long: bool) -> Glyph { if long { Glyph::Dash } else { Glyph::Dot } }
fn pull_cells(pulls: &[bool]) -> PItem { PItem::Glyphs(pulls.iter().map(|l| GlyphCell::new(pull_glyph(*l), pull_name(*l))).collect()) }
fn text(s: impl Into<String>) -> PItem { PItem::Text(s.into()) }

/// Can this piece make this move across empty squares? `occupied` is checked along the path only.
fn legal(g: Glyph, from: u8, to: u8, occupied: &[u8]) -> bool {
    let n = BOARD_N as i32;
    let (dr, dc) = (to as i32 / n - from as i32 / n, to as i32 % n - from as i32 % n);
    let shape = match g {
        Glyph::Rook => (dr == 0) != (dc == 0),
        Glyph::Bishop => dr != 0 && dr.abs() == dc.abs(),
        Glyph::Knight => return dr.abs() * dc.abs() == 2,
        _ => false,
    };
    let step = dr.signum() * n + dc.signum();
    shape && (1..dr.abs().max(dc.abs())).all(|i| !occupied.contains(&((from as i32 + step * i) as u8)))
}

/// Three White moves by three different pieces. The twelve squares involved (both colours, start and end) are all
/// different, so no order of play can make pieces collide.
fn gen_chess(r: &mut Rng) -> [(Glyph, u8, u8); 3] {
    loop {
        let mut kinds = [Glyph::Rook, Glyph::Bishop, Glyph::Knight];
        r.shuffle(&mut kinds);
        // White starts in its own two rows; nobody ever stands on the middle row, which mirrors onto itself.
        let moves = kinds.map(|g| {
            let all: Vec<(u8, u8)> = (15..25).flat_map(|a| (0..10).chain(15..25).map(move |b| (a, b))).filter(|(a, b)| a != b && legal(g, *a, *b, &[])).collect();
            let (a, b) = r.pick(&all);
            (g, a, b)
        });
        let mut used: Vec<u8> = moves.iter().flat_map(|m| [m.1, m.2, mirror(m.1), mirror(m.2)]).collect();
        used.sort_unstable();
        if used.windows(2).all(|w| w[0] != w[1]) && moves.iter().all(|m| legal(m.0, m.1, m.2, &used)) { return moves; }
    }
}

impl Clocktower {
    pub fn new(seed: u64) -> Self {
        use Glyph::*;
        let mut r = Rng::new(seed);
        let chess_moves = gen_chess(&mut r);
        let mut order = [0, 1, 2];
        r.shuffle(&mut order);
        let white = order.map(|i: usize| (chess_moves[i].0, chess_moves[i].1));

        let mut routing = [0, 1, 2, 3, 0, 1, 2, 3];
        r.shuffle(&mut routing);
        let mut crests: Vec<u8> = (0..4).collect();
        crests.retain(|c| *c != routing[0]);
        let mut makers = [Moth, Crown, Bird, Hourglass, Keyhole, Star];
        r.shuffle(&mut makers);
        let mut recipes = vec![];
        for a in 0..4 { for b in 0..4 { for c in 0..4 { if a != b && b != c && a != c { recipes.push([a, b, c]); } } } }
        r.shuffle(&mut recipes);
        let mut reagent_glyph = [Drop, Sun, Skull, Heart];
        r.shuffle(&mut reagent_glyph);

        // Consecutive numbers always differ, so both displays visibly change every beat.
        let mut beats = [(0u8, 0u8); 5];
        for i in 0..5 {
            loop {
                let b = (r.below(TEETH as usize) as u8, r.below(BUTTONS as usize) as u8);
                if i == 0 || (b.0 != beats[i - 1].0 && b.1 != beats[i - 1].1) { beats[i] = b; break; }
            }
        }
        // A hymn needs both kinds of note.
        let pattern = loop {
            let p: [bool; 5] = std::array::from_fn(|_| r.below(2) == 1);
            if (2..=3).contains(&p.iter().filter(|x| **x).count()) { break p; }
        };

        Self {
            seal: Seal::Idle, wipes: 0, chess_moves, black: white.map(|(g, s)| (g, mirror(s))), white, selected: [None; 2], chess_step: 0, chess_done: false,
            valves: [false; 3], routing, cylinder_glyph: std::array::from_fn(|i| makers[i]), crest: r.pick(&crests),
            recipes: std::array::from_fn(|i| recipes[i]), reagent_glyph, poured: vec![], cog_free: false,
            scope_on: false, jaw_open: false, beats, beat: 0, beat_b: false, automaton_done: false,
            fork_sent: false, fork_fitted: false, bell_wound: false, pattern, rung: vec![], last_ring: None, keyed: vec![],
            elevator_open: false, levers: [None; 2], done: false,
        }
    }

    // ---- derived state, handy for the 3D rooms ----

    /// Index of the cylinder glowing right now. Valve i contributes bit i.
    pub fn lit(&self) -> u8 { self.routing[self.valves.iter().enumerate().map(|(i, v)| (*v as usize) << i).sum::<usize>()] }
    /// Tooth (0-based) currently shown on the 1994 oscilloscope.
    pub fn scope_tooth(&self) -> Option<u8> { (self.scope_on && self.jaw_open && !self.automaton_done && !self.beat_b).then(|| self.beats[self.beat as usize].0) }
    /// Button (0-based) currently shown on the 1924 automaton's forehead.
    pub fn forehead_button(&self) -> Option<u8> { (self.scope_on && self.jaw_open && !self.automaton_done && self.beat_b).then(|| self.beats[self.beat as usize].1) }
    /// The hymn on the seismograph is complete and correct.
    pub fn hymn_ok(&self) -> bool { self.rung == self.pattern }
    /// Whose turn it is on the chessboard.
    pub fn to_move(&self) -> Era { if self.chess_step % 2 == 0 { Era::Archivist } else { Era::Curator } }

    fn pieces(&self, era: Era) -> &[(Glyph, u8); 3] { match era { Era::Curator => &self.black, Era::Archivist => &self.white } }
    fn piece_at(&self, era: Era, sq: u8) -> Option<Glyph> { self.pieces(era).iter().find(|p| p.1 == sq).map(|p| p.0) }
    fn expected_move(&self) -> (Glyph, u8, u8) {
        let (g, a, b) = self.chess_moves[(self.chess_step as usize / 2).min(2)];
        match self.to_move() { Era::Archivist => (g, a, b), Era::Curator => (g, mirror(a), mirror(b)) }
    }

    // ---- actions ----

    pub fn apply(&mut self, a: &Action, c: &mut Ctx) -> bool {
        use Era::*;
        use PropId::*;
        if self.done { return false; }
        if let Action::Button(Blueprint, id) = a {
            if self.seal.press(*id, c) {
                self.elevator_open = true;
                c.say("The lift is open. Kindly pull both levers, one per era.");
            }
            return false;
        }
        let p = match a {
            Action::Click(p) => *p,
            Action::Alt(p @ Valve(_)) => *p, // two positions: backwards is also forwards
            Action::Button(p @ (BoilerPlate | BellCard), 0) => *p,
            _ => return false,
        };
        match (c.era, p) {
            (_, Board(sq)) if sq < BOARD_N * BOARD_N => self.click_board(sq, c),
            (_, ChessReset) => self.reset_chess(c),
            (Curator, Window) => self.wipe(c),
            (Curator, Valve(i)) if i < 3 => self.turn_valve(i, c),
            (Curator, BoilerPlate) => { self.note_crest(c); c.sfx_me(Sfx::PaperSlap); c.toast("Crest copied into your journal."); }
            (Curator, Automaton) => self.open_jaw(c),
            (Curator, Tooth(n)) if n < TEETH => self.press_tooth(n, c),
            (Curator, BellCard) => { self.note_hymn(c); c.sfx_me(Sfx::PaperSlap); c.toast("Hymn copied into your journal."); }
            (Curator, RopeShort) => self.pull(false, c),
            (Curator, RopeLong) => self.pull(true, c),
            (Curator, Tube) => self.post_fork(c),
            (Archivist, Tube) => c.toast("Empty. This end only does deliveries."),
            (Archivist, Dispenser(i)) if i < 4 => self.pour(i, c),
            (Archivist, CalcifiedCog) => self.rinse(c),
            (Archivist, Oscilloscope) => self.fit_cartridge(c),
            (Archivist, SchemBtn(n)) if n < BUTTONS => self.press_button(n, c),
            (Archivist, Seismograph) => self.fit_fork(c),
            (Archivist, TelegraphDot) => self.key(false, c),
            (Archivist, TelegraphDash) => self.key(true, c),
            (Archivist, TelegraphClear) => self.clear_keys(c),
            (_, ExitLever) => return self.pull_lever(c),
            _ => {}
        }
        false
    }

    // E2.1
    fn wipe(&mut self, c: &mut Ctx) {
        if self.wipes >= 3 { c.toast("Any cleaner and it would be a hole."); return; }
        self.wipes += 1;
        c.sfx(Sfx::Wipe);
        match self.wipes {
            1 => c.toast("One layer of soot down. Several reigns to go."),
            2 => c.toast("Daylight is suspected. Once more."),
            _ => {
                c.say("The window is clean. Seventy years later, a chalkboard is grateful.");
                c.note(Era::Curator, "Window inscription", "Black mirrors White: same piece, same column, opposite row. Row 1 answers row 5, 2 answers 4.", vec![]);
                let moves: Vec<String> = self.chess_moves.iter().enumerate().map(|(i, m)| format!("{}. {} {} to {}", i + 1, m.0.name(), square_name(m.1), square_name(m.2))).collect();
                c.note(Era::Archivist, "Chalkboard: White's moves", format!("{}. {CHALK_LEGEND}", moves.join("; ")), self.chess_moves.iter().map(|m| m.0).collect());
                c.toast_in(Era::Archivist, "Light falls on the chalkboard. It can be read.");
            }
        }
    }
    fn click_board(&mut self, sq: u8, c: &mut Ctx) {
        let era = c.era;
        if self.chess_done { c.toast("The game is over. Both sides claim to have been gracious."); return; }
        if self.to_move() != era { c.toast("Not your turn. Your opponent is thinking, or at lunch."); return; }
        if era == Era::Archivist && self.wipes < 3 { c.toast("White's moves are on the chalkboard, under the gloom."); return; }
        if let Some(g) = self.piece_at(era, sq) {
            if self.selected[era.idx()] == Some(sq) { self.selected[era.idx()] = None; c.toast("Piece put down. No harm done."); }
            else { self.selected[era.idx()] = Some(sq); c.toast(format!("{} on {} selected. Where to?", g.name(), square_name(sq))); }
            c.sfx_me(Sfx::UiClick);
            return;
        }
        let Some(from) = self.selected[era.idx()].take() else { c.toast("Select one of your own pieces first."); return; };
        let (kind, a, b) = self.expected_move();
        if (from, sq) != (a, b) {
            c.sfx(Sfx::Sputter);
            c.toast(if era == Era::Archivist { "The board declines. Check the chalkboard." } else { "The board declines. Black must mirror White." });
            return;
        }
        let side = match era { Era::Curator => &mut self.black, Era::Archivist => &mut self.white };
        for p in side.iter_mut() { if p.1 == from { p.1 = sq; } }
        self.chess_step += 1;
        c.sfx(Sfx::ChessMove);
        c.toast(format!("{} to {}. Beautifully done.", kind.name(), square_name(sq)));
        if self.chess_step < 6 {
            c.toast_in(era.other(), if era == Era::Archivist { "White has moved, somewhere in 1994. Your reply?" } else { "Black has replied. White to move." });
            return;
        }
        self.chess_done = true;
        c.solved("E2.1");
        c.give(Era::Curator, Item::TuningFork);
        c.give(Era::Archivist, Item::ScopeCartridge);
        c.say("A draw, after seventy years. The board surrenders its contents.");
    }
    fn reset_chess(&mut self, c: &mut Ctx) {
        if self.chess_done { c.toast("The result stands. The committee was firm."); return; }
        for p in self.white.iter_mut() { if let Some(m) = self.chess_moves.iter().find(|m| m.0 == p.0) { p.1 = m.1; } }
        self.black = self.white.map(|(g, s)| (g, mirror(s)));
        self.selected = [None; 2];
        self.chess_step = 0;
        c.sfx(Sfx::WoodSlide);
        for era in [Era::Curator, Era::Archivist] { c.toast_in(era, "Pieces reset. White moves first."); }
    }

    // E2.2
    fn note_crest(&self, c: &mut Ctx) {
        let g = self.cylinder_glyph[self.crest as usize];
        c.note(Era::Curator, "Boiler plate", format!("The maker's crest: {}.", g.name()), vec![g]);
    }
    fn note_cylinder(&self, c: &mut Ctx) {
        let i = self.lit() as usize;
        let r = self.recipes[i].map(|x| self.reagent_glyph[x as usize]);
        c.note(Era::Archivist, &format!("{} cylinder", self.cylinder_glyph[i].name()), format!("Pour in this order: {}, {}, {}.", r[0].name(), r[1].name(), r[2].name()), r.to_vec());
    }
    fn turn_valve(&mut self, i: u8, c: &mut Ctx) {
        if self.cog_free { c.toast("The pipes have done their bit. Let them rest."); return; }
        self.note_cylinder(c);
        self.valves[i as usize] ^= true;
        self.note_cylinder(c);
        self.note_crest(c);
        c.sfx(Sfx::GearTurn);
        c.sfx_in(Era::Archivist, Sfx::Steam);
        c.toast(format!("{} valve {}. Something gurgles off into the future.", VALVES[i as usize], if self.valves[i as usize] { "open" } else { "shut" }));
        c.toast_in(Era::Archivist, format!("Old pipes knock. The {} cylinder is glowing.", self.cylinder_glyph[self.lit() as usize].name()));
    }
    fn pour(&mut self, i: u8, c: &mut Ctx) {
        if self.cog_free { c.toast("The cog is free. Further chemistry is recreational."); return; }
        self.note_cylinder(c);
        self.poured.push(i);
        c.sfx(Sfx::Pour);
        if self.poured.len() < 3 {
            c.toast(format!("{} poured. {} of 3.", self.reagent_glyph[i as usize].name(), self.poured.len()));
            return;
        }
        let lit = self.lit();
        if lit != self.crest || self.poured != self.recipes[lit as usize] {
            self.poured.clear();
            c.sfx(Sfx::Fizz);
            c.toast("It fizzes, then sulks. Wrong cylinder or wrong order.");
            return;
        }
        self.cog_free = true;
        c.solved("E2.2");
        c.give(Era::Archivist, Item::EscapeGear);
        c.say("Freed in 1994, the cog was never stuck in 1924. Do not dwell on it.");
    }
    fn rinse(&mut self, c: &mut Ctx) {
        if self.cog_free { c.toast("It turns freely. It always has, apparently."); }
        else if self.poured.is_empty() { c.toast("Solid limescale. It wants three reagents, in order."); }
        else { self.poured.clear(); c.sfx(Sfx::Pour); c.toast("Rinsed. We shall say no more about it."); }
    }

    // E2.3
    fn fit_cartridge(&mut self, c: &mut Ctx) {
        if self.scope_on { c.toast("The cartridge is in. Please do not blow on it."); return; }
        if !c.has(Era::Archivist, Item::ScopeCartridge) { c.toast("The cartridge slot is empty, and so is the screen."); return; }
        c.take(Era::Archivist, Item::ScopeCartridge);
        self.scope_on = true;
        c.sfx(Sfx::Clunk);
        c.sfx_me(Sfx::Crt);
        c.toast("Cartridge fitted. The oscilloscope hums to itself.");
        self.note_beat(c);
    }
    fn open_jaw(&mut self, c: &mut Ctx) {
        if self.jaw_open { c.toast(if self.automaton_done { "It smiles. You may wish it hadn't." } else { "Its jaw is open. It is being very brave." }); return; }
        if !self.cog_free { c.sfx_me(Sfx::Clang); c.toast("The jaw is seized. A cog inside has turned to stone."); return; }
        self.jaw_open = true;
        c.sfx(Sfx::Clang);
        c.say("The automaton will see its dentist now. That is you, regrettably.");
        self.note_beat(c);
    }
    fn note_beat(&self, c: &mut Ctx) {
        if let Some(n) = self.scope_tooth() { c.note(Era::Archivist, "Oscilloscope", format!("The scope is asking for tooth {}.", n + 1), vec![]); }
        if let Some(n) = self.forehead_button() { c.note(Era::Curator, "Automaton's forehead", format!("It currently reads: button {}.", n + 1), vec![]); }
    }
    fn press_tooth(&mut self, n: u8, c: &mut Ctx) {
        c.sfx(Sfx::ToothPlink);
        if self.automaton_done { c.toast("Its teeth are in order. Do not floss it."); return; }
        if !self.jaw_open { c.toast("Its jaw is firmly shut, for now."); return; }
        if !self.scope_on { c.toast("It plinks. Nobody in 1994 is measuring this yet."); return; }
        if self.beat_b { c.toast("It has that one. Now read its forehead aloud."); return; }
        if n != self.beats[self.beat as usize].0 { c.toast("Wrong tooth. It is too polite to bite."); return; }
        self.beat_b = true;
        c.toast(format!("Tooth {} rings true. Its forehead lights up.", n + 1));
        c.toast_in(Era::Archivist, "A clean signal. 1924 should have a number for you.");
        self.note_beat(c);
    }
    fn press_button(&mut self, n: u8, c: &mut Ctx) {
        c.sfx_me(Sfx::Switch);
        if self.automaton_done { c.toast("The schematic is satisfied. A rare thing."); return; }
        if !self.scope_on || !self.jaw_open { c.toast("The schematic is dark. Nothing is connected."); return; }
        if !self.beat_b { c.toast("Not yet. The scope is waiting for a tooth."); return; }
        if n != self.beats[self.beat as usize].1 {
            self.beat_b = false;
            c.sfx(Sfx::ToothPlink);
            c.toast("Wrong button. The scope asks for its tooth again.");
            c.toast_in(Era::Curator, "Its forehead goes blank. The same tooth again, please.");
            self.note_beat(c);
            return;
        }
        self.beat_b = false;
        self.beat += 1;
        if self.beat < 5 {
            c.sfx(Sfx::Success);
            for era in [Era::Curator, Era::Archivist] { c.toast_in(era, format!("{} of 5. It is humming.", self.beat)); }
            self.note_beat(c);
            return;
        }
        self.automaton_done = true;
        c.solved("E2.3");
        c.give(Era::Curator, Item::PendulumKey);
        c.say("A perfect smile. It has coughed up a key, which explains a great deal.");
    }

    // E2.4
    fn post_fork(&mut self, c: &mut Ctx) {
        if !c.has(Era::Curator, Item::TuningFork) { c.toast(if self.fork_sent { "Posted. Delivery time: seventy years, or at once." } else { "You have nothing that needs posting." }); return; }
        c.take(Era::Curator, Item::TuningFork);
        self.fork_sent = true;
        c.sfx(Sfx::Tube);
        c.fx.push(Effect::Sent { item: Item::TuningFork });
        c.give(Era::Archivist, Item::TuningFork);
        c.toast("Whoosh. The fork is 1994's problem now.");
        c.toast_in(Era::Archivist, "A tuning fork arrives by tube, seventy years late.");
    }
    fn fit_fork(&mut self, c: &mut Ctx) {
        if self.fork_fitted { c.toast("The needle is listening."); return; }
        if !c.has(Era::Archivist, Item::TuningFork) { c.toast("The needle has nothing to hum along with."); return; }
        c.take(Era::Archivist, Item::TuningFork);
        self.fork_fitted = true;
        c.sfx(Sfx::Clunk);
        c.toast("Fork fitted. The needle can now feel 1924.");
    }
    fn note_hymn(&self, c: &mut Ctx) {
        c.note(Era::Curator, "Bell card", format!("The hymn: {}.", self.pattern.map(pull_name).join(", ")), self.pattern.map(pull_glyph).to_vec());
    }
    fn pull(&mut self, long: bool, c: &mut Ctx) {
        self.last_ring = Some((c.t, long));
        if !self.bell_wound {
            if !c.has(Era::Curator, Item::PendulumKey) { c.sfx_me(Sfx::Thump); c.toast("The bell is unwound. It would need a key."); return; }
            c.take(Era::Curator, Item::PendulumKey);
            self.bell_wound = true;
            c.sfx(Sfx::GearTurn);
            c.toast("Key turned, bell wound. The next pull will ring it.");
            self.note_hymn(c);
            return;
        }
        c.sfx(if long { Sfx::BellLong } else { Sfx::BellShort });
        if !self.fork_fitted { c.toast("Lovely. Nothing in 1994 is recording it, however."); return; }
        if self.hymn_ok() { c.toast("The hymn is complete. That one was for pleasure."); return; }
        self.rung.push(long);
        if self.rung.len() < 5 { c.toast(format!("A {} pull. {} of 5.", pull_name(long), self.rung.len())); return; }
        if self.hymn_ok() {
            c.sfx(Sfx::Success);
            c.say("The correct hymn. The needle has written all of it down.");
            c.note(Era::Archivist, "Seismograph trace", format!("Five pulls: {}.", self.pattern.map(pull_name).join(", ")), self.pattern.map(pull_glyph).to_vec());
            c.toast_in(Era::Archivist, "The trace is complete. Key it into the telegraph.");
        } else {
            self.rung.clear();
            c.sfx(Sfx::Sputter);
            c.toast("Wrong hymn. The congregation has forgiven you. Again.");
            c.toast_in(Era::Archivist, "Wrong hymn. The needle starts a fresh sheet.");
        }
    }
    fn key(&mut self, long: bool, c: &mut Ctx) {
        if self.seal.active() { c.toast("Message received. Balance the lift on the shared blueprint."); return; }
        if self.elevator_open { c.toast("Message received. The lift has already replied."); return; }
        if !self.hymn_ok() { c.sfx_me(Sfx::Switch); c.toast("The line is dead until the seismograph has a full hymn."); return; }
        self.keyed.push(long);
        c.sfx(if long { Sfx::BeepLong } else { Sfx::Beep });
        if self.keyed.len() < 5 { c.toast(format!("{} sent. {} of 5.", if long { "Dash" } else { "Dot" }, self.keyed.len())); return; }
        if self.keyed != self.pattern {
            self.keyed.clear();
            c.sfx(Sfx::ErrorTone);
            c.toast("The telegraph asks you to repeat that, correctly.");
            return;
        }
        c.solved("E2.4");
        self.seal.reveal(c);
        c.say("The lift requests a counterweight. Check the shared blueprint.");
    }
    fn clear_keys(&mut self, c: &mut Ctx) {
        if self.seal.active() || self.elevator_open || self.keyed.is_empty() { c.toast("Nothing to clear. A tidy desk."); return; }
        self.keyed.clear();
        c.sfx_me(Sfx::Switch);
        c.toast("Message withdrawn. Start again from the first.");
    }
    fn pull_lever(&mut self, c: &mut Ctx) -> bool {
        let i = c.era.idx();
        if !self.elevator_open { c.sfx_me(Sfx::Sputter); c.toast("The lift is not taking passengers yet."); return false; }
        if self.levers[i].is_some() { c.toast("Your lever is down. It is waiting for the other one."); return false; }
        self.levers[i] = Some(c.t);
        c.sfx(Sfx::Lever);
        if self.levers.iter().all(Option::is_some) {
            self.done = true;
            c.say("Going up. Please keep all limbs within your own decade.");
            return true;
        }
        c.toast("Down, and it stays down. Take your time.");
        c.toast_in(c.era.other(), "The other lever is down. Yours, whenever convenient.");
        false
    }

    // ---- presentation ----

    pub fn panel(&self, era: Era, id: PropId) -> Option<Panel> {
        use Era::*;
        use PropId::*;
        let (title, items): (String, Vec<PItem>) = match (era, id) {
            (Curator, Window) if self.wipes >= 3 => ("Clean window".into(), vec![
                text("Etched into the glass, formerly beneath the soot:"),
                PItem::Big("BLACK MIRRORS WHITE".into()),
                text("Same piece, same column, opposite row. Row 1 answers row 5, row 2 answers row 4."),
                text("Row 5 is nearest you. You command Black. White has the courtesy to go first."),
            ]),
            (Archivist, Chalkboard) if self.wipes < 3 => ("Dusty chalkboard".into(), vec![
                text("There is writing here, but the light through the window is brown with soot."),
                text("The soot dates from about 1924. Somebody ought to have wiped it off."),
            ]),
            (Archivist, Chalkboard) => {
                let mut v = vec![text("White to move first, in this order. Wait for Black's reply after each.")];
                for (i, m) in self.chess_moves.iter().enumerate() {
                    let mut cell = GlyphCell::new(m.0, format!("{}. {}  {} to {}{}", i + 1, m.0.name(), square_name(m.1), square_name(m.2), if self.chess_step as usize > i * 2 { " (played)" } else { "" }));
                    cell.lit = self.chess_step as usize <= i * 2;
                    v.push(PItem::Glyphs(vec![cell]));
                }
                v.push(text(CHALK_LEGEND));
                ("Chalkboard".into(), v)
            }
            (Curator, BoilerPlate) => {
                let g = self.cylinder_glyph[self.crest as usize];
                ("Boiler plate".into(), vec![
                    PItem::Glyphs(vec![GlyphCell::new(g, g.name())]),
                    text("The maker's crest. \"Accept heat from no other cylinder.\""),
                    PItem::Buttons(vec![PButton::new(0, Some(Glyph::Book), "Copy into journal")]),
                ])
            }
            (Archivist, Cylinder(i)) if i < 4 => {
                let g = self.cylinder_glyph[i as usize];
                let mut v = vec![PItem::Glyphs(vec![GlyphCell::new(g, g.name())])];
                if self.cog_free { v.push(text("Retired, with honours.")); }
                else if self.lit() == i {
                    v.push(text("It glows. The heat brings out a recipe. Pour in this order:"));
                    v.push(PItem::Glyphs(self.recipes[i as usize].iter().zip(["1st", "2nd", "3rd"]).map(|(r, n)| { let g = self.reagent_glyph[*r as usize]; GlyphCell::new(g, format!("{n}: {}", g.name())) }).collect()));
                } else { v.push(text("Stone cold. The small print only shows when the cylinder is hot.")); }
                ("Heating cylinder".into(), v)
            }
            (Curator, Automaton) if self.jaw_open => ("The automaton".into(), if self.automaton_done {
                vec![text("It smiles, serenely. The forehead reads \"THANK YOU\".")]
            } else if let Some(n) = self.forehead_button() {
                vec![text("Its forehead lights up:"), PItem::Big(format!("BUTTON {}", n + 1)), text("There are no buttons in 1924. Somebody else may have one.")]
            } else {
                vec![PItem::Big("- - -".into()), text(format!("Its forehead is blank. Its teeth are numbered 1 to {TEETH}. It awaits the right one.")), text("The teeth are wired to something that has not been invented yet.")]
            }),
            (Archivist, Oscilloscope) if self.scope_on => ("Oscilloscope".into(), if self.automaton_done {
                vec![PItem::Big("ALL TEETH OK".into()), text("The trace is smiling, which is not a standard waveform.")]
            } else if let Some(n) = self.scope_tooth() {
                vec![PItem::Big(format!("TOOTH {}", n + 1)), PItem::Graph((0..24).map(|x| if x % 4 == 0 { 25 + (n * 12) } else { 12 }).collect()), text(format!("Beat {} of 5. You have no teeth here, apart from your own.", self.beat + 1))]
            } else if self.jaw_open {
                vec![PItem::Big("SIGNAL OK".into()), text(format!("Beat {} of 5. The schematic wants a button. The scope cannot say which.", self.beat + 1))]
            } else {
                vec![PItem::Big("NO SIGNAL".into()), text("Channel 1: \"DENTAL, 1924\". Nobody has opened wide yet.")]
            }),
            (Curator, BellCard) => ("Bell card".into(), vec![
                text("Hymn for one bell. Pull the ropes in this order:"),
                pull_cells(&self.pattern),
                text(if self.bell_wound { "Dash: long rope. Dot: short rope." } else { "Dash: long rope. Dot: short rope. The bell must be wound with its key first." }),
                PItem::Buttons(vec![PButton::new(0, Some(Glyph::Book), "Copy into journal")]),
            ]),
            (Archivist, Seismograph) if self.fork_fitted => {
                let mut v = vec![PItem::Graph(self.trace())];
                if self.rung.is_empty() { v.push(text("A flat line. The needle is waiting for 1924 to make a noise.")); }
                else {
                    v.push(pull_cells(&self.rung));
                    v.push(text(if self.hymn_ok() { "Trace complete. Tall and wide is a dash, small and thin is a dot. Key it in.".into() } else { format!("{} of 5 pulls recorded.", self.rung.len()) }));
                }
                ("Seismograph".into(), v)
            }
            _ => return None,
        };
        Some(Panel { title, items })
    }

    /// Seismograph trace: long pulls are tall and wide, short ones low and thin. Always 45 bars.
    pub fn trace(&self) -> Vec<u8> {
        (0..5).flat_map(|i| match self.rung.get(i) {
            Some(true) => [4, 70, 90, 100, 100, 100, 90, 70, 4],
            Some(false) => [4, 4, 4, 30, 45, 30, 4, 4, 4],
            None => [4; 9],
        }).collect()
    }

    pub fn label(&self, era: Era, id: PropId) -> String {
        use Era::*;
        use PropId::*;
        match (era, id) {
            (_, Board(sq)) if sq < BOARD_N * BOARD_N => {
                let colour = if era == Curator { "Black" } else { "White" };
                match self.piece_at(era, sq) {
                    Some(g) => format!("{}: {colour} {}{}", square_name(sq), g.name(), if self.selected[era.idx()] == Some(sq) { " (selected)" } else { "" }),
                    None => square_name(sq),
                }
            }
            (_, ChessReset) => "Reset the chess pieces".into(),
            (_, Tube) => if era == Curator { "Pneumatic tube, outgoing".into() } else { "Pneumatic tube, arrivals".into() },
            (_, ExitLever) => match (self.levers[era.idx()].is_some(), self.elevator_open) { (true, _) => "Lift lever (down)".into(), (_, true) => "Lift lever (ready)".into(), _ => "Lift lever (locked)".into() },
            (Curator, Window) => match self.wipes { 0 => "Filthy window".into(), 1 | 2 => format!("Window (wiped {} of 3)", self.wipes), _ => "Clean window: Black mirrors White".into() },
            (Curator, Valve(i)) if i < 3 => format!("{} valve ({})", VALVES[i as usize], if self.valves[i as usize] { "open" } else { "shut" }),
            (Curator, BoilerPlate) => "Boiler maker's plate".into(),
            (Curator, Automaton) => if self.jaw_open { "Automaton (jaw open)".into() } else { "Automaton (jaw shut)".into() },
            (Curator, Tooth(n)) => format!("Tooth {}", n.saturating_add(1)),
            (Curator, BellCard) => "Bell-ringer's card".into(),
            (Curator, RopeShort) => if self.bell_wound { "Short rope (dot)".into() } else { "Short rope (bell unwound)".into() },
            (Curator, RopeLong) => if self.bell_wound { "Long rope (dash)".into() } else { "Long rope (bell unwound)".into() },
            (Archivist, Chalkboard) => if self.wipes < 3 { "Dusty chalkboard".into() } else { "Chalkboard: White's moves".into() },
            (Archivist, Cylinder(i)) if i < 4 => format!("{} cylinder ({})", self.cylinder_glyph[i as usize].name(), if self.cog_free { "retired" } else if self.lit() == i { "glowing" } else { "cold" }),
            (Archivist, Dispenser(i)) if i < 4 => format!("{} reagent", self.reagent_glyph[i as usize].name()),
            (Archivist, CalcifiedCog) => if self.cog_free { "Master cog (free)".into() } else if self.poured.is_empty() { "Calcified cog".into() } else { format!("Calcified cog ({} of 3 poured, click to rinse)", self.poured.len()) },
            (Archivist, Oscilloscope) => if self.scope_on { "Oscilloscope".into() } else { "Oscilloscope (no cartridge)".into() },
            (Archivist, SchemBtn(n)) => format!("Schematic button {}", n.saturating_add(1)),
            (Archivist, Seismograph) => if self.fork_fitted { "Seismograph".into() } else { "Seismograph (needs something that hums)".into() },
            (Archivist, TelegraphDot) => "Telegraph: dot".into(),
            (Archivist, TelegraphDash) => "Telegraph: dash".into(),
            (Archivist, TelegraphClear) => "Telegraph: start over".into(),
            _ => String::new(),
        }
    }

    pub fn active(&self, era: Era, id: PropId) -> bool {
        use Era::*;
        use PropId::*;
        if self.seal.active() { return id == Blueprint; }
        let dentistry = self.scope_on && self.jaw_open && !self.automaton_done;
        match (era, id) {
            (_, Board(sq)) => !self.chess_done && self.wipes >= 3 && self.to_move() == era && self.piece_at(era, sq).is_some(),
            (Curator, Window) => self.wipes < 3 || (!self.chess_done && self.to_move() == era),
            (Archivist, Chalkboard) => self.wipes >= 3 && !self.chess_done && self.to_move() == era,
            (Curator, Valve(i)) => i < 3 && !self.cog_free,
            (Curator, BoilerPlate) => !self.cog_free,
            (Archivist, Cylinder(i)) => !self.cog_free && self.lit() == i,
            (Archivist, Dispenser(i)) => i < 4 && !self.cog_free,
            (Archivist, CalcifiedCog) => !self.cog_free && !self.poured.is_empty(),
            (Archivist, Oscilloscope) => self.chess_done && !self.scope_on || self.scope_tooth().is_some(),
            (Curator, Automaton) => self.cog_free && !self.jaw_open || self.forehead_button().is_some(),
            (Curator, Tooth(n)) => n < TEETH && dentistry && !self.beat_b,
            (Archivist, SchemBtn(n)) => n < BUTTONS && dentistry && self.beat_b,
            (Curator, Tube) => self.chess_done && !self.fork_sent,
            (Archivist, Seismograph) => self.fork_sent && !self.elevator_open && (!self.fork_fitted || !self.rung.is_empty()),
            (Curator, BellCard) => self.bell_wound && !self.hymn_ok(),
            (Curator, RopeShort | RopeLong) => self.automaton_done && !self.hymn_ok() && (!self.bell_wound || self.fork_fitted),
            (Archivist, TelegraphDot | TelegraphDash) => self.hymn_ok() && !self.elevator_open,
            (Archivist, TelegraphClear) => !self.elevator_open && !self.keyed.is_empty(),
            (_, ExitLever) => self.elevator_open && self.levers[era.idx()].is_none(),
            _ => false,
        }
    }

    pub fn objective(&self, era: Era) -> String {
        if self.seal.active() { return self.seal.objective(era); }
        if self.elevator_open {
            return if self.levers[era.idx()].is_none() { "The lift is open. Pull your lever; it will stay down.".into() } else { "Your lever is down. Wait for your colleague to pull theirs.".into() };
        }
        let mut v: Vec<&str> = vec![];
        if era == Era::Curator {
            if self.wipes < 3 { v.push("That window is filthy. Someone in 1994 may be short of light."); }
            else if !self.chess_done { v.push(if self.to_move() == era { "Your move. Ask what White just played, then mirror it." } else { "White moves first, in 1994. The window explains your part." }); }
            if !self.cog_free { v.push("Turn the valves until 1994 sees your boiler crest glowing."); }
            if self.chess_done && !self.fork_sent { v.push("The tuning fork belongs in 1994. The tube is right there."); }
            if self.cog_free && !self.jaw_open { v.push("The automaton's jaw is no longer seized. Open it."); }
            else if self.jaw_open && !self.automaton_done { v.push(if !self.scope_on { "The automaton is ready, but 1994 needs its oscilloscope running." } else if self.beat_b { "Read the automaton's forehead to your colleague." } else { "Ask 1994 which tooth to press." }); }
            if self.automaton_done {
                v.push(if !self.bell_wound { "Wind the bell: pull either rope while holding the key." } else if self.hymn_ok() { "The hymn is rung. 1994 has some typing to do." } else if !self.fork_fitted { "The bell is wound. 1994 needs the tuning fork in place to hear it." } else { "Ring the hymn on the bell card: five pulls." });
            }
        } else {
            if self.wipes < 3 { v.push("The chalkboard is unreadable. Perhaps 1924 owns a cloth."); }
            else if !self.chess_done { v.push(if self.to_move() == era { "Play White's next move from the chalkboard." } else { "Tell 1924 what you moved, and where." }); }
            if !self.cog_free { v.push("Ask for the maker's crest. When that cylinder glows, pour its recipe."); }
            if self.chess_done && !self.scope_on { v.push("You have a cartridge. The oscilloscope has a slot."); }
            else if self.scope_on && !self.automaton_done { v.push(if !self.jaw_open { "The scope waits for a patient in 1924." } else if self.beat_b { "Ask 1924 which button to press on the schematic." } else { "Read the oscilloscope's tooth number to 1924." }); }
            if self.fork_sent && !self.fork_fitted { v.push("The seismograph would like something that hums."); }
            if self.automaton_done && self.fork_fitted { v.push(if self.hymn_ok() { "Key the seismograph's trace into the telegraph." } else { "Watch the seismograph while 1924 rings the bell." }); }
            if v.is_empty() { v.push("Await a delivery from 1924. The tube is reliable, if slow."); }
        }
        v.truncate(2);
        v.join("\n")
    }

    // ---- solver ----

    fn solve_chess(&self) -> Option<(Era, Action)> {
        if self.chess_done { return None; }
        if self.wipes < 3 { return Some((Era::Curator, Action::Click(PropId::Window))); }
        let era = self.to_move();
        let (_, from, to) = self.expected_move();
        Some((era, Action::Click(PropId::Board(if self.selected[era.idx()] == Some(from) { to } else { from }))))
    }
    fn solve_pipes(&self) -> Option<(Era, Action)> {
        if self.cog_free { return None; }
        if self.lit() != self.crest {
            let bits = self.valves.iter().enumerate().map(|(i, v)| (*v as usize) << i).sum::<usize>();
            let diff = (0..8).filter(|b| self.routing[*b] == self.crest).map(|b| b ^ bits).min_by_key(|d| d.count_ones())?;
            return Some((Era::Curator, Action::Click(PropId::Valve(diff.trailing_zeros() as u8))));
        }
        let recipe = &self.recipes[self.crest as usize];
        Some((Era::Archivist, Action::Click(if recipe.starts_with(&self.poured) { PropId::Dispenser(recipe[self.poured.len()]) } else { PropId::CalcifiedCog })))
    }
    /// The next correct action from any reachable state.
    pub fn solve(&self, _inv: &[Vec<Item>; 2]) -> Option<(Era, Action)> {
        if let Some(step) = self.seal.solve() { return Some(step); }
        use Era::*;
        use PropId::*;
        if self.done { return None; }
        if let Some(s) = self.solve_chess().or_else(|| self.solve_pipes()) { return Some(s); }
        let (era, prop) = if !self.scope_on { (Archivist, Oscilloscope) }
            else if !self.jaw_open { (Curator, Automaton) }
            else if let Some(n) = self.scope_tooth() { (Curator, Tooth(n)) }
            else if let Some(n) = self.forehead_button() { (Archivist, SchemBtn(n)) }
            else if !self.fork_sent { (Curator, Tube) }
            else if !self.fork_fitted { (Archivist, Seismograph) }
            else if !self.bell_wound { (Curator, RopeShort) }
            // A wrong pull cannot be taken back; the sheet clears itself after five.
            else if !self.hymn_ok() { (Curator, if self.pattern[self.rung.len()] { RopeLong } else { RopeShort }) }
            else if !self.elevator_open { (Archivist, if !self.pattern.starts_with(&self.keyed) { TelegraphClear } else if self.pattern[self.keyed.len()] { TelegraphDash } else { TelegraphDot }) }
            else if self.levers[0].is_none() { (Curator, ExitLever) }
            else { (Archivist, ExitLever) };
        Some((era, Action::Click(prop)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::rng::Rng;
    use Era::*;
    use PropId::*;

    fn game(seed: u64) -> Game { let mut g = Game::new(seed); g.chapter = Chapter::Clocktower; g }
    /// Applies an action and checks the text of everything it causes.
    fn act(g: &mut Game, era: Era, action: Action) -> Vec<Effect> {
        let t = g.now + 50;
        let fx = g.apply(&Stamped { t, era, action });
        for e in &fx { if let Effect::Say(s) | Effect::Toast { text: s, .. } = e { assert!(s.chars().count() <= 80, "too long: {s}"); } }
        fx
    }
    fn click(g: &mut Game, era: Era, p: PropId) -> Vec<Effect> { act(g, era, Action::Click(p)) }
    /// Correct steps must be reachable on a highlighted prop, including panel choices.
    fn step(g: &mut Game, (era, a): (Era, Action)) -> Vec<Effect> {
        let p = match a {
            Action::Click(p) => { assert!(g.panel(era, p).is_none(), "{p:?} opens a panel instead"); p }
            Action::Button(Blueprint, id) => {
                assert!(g.panel(era, Blueprint).unwrap().items.iter().any(|row|
                    matches!(row, PItem::Buttons(bs) if bs.iter().any(|b| b.id == id))));
                Blueprint
            }
            _ => panic!("{a:?}"),
        };
        assert!(g.active(era, p) || matches!(p, Board(_)), "{p:?} not active");
        assert!(!g.label(era, p).is_empty());
        for e in [Curator, Archivist] { assert!((1..=2).contains(&g.objective(e).lines().filter(|l| !l.is_empty()).count())); }
        act(g, era, a)
    }
    fn finish(g: &mut Game, limit: usize) -> Vec<Effect> {
        let mut all = vec![];
        for _ in 0..limit {
            if g.chapter != Chapter::Clocktower { return all; }
            let s = g.solve().expect("solver gave up");
            all.extend(step(g, s));
        }
        panic!("not solved within {limit} steps: {:?}", g.tower);
    }
    /// Plays correctly until the condition holds.
    fn until(g: &mut Game, f: impl Fn(&Clocktower) -> bool) { for _ in 0..100 { if f(&g.tower) { return; } let s = g.solve().unwrap(); step(g, s); } panic!("never reached"); }
    fn a_props() -> Vec<PropId> { [Window, BoilerPlate, Automaton, BellCard, RopeShort, RopeLong].into_iter().chain((0..3).map(Valve)).chain((0..6).map(Tooth)).collect() }
    fn b_props() -> Vec<PropId> { [Chalkboard, CalcifiedCog, Oscilloscope, Seismograph, TelegraphDot, TelegraphDash, TelegraphClear].into_iter().chain((0..4).flat_map(|i| [Cylinder(i), Dispenser(i)])).chain((0..6).map(SchemBtn)).collect() }
    fn shared() -> Vec<PropId> { [ChessReset, Tube, ExitLever].into_iter().chain((0..25).map(Board)).collect() }
    fn dump(g: &Game, era: Era, p: PropId) -> String { format!("{:?}", g.panel(era, p)) }

    #[test]
    fn solvable_for_many_seeds() {
        for seed in 0..300 {
            let mut g = game(seed);
            let fx = finish(&mut g, 80);
            let solved: Vec<_> = fx.iter().filter_map(|e| if let Effect::Solved(s) = e { Some(s.as_str()) } else { None }).collect();
            assert_eq!(solved, ["E2.1", "E2.2", "E2.3", "E2.4", "E2.5"]);
            assert!(fx.contains(&Effect::Sent { item: Item::TuningFork }) && fx.contains(&Effect::ChapterDone(Chapter::Clocktower)));
            assert_eq!(g.chapter, Chapter::Observatory);
        }
    }

    #[test]
    fn tracks_in_any_order() {
        for seed in 0..300 {
            let mut g = game(seed);
            while let Some(s) = g.tower.solve_pipes() { step(&mut g, s); }
            assert!(g.tower.cog_free && g.tower.chess_step == 0 && g.inv[1].contains(&Item::EscapeGear));
            click(&mut g, Curator, Automaton);
            assert!(g.tower.jaw_open);
            finish(&mut g, 80);
            // Interleaved, with the fork posted and fitted as early as possible.
            let mut g = game(seed);
            for _ in 0..40 {
                if let Some(s) = g.tower.solve_chess() { step(&mut g, s); }
                if let Some(s) = g.tower.solve_pipes() { step(&mut g, s); }
            }
            click(&mut g, Curator, Tube);
            click(&mut g, Archivist, Seismograph);
            assert!(g.tower.fork_fitted && g.inv.iter().all(|i| !i.contains(&Item::TuningFork)));
            finish(&mut g, 60);
        }
    }

    #[test]
    fn generation_is_fair() {
        for seed in 0..5000 {
            let t = Clocktower::new(seed);
            assert_eq!(t, Clocktower::new(seed));
            let mut sq: Vec<u8> = t.chess_moves.iter().flat_map(|m| [m.1, m.2, mirror(m.1), mirror(m.2)]).collect();
            sq.sort(); sq.dedup();
            assert_eq!(sq.len(), 12);
            assert!(t.chess_moves.iter().all(|m| legal(m.0, m.1, m.2, &sq) && t.white.contains(&(m.0, m.1)) && t.black.contains(&(m.0, mirror(m.1)))));
            assert_ne!(t.lit(), t.crest);
            for i in 0..4 { assert!(t.routing.contains(&i)); for j in 0..i as usize { assert!(t.recipes[i as usize] != t.recipes[j] && t.cylinder_glyph[i as usize] != t.cylinder_glyph[j]); } }
            assert!(t.beats.iter().all(|b| b.0 < TEETH && b.1 < BUTTONS));
        }
        assert!((0..50).any(|s| Clocktower::new(s).chess_moves != Clocktower::new(99).chess_moves));
        assert_eq!((square_name(0), square_name(24), square_name(20)), ("a5".into(), "e1".into(), "a1".into()));
    }

    #[test]
    fn chess_mistakes_recover() {
        for seed in 0..50 {
            let mut g = game(seed);
            let start = (g.tower.white, g.tower.black);
            let (_, from, to) = g.tower.chess_moves[0];
            // Too early for White, and never Black's turn first.
            click(&mut g, Archivist, Board(from));
            click(&mut g, Curator, Board(mirror(from)));
            assert_eq!(g.tower.selected, [None; 2]);
            until(&mut g, |t| t.wipes == 3);
            assert_eq!(g.tower.chess_step, 0);
            // Reselect another piece, then send it to the wrong place.
            click(&mut g, Archivist, Board(from));
            let other = g.tower.chess_moves[1].1;
            click(&mut g, Archivist, Board(other));
            assert_eq!(g.tower.selected[1], Some(other));
            let fx = click(&mut g, Archivist, Board(to));
            assert!(fx.contains(&Effect::Sfx { sfx: Sfx::Sputter, era: None }));
            assert_eq!((g.tower.white, g.tower.black, g.tower.selected[1]), (start.0, start.1, None));
            until(&mut g, |t| t.chess_step == 3);
            click(&mut g, Curator, ChessReset);
            assert_eq!((g.tower.white, g.tower.black, g.tower.chess_step), (start.0, start.1, 0));
            finish(&mut g, 80);
        }
    }

    #[test]
    fn pour_mistakes_recover() {
        for seed in 0..50 {
            let mut g = game(seed);
            // Right recipe for the glowing cylinder, but it is not the crest.
            for r in g.tower.recipes[g.tower.lit() as usize] { click(&mut g, Archivist, Dispenser(r)); }
            assert!(!g.tower.cog_free && g.tower.poured.is_empty());
            while g.tower.lit() != g.tower.crest { let s = g.tower.solve_pipes().unwrap(); step(&mut g, s); }
            // Right cylinder, wrong order.
            let mut r = g.tower.recipes[g.tower.crest as usize];
            r.reverse();
            for r in r { click(&mut g, Archivist, Dispenser(r)); }
            assert!(!g.tower.cog_free && g.tower.poured.is_empty());
            click(&mut g, Archivist, Dispenser(r[0]));
            click(&mut g, Archivist, CalcifiedCog);
            assert!(g.tower.poured.is_empty());
            let before = g.tower.valves[0];
            act(&mut g, Curator, Action::Alt(Valve(0)));
            assert_ne!(g.tower.valves[0], before);
            finish(&mut g, 80);
        }
    }

    #[test]
    fn dentist_mistakes_recover() {
        for seed in 0..50 {
            let mut g = game(seed);
            until(&mut g, |t| t.beat == 2);
            let (tooth, button) = g.tower.beats[2];
            assert!(dump(&g, Archivist, Oscilloscope).contains(&format!("TOOTH {}", tooth + 1)));
            click(&mut g, Curator, Tooth((tooth + 1) % 6));
            assert!((g.tower.beat, g.tower.beat_b) == (2, false));
            click(&mut g, Curator, Tooth(tooth));
            assert!(g.tower.beat_b && dump(&g, Curator, Automaton).contains(&format!("BUTTON {}", button + 1)));
            click(&mut g, Archivist, SchemBtn((button + 1) % 6));
            assert!((g.tower.beat, g.tower.beat_b) == (2, false));
            finish(&mut g, 60);
        }
    }

    #[test]
    fn hymn_and_telegraph_mistakes_recover() {
        for seed in 0..50 {
            let mut g = game(seed);
            until(&mut g, |t| t.automaton_done);
            click(&mut g, Curator, RopeLong);
            assert!(g.tower.bell_wound && g.tower.rung.is_empty() && !g.inv[0].contains(&Item::PendulumKey));
            click(&mut g, Curator, RopeLong);
            assert!(g.tower.rung.is_empty(), "nothing records without the fork");
            assert_eq!(g.tower.last_ring, Some((g.now, true)));
            until(&mut g, |t| t.fork_fitted);
            click(&mut g, Archivist, TelegraphDash);
            assert!(g.tower.keyed.is_empty());
            for l in g.tower.pattern { click(&mut g, Curator, if l { RopeShort } else { RopeLong }); assert_eq!(g.tower.last_ring, Some((g.now, !l))); }
            assert!(g.tower.rung.is_empty());
            until(&mut g, |t| t.hymn_ok());
            let trace = g.tower.trace();
            for (i, l) in g.tower.pattern.iter().enumerate() { assert_eq!(trace[i * 9..i * 9 + 9].iter().any(|h| *h == 100), *l); }
            for l in g.tower.pattern { click(&mut g, Archivist, if l { TelegraphDot } else { TelegraphDash }); }
            assert!(g.tower.keyed.is_empty() && !g.tower.elevator_open);
            let wrong = if g.tower.pattern[0] { TelegraphDot } else { TelegraphDash };
            click(&mut g, Archivist, wrong);
            click(&mut g, Archivist, TelegraphClear);
            assert!(g.tower.keyed.is_empty());
            until(&mut g, |t| t.elevator_open);
            // No time window on the levers, in either order.
            click(&mut g, Archivist, ExitLever);
            g.now += 3_600_000;
            click(&mut g, Archivist, ExitLever);
            assert_eq!(g.chapter, Chapter::Clocktower);
            click(&mut g, Curator, ExitLever);
            assert_eq!(g.chapter, Chapter::Observatory);
        }
    }

    #[test]
    fn wrong_era_does_nothing() {
        for seed in 0..20 {
            let mut g = game(seed);
            while g.chapter == Chapter::Clocktower {
                for (era, props) in [(Archivist, a_props()), (Curator, b_props())] {
                    for p in props {
                        assert!(g.panel(era, p).is_none() && !g.active(era, p) && g.label(era, p).is_empty());
                        for a in [Action::Click(p), Action::Alt(p), Action::Button(p, 0)] {
                            let mut h = g.clone();
                            assert!(act(&mut h, era, a).is_empty());
                            assert_eq!((&h.tower, &h.inv, &h.journal), (&g.tower, &g.inv, &g.journal));
                        }
                    }
                }
                let s = g.solve().unwrap();
                step(&mut g, s);
            }
        }
    }

    /// What one era shows must not depend on secrets only the other era may supply.
    #[test]
    fn no_leaks() {
        fn view(g: &Game, era: Era) -> Vec<String> {
            let mut v: Vec<String> = a_props().into_iter().chain(b_props()).chain(shared()).map(|p| format!("{:?}|{}|{}", g.panel(era, p), g.label(era, p), g.active(era, p))).collect();
            v.push(g.objective(era));
            v
        }
        for seed in 0..40 {
            let mut g = game(seed);
            while g.chapter == Chapter::Clocktower {
                let base = [view(&g, Curator), view(&g, Archivist)];
                let vary = |f: &dyn Fn(&mut Clocktower), blind: Era| { let mut h = g.clone(); f(&mut h.tower); assert_eq!(view(&h, blind), base[blind.idx()], "leak to {blind:?}"); };
                vary(&|t| { for m in &mut t.chess_moves { m.2 = 12; } }, Curator);
                vary(&|t| { for p in &mut t.white { p.1 = 12; } }, Curator);
                vary(&|t| { for p in &mut t.black { p.1 = 12; } }, Archivist);
                if g.tower.wipes < 3 { vary(&|t| { for m in &mut t.chess_moves { m.2 = 12; } }, Archivist); }
                vary(&|t| t.crest = (t.crest + 1) % 4, Archivist);
                vary(&|t| { t.routing.rotate_left(1); t.recipes.rotate_left(1); t.reagent_glyph.rotate_left(1); }, Curator);
                vary(&|t| for b in &mut t.beats { b.0 = (b.0 + 1) % 6; }, Curator);
                vary(&|t| for b in &mut t.beats { b.1 = (b.1 + 1) % 6; }, Archivist);
                if !g.tower.hymn_ok() { vary(&|t| for p in &mut t.pattern { *p = !*p; }, Archivist); }
                let cold = (0..4).find(|i| *i != g.tower.lit()).unwrap() as usize;
                vary(&|t| t.recipes[cold].reverse(), Archivist);
                let s = g.solve().unwrap();
                for e in step(&mut g, s) {
                    if let Effect::Toast { era: Curator, text } = &e { assert!(!text.contains("White to ")); }
                }
            }
        }
    }

    #[test]
    fn clues_reach_the_right_journal() {
        let mut g = game(7);
        until(&mut g, |t| t.hymn_ok());
        let titles = |g: &Game, e: Era| g.journal[e.idx()].iter().map(|j| j.title.clone()).collect::<Vec<_>>();
        let (a, b) = (titles(&g, Curator), titles(&g, Archivist));
        for t in ["Window inscription", "Boiler plate", "Automaton's forehead", "Bell card"] { assert!(a.contains(&t.to_string()) && !b.contains(&t.to_string()), "{t}"); }
        for t in ["Chalkboard: White's moves", "Oscilloscope", "Seismograph trace"] { assert!(b.contains(&t.to_string()) && !a.contains(&t.to_string()), "{t}"); }
        assert!(b.iter().any(|t| t.ends_with("cylinder")));
        let mut g = game(7);
        act(&mut g, Curator, Action::Button(BoilerPlate, 0));
        act(&mut g, Curator, Action::Button(BellCard, 0));
        assert_eq!(g.journal[0].len(), 2);
    }

    #[test]
    fn random_actions_never_break_it() {
        let mut deepest = 0;
        for seed in 0..30 {
            let mut g = game(seed);
            let mut r = Rng::new(seed);
            let mut pool: Vec<PropId> = a_props().into_iter().chain(b_props()).chain(shared()).collect();
            pool.extend([Board(25), Board(255), Valve(3), Valve(255), Tooth(255), SchemBtn(255), Dispenser(4), Cylinder(200), Portrait, Phone]);
            // Even seeds are pure noise; odd ones get occasional correct steps so late states are fuzzed too.
            for i in 0..4000 {
                if g.chapter != Chapter::Clocktower { break; }
                let p = r.pick(&pool);
                let mut era = r.pick(&[Curator, Archivist]);
                let mut a = match r.below(12) { 0 => Action::Alt(p), 1 => Action::Button(p, r.below(4) as u8), 2 => Action::Text(p, "42".into()), 3 => Action::Tick, _ => Action::Click(p) };
                if seed % 2 == 1 && r.below(3) == 0 { (era, a) = g.solve().unwrap(); }
                act(&mut g, era, a);
                for e in [Curator, Archivist] { for p in &pool { g.panel(e, *p); g.label(e, *p); g.active(e, *p); } g.objective(e); }
                assert!(g.tower.poured.len() < 4 && g.tower.rung.len() <= 5 && g.tower.keyed.len() <= 5);
                if g.chapter == Chapter::Clocktower && i % 40 == 0 { let mut h = g.clone(); finish(&mut h, 90); }
            }
            deepest += (g.chapter == Chapter::Observatory) as u32;
            if g.chapter == Chapter::Clocktower { finish(&mut g, 90); }
        }
        assert!(deepest >= 10, "the fuzz should reach the end sometimes: {deepest}");
    }
}
