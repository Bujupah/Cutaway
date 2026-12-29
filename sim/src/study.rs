//! Chapter 1: The Study. E1.1 ticket, E1.2 chimney, E1.3 mirror & crow, E1.4 clockwork sync.
use super::{rng::Rng, *};

/// Button id of "clear" on the wall clock (0..=5 are the symbols of `Study::dial`).
pub const CLOCK_CLEAR: u8 = 6;
/// Button id of "set" on the grandfather clock (0..=3 are -1h, +1h, -15m, +15m).
pub const HANDS_SET: u8 = 4;
/// Code alphabet: no vowels (no accidental words) and nothing that can be mistaken for something else (0/O, 1/I/L, 2/Z, 5/S, 8/B).
const CODE_CHARS: &[char] = &['C', 'D', 'F', 'H', 'J', 'K', 'M', 'N', 'P', 'R', 'T', 'V', 'W', 'X', 'Y', '3', '4', '6', '7', '9'];
const SHAPES: [Glyph; 8] = [Glyph::Circle, Glyph::Triangle, Glyph::Square, Glyph::Spiral, Glyph::Wave, Glyph::Star, Glyph::Diamond, Glyph::Cross];
const RELAXED_MS: u64 = 60_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Study {
    #[serde(default)]
    pub(crate) seal: Seal,
    // E1.1 The Split Train Ticket. A's half: 4 symbols, each with a distinct notch count 1..=4, in scrambled order.
    // B's half: the notch counts in punching order. Code = symbols sorted into B's order.
    pub ticket: [(Glyph, u8); 4],
    pub punch_order: [u8; 4],
    /// The 6 symbol buttons on the wall clock (4 real + 2 decoys).
    pub dial: [Glyph; 6],
    pub portrait_open: bool,
    /// 0..=3 tugs; 3 = ticket half is out of the jammed reader.
    pub reader_tugs: u8,
    pub clock_entry: Vec<Glyph>,
    pub wall_clock_open: bool,
    // E1.2 The Sooted Chimney. Each breaker row has a shape and must be set to an arrow direction 0=left 1=up 2=right.
    pub furnace_lit: bool,
    /// 0..=3 pumps; each reveals one soot mark on the 1994 flue, in `flue_order`.
    pub bellows: u8,
    pub breaker_glyph: [Glyph; 3],
    pub breaker_target: [u8; 3],
    /// Breaker row whose mark appears with pump 1, 2, 3.
    pub flue_order: [u8; 3],
    pub breakers: [u8; 3],
    pub power: bool,
    pub cog_taken: bool,
    // E1.3 The Mirror & The Crow. `code` = 6 chars; crow shows one half, mirror the other (mirrored/reversed text).
    pub code: String,
    /// true: mirror half comes first.
    pub mirror_first: bool,
    pub printer_read: bool,
    pub crow_open: bool,
    pub mirror_turned: bool,
    pub terminal_ok: bool,
    // E1.4 Clockwork Sync.
    /// Target on B's frozen 24h display: hour 13..=23, minute in {0,15,30,45}.
    pub target: (u8, u8),
    /// B has taken note of the frozen wall display.
    pub display_read: bool,
    pub cog_fitted: bool,
    /// Grandfather clock hands: hour 1..=12, minute.
    pub hands: (u8, u8),
    pub clock_ok: bool,
    pub handle_fitted: bool,
    /// Time each exit lever was last pulled (by Era::idx), None = up.
    pub levers: [Option<u64>; 2],
    pub done: bool,
    /// Rejected terminal codes.
    pub terminal_tries: u32,
    /// Counts small jokes, so consecutive lines differ.
    pub quips: u32,
}

fn dir_name(d: u8) -> &'static str { match d { 0 => "left", 1 => "up", _ => "right" } }
/// `Glyph::Arrow` points up at rotation 0.
fn dir_rot(d: u8) -> f32 { d as f32 * 90.0 - 90.0 }
fn dots(n: u8) -> String { "•".repeat(n as usize) }
fn notches(n: u8) -> String { if n == 1 { "1 notch".into() } else { format!("{n} notches") } }
fn text(s: impl Into<String>) -> PItem { PItem::Text(s.into()) }
fn panel(title: &str, items: Vec<PItem>) -> Option<Panel> { Some(Panel { title: title.into(), items }) }

impl Study {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng::new(seed);
        let mut shapes = SHAPES;
        r.shuffle(&mut shapes);
        let mut dial: [Glyph; 6] = std::array::from_fn(|i| shapes[i]);
        r.shuffle(&mut dial);
        let mut counts = [1, 2, 3, 4];
        r.shuffle(&mut counts);
        let ticket: [(Glyph, u8); 4] = std::array::from_fn(|i| (shapes[i], counts[i]));
        // Neither half may give the answer away: not plain ascending, not the left half read left to right.
        let mut punch_order = [1, 2, 3, 4];
        while punch_order == [1, 2, 3, 4] || punch_order == counts { r.shuffle(&mut punch_order); }

        r.shuffle(&mut shapes);
        let breaker_glyph = std::array::from_fn(|i| shapes[i]);
        // At least two different directions, so never the resting position (all up).
        let mut breaker_target = [1u8; 3];
        while breaker_target.iter().all(|d| *d == breaker_target[0]) { breaker_target = std::array::from_fn(|_| r.below(3) as u8); }
        let mut flue_order = [0, 1, 2];
        r.shuffle(&mut flue_order);

        // Six distinct characters, so no half is a palindrome and the reflection always matters.
        let mut chars = CODE_CHARS.to_vec();
        r.shuffle(&mut chars);
        let code = chars[..6].iter().collect();
        let mirror_first = r.below(2) == 0;
        let target = (13 + r.below(11) as u8, 15 * r.below(4) as u8);
        Self { seal: Seal::Idle, ticket, punch_order, dial, portrait_open: false, reader_tugs: 0, clock_entry: vec![], wall_clock_open: false,
            furnace_lit: false, bellows: 0, breaker_glyph, breaker_target, flue_order, breakers: [1; 3], power: false, cog_taken: false,
            code, mirror_first, printer_read: false, crow_open: false, mirror_turned: false, terminal_ok: false,
            target, display_read: false, cog_fitted: false, hands: (12, 0), clock_ok: false, handle_fitted: false, levers: [None; 2], done: false,
            terminal_tries: 0, quips: 0 }
    }

    // ---- derived facts ----
    /// The four symbols that open the wall clock, in order.
    pub fn ticket_code(&self) -> [Glyph; 4] {
        self.punch_order.map(|n| self.ticket.iter().find(|(_, c)| *c == n).map_or(self.ticket[0].0, |(g, _)| *g))
    }
    /// Soot marks visible so far on the 1994 flue: (shape, direction).
    pub fn soot_marks(&self) -> Vec<(Glyph, u8)> {
        self.flue_order.iter().take(self.bellows as usize).map(|r| (self.breaker_glyph[*r as usize], self.breaker_target[*r as usize])).collect()
    }
    /// The half of the code engraved in the crow's eye.
    pub fn crow_half(&self) -> String { self.half(!self.mirror_first) }
    /// The other half exactly as the mirror shows it: reversed.
    pub fn mirror_half_reflected(&self) -> String { self.half(self.mirror_first).chars().rev().collect() }
    fn half(&self, first: bool) -> String { self.code.chars().skip(if first { 0 } else { 3 }).take(3).collect() }
    /// Target on a twelve-hour face.
    fn target12(&self) -> (u8, u8) { ((self.target.0 + 11) % 12 + 1, self.target.1) }
    pub fn levers_live(&self) -> bool { self.terminal_ok && self.clock_ok && self.handle_fitted && !self.seal.active() && !self.done }

    fn vary<'a>(&mut self, lines: &[&'a str]) -> &'a str {
        let line = lines[self.quips as usize % lines.len()];
        self.quips = self.quips.wrapping_add(1);
        line
    }
    /// Harmless click: a dry remark for the acting player only.
    fn quip(&mut self, c: &mut Ctx, lines: &[&str]) { let l = self.vary(lines); c.toast(l); }
    /// Wrong answer: embarrassed noise and a remark.
    fn sputter(&mut self, c: &mut Ctx, lines: &[&str]) { c.sfx_me(Sfx::Sputter); self.quip(c, lines); }

    /// Returns true when the chapter is complete.
    pub fn apply(&mut self, a: &Action, c: &mut Ctx) -> bool {
        if self.done { return false; }
        self.release_stale_levers(c);
        if let Action::Button(PropId::Blueprint, id) = a {
            if self.seal.press(*id, c) { c.say("The parade is through. The exit levers have permission to move."); }
            return false;
        }
        match (c.era, a) {
            (_, Action::Click(PropId::Tube)) => { c.sfx_me(Sfx::Tube); self.quip(c, &[
                "The tube inhales, considers your request, and declines.",
                "Tube service resumes in the next chapter. Do keep your receipt.",
                "Somewhere, a pigeon has received an empty canister.",
                "Please do not feed the tube. It has been fed."]); }
            (_, Action::Click(PropId::ExitLever)) => return self.click_lever(c),
            (Era::Curator, a) => self.apply_1924(a, c),
            (Era::Archivist, a) => self.apply_1994(a, c),
        }
        false
    }

    fn apply_1924(&mut self, a: &Action, c: &mut Ctx) {
        match *a {
            Action::Click(PropId::Portrait) => if !self.portrait_open {
                self.portrait_open = true;
                c.sfx(Sfx::WoodSlide);
                c.toast("The portrait slides aside. Great-Uncle Mortimer looks put out.");
                let t = self.ticket.iter().map(|(g, n)| format!("{}: {}", g.name(), notches(*n))).collect::<Vec<_>>().join(", ");
                c.note(Era::Curator, "Ticket, left half", format!("{t}. The punching order is on the other half."), self.ticket.map(|(g, _)| g).to_vec());
                if !self.wall_clock_open { c.give(Era::Curator, Item::TicketLeft); }
            } else { self.quip(c, &["Great-Uncle Mortimer would like his wall back."]); },
            Action::Click(PropId::WallClock) => if self.wall_clock_open { self.quip(c, &["The wall clock is open, and empty, and proud of both."]); },
            Action::Button(PropId::WallClock, b) if !self.wall_clock_open => {
                if b == CLOCK_CLEAR { self.clock_entry.clear(); c.sfx_me(Sfx::Tick); return; }
                let Some(g) = self.dial.get(b as usize) else { return };
                c.sfx_me(Sfx::Tick);
                self.clock_entry.push(*g);
                if self.clock_entry.len() < 4 { return; }
                let right = self.clock_entry == self.ticket_code();
                self.clock_entry.clear();
                if right {
                    self.wall_clock_open = true;
                    c.sfx(Sfx::Clunk);
                    c.solved("E1.1");
                    c.take(Era::Curator, Item::TicketLeft);
                    c.take(Era::Archivist, Item::TicketRight);
                    c.give(Era::Curator, Item::MirrorCrank);
                    c.say("Ticket accepted, seventy years late. Refunds are not available.");
                } else {
                    self.sputter(c, &[
                        "The clock coughs politely. That is not a valid ticket.",
                        "Incorrect. The cuckoo has resigned. There was no cuckoo.",
                        "Wrong order. The railway thanks you for your optimism.",
                        "The clock pretends not to have noticed. Do try again."]);
                }
            }
            Action::Click(PropId::Furnace) => self.furnace(c),
            Action::Click(PropId::Dumbwaiter) => if self.cog_taken {
                self.quip(c, &["The dumbwaiter is empty. It regards this as a job well done."]);
            } else if self.power {
                self.cog_taken = true;
                c.give(Era::Curator, Item::BrassCog);
                c.toast("One Brass Cog, served at room temperature.");
            } else {
                self.quip(c, &[
                    "The dumbwaiter is stuck. It is awaiting electricity from 1994.",
                    "It will not budge. The motor will be installed in due course."]);
            },
            Action::Click(PropId::Crow) => if !self.crow_open {
                self.crow_open = true;
                c.sfx_me(Sfx::Clunk);
                c.toast("The glass eye swivels open. The crow declines to comment.");
                c.note(Era::Curator, "The crow's glass eye", format!("Engraved inside: {}", self.crow_half()), vec![Glyph::Bird]);
            } else { self.quip(c, &["The crow has nothing further to add."]); },
            Action::Click(PropId::Mirror) => if self.mirror_turned {
                self.quip(c, &["The mirror has seen quite enough of you."]);
            } else if c.has(Era::Curator, Item::MirrorCrank) {
                self.mirror_turned = true;
                c.take(Era::Curator, Item::MirrorCrank);
                c.sfx(Sfx::GearTurn);
                c.toast("The mirror turns. There is writing on the wall behind you.");
                c.note(Era::Curator, "The mirror", format!("Seen in the mirror: {} (a reflection, so back to front)", self.mirror_half_reflected()), vec![Glyph::Eye]);
            } else {
                self.quip(c, &[
                    "The mirror will not turn. There is a square hole for a crank.",
                    "You turn the mirror by hand. The mirror turns you down."]);
            },
            Action::Click(PropId::GrandfatherClock) => if self.clock_ok {
                self.quip(c, &["The clock is correct. Please do not make it doubt itself."]);
            } else if self.cog_fitted {
            } else if c.has(Era::Curator, Item::BrassCog) {
                self.cog_fitted = true;
                c.take(Era::Curator, Item::BrassCog);
                c.sfx(Sfx::GearTurn);
                c.toast("The cog fits. The hands may now be moved, with respect.");
            } else {
                self.quip(c, &[
                    "The clock is missing a cog. It has been very brave about it.",
                    "No tick, no tock. There is a cog-shaped vacancy inside."]);
            },
            Action::Button(PropId::GrandfatherClock, b) if self.cog_fitted && !self.clock_ok => self.move_hands(b, c),
            _ => {}
        }
    }

    fn furnace(&mut self, c: &mut Ctx) {
        if !self.furnace_lit {
            self.furnace_lit = true;
            c.sfx_me(Sfx::MatchStrike);
            c.toast("The furnace is lit. The bellows look at you expectantly.");
            return;
        }
        if self.bellows >= 3 {
            self.quip(c, &[
                "The chimney has said all it has to say.",
                "Further pumping would be exercise, which is not in the budget."]);
            return;
        }
        self.bellows += 1;
        c.sfx_me(Sfx::Bellows);
        c.sfx_in(Era::Archivist, Sfx::Steam);
        c.toast(match self.bellows {
            1 => "Whoosh. Soot departs for 1994.",
            2 => "Whoosh. More soot, second class post.",
            _ => "Whoosh. The chimney is empty and feels lighter.",
        });
        c.toast_in(Era::Archivist, format!("Seventy-year-old soot settles on the flue. Mark {} of 3.", self.bellows));
        let marks = self.soot_marks();
        let all = marks.iter().map(|(g, d)| format!("{} points {}", g.name(), dir_name(*d))).collect::<Vec<_>>().join(", ");
        c.note(Era::Archivist, "Soot on the flue", format!("{all}."), marks.iter().map(|m| m.0).collect());
    }

    fn move_hands(&mut self, b: u8, c: &mut Ctx) {
        // Quarter hours on a 12-hour face, 0 = 12:00.
        let q = (self.hands.0 % 12) as i32 * 4 + (self.hands.1 / 15) as i32;
        let step = match b { 0 => -4, 1 => 4, 2 => -1, 3 => 1, HANDS_SET => {
            if self.hands == self.target12() {
                self.clock_ok = true;
                c.sfx(Sfx::ClockChime);
                c.give(Era::Curator, Item::Chronokey);
                c.toast("The case springs open. The clock releases its catch.");
                c.say("The clocks agree. An historic first for this building.");
            } else {
                self.sputter(c, &[
                    "The clock clears its throat. That is not the time in question.",
                    "Wrong, though the clock was right twice today without you.",
                    "Bong. That was sarcasm. Ask 1994 what time it stopped."]);
            }
            return;
        } _ => return };
        let q = (q + step).rem_euclid(48) as u8;
        self.hands = ((q / 4 + 11) % 12 + 1, q % 4 * 15);
        c.sfx_me(Sfx::Tick);
    }

    fn apply_1994(&mut self, a: &Action, c: &mut Ctx) {
        match a {
            Action::Click(PropId::CardReader) => {
                if self.reader_tugs >= 3 { self.quip(c, &["The card reader is empty. It feels seen."]); return; }
                self.reader_tugs += 1;
                c.sfx_me(Sfx::Floppy);
                match self.reader_tugs {
                    1 => c.toast("It is jammed. The reader makes a noise like a sad accordion."),
                    2 => c.toast("Half a ticket emerges, reconsiders, and stays put."),
                    _ => {
                        c.toast("Pop. One half of a railway ticket, slightly chewed.");
                        c.note(Era::Archivist, "Ticket, right half", format!("Punched in this order: {} notches. The symbols are on the other half.", self.punch_order.map(|n| n.to_string()).join(", ")), vec![Glyph::Ticket]);
                        if !self.wall_clock_open { c.give(Era::Archivist, Item::TicketRight); }
                    }
                }
            }
            Action::Click(PropId::SootFlue) => {}
            Action::Click(PropId::Breaker(i)) => self.turn_breaker(*i, 1, c),
            Action::Alt(PropId::Breaker(i)) => self.turn_breaker(*i, 2, c),
            Action::Click(PropId::MainSwitch) => self.main_switch(c),
            Action::Click(PropId::Printer) => if !self.power {
                self.quip(c, &["The printer is off. It is, for once, not your fault.", "No power. The printer dreams of ribbon."]);
            } else if !self.printer_read {
                self.printer_read = true;
                c.sfx_me(Sfx::Printer);
                c.toast("The printer has prepared a memo. It took some persuading.");
                let [x, y] = self.riddles();
                c.note(Era::Archivist, "Printed memo", format!("First three characters: \"{x}\" Last three: \"{y}\""), vec![Glyph::Book]);
            },
            Action::Click(PropId::Terminal) => if !self.power {
                self.quip(c, &["The terminal is dark. So is the rest of the budget.", "No power. The screen shows only an archivist, looking tired."]);
            } else if self.terminal_ok { self.quip(c, &["Access already granted. Please enjoy it responsibly."]); },
            Action::Text(PropId::Terminal, s) => self.submit_code(s, c),
            Action::Click(PropId::WallDisplay) => if !self.power {
                self.quip(c, &["The display is blank. Technically it is not wrong.", "No power, no time. Lunch cannot be confirmed."]);
            } else if !self.display_read {
                self.display_read = true;
                c.sfx_me(Sfx::Beep);
                c.toast("The display has frozen. You make a note of the time.");
                c.note(Era::Archivist, "Frozen display", format!("Stopped at {:02}:{:02}, on a twenty-four-hour clock.", self.target.0, self.target.1), vec![Glyph::Clock]);
            },
            _ => {}
        }
    }

    fn turn_breaker(&mut self, i: u8, by: u8, c: &mut Ctx) {
        let Some(b) = self.breakers.get_mut(i as usize) else { return };
        if self.power { self.quip(c, &["The power is on. The breakers would rather not discuss it."]); return; }
        *b = (*b + by) % 3;
        c.sfx_me(Sfx::Switch);
    }

    fn main_switch(&mut self, c: &mut Ctx) {
        if self.power { self.quip(c, &["The power is already on. That humming is gratitude."]); return; }
        if self.bellows < 3 {
            c.sfx_me(Sfx::ErrorTone);
            let l = self.vary(&["Regulations require three soot marks on the flue", "The switch is awaiting its paperwork, in soot"]);
            c.toast(format!("{l}. Received: {}.", self.bellows));
            return;
        }
        if self.breakers == self.breaker_target {
            self.power = true;
            c.sfx(Sfx::PowerUp);
            c.solved("E1.2");
            c.say("Power restored. The kettle in 1994 has begun to weep with joy.");
            c.toast_in(Era::Curator, "Ding. The dumbwaiter has arrived, and it is not empty.");
        } else {
            self.breakers = [1; 3];
            self.sputter(c, &[
                "Fzzt. The breakers return to attention. No one saw that.",
                "A small, apologetic spark. The breakers have reset.",
                "The lights considered it. The breakers have reset."]);
        }
    }

    /// The memo's two hints, for the first and the last three characters.
    fn riddles(&self) -> [&'static str; 2] {
        let (crow, mirror) = ("Look inside the crow's glass eye.", "Check your own reflection.");
        if self.mirror_first { [mirror, crow] } else { [crow, mirror] }
    }

    fn submit_code(&mut self, s: &str, c: &mut Ctx) {
        if !self.power || self.terminal_ok { return; }
        let s: String = s.chars().filter(|c| c.is_alphanumeric()).take(32).collect::<String>().to_uppercase();
        if s.is_empty() { return; }
        if s == self.code {
            self.terminal_ok = true;
            c.sfx(Sfx::Success);
            c.solved("E1.3");
            self.seal.reveal(c);
            c.give(Era::Archivist, Item::ValveHandle);
            c.say("Access granted. The crow sends its regards, and an invoice.");
            return;
        }
        self.terminal_tries = self.terminal_tries.saturating_add(1);
        c.sfx_me(Sfx::ErrorTone);
        let n = s.chars().count();
        // Near misses earn a nudge: they prove both halves were already found.
        let (crow, seen) = (self.crow_half(), self.mirror_half_reflected());
        let real: String = seen.chars().rev().collect();
        if s == format!("{crow}{seen}") || s == format!("{seen}{crow}") { c.toast("Denied. Part of that appears to be back to front."); }
        else if s == format!("{crow}{real}") || s == format!("{real}{crow}") { c.toast("Denied. Right halves, wrong queue. The memo is firm on this."); }
        else if n != 6 { c.toast(format!("Denied. Six characters are required. You offered {n}.")); }
        else { self.quip(c, &[
            "Access denied, with every courtesy.",
            "Denied. The terminal suggests asking someone in 1924.",
            "Incorrect. The cursor blinks at you with sympathy."]); }
    }

    fn lever_window(c: &Ctx) -> u64 { if c.relaxed { RELAXED_MS } else { c.sync_ms } }

    fn release_stale_levers(&mut self, c: &mut Ctx) {
        let window = Self::lever_window(c);
        for era in [Era::Curator, Era::Archivist] {
            if self.levers[era.idx()].is_some_and(|t| c.t.saturating_sub(t) > window) {
                self.levers[era.idx()] = None;
                c.sfx(Sfx::Boing);
                let l = self.vary(&[
                    "The lever has gone back up. It waited as long as was decent.",
                    "Boing. One lever is a gesture. Two would be an exit.",
                    "The lever has lost interest. Perhaps count to three, together.",
                    "Punctuality, please. You are only seventy years apart."]);
                c.say(l);
            }
        }
    }

    fn click_lever(&mut self, c: &mut Ctx) -> bool {
        if !self.handle_fitted && c.era == Era::Archivist {
            if c.has(Era::Archivist, Item::ValveHandle) {
                self.handle_fitted = true;
                c.take(Era::Archivist, Item::ValveHandle);
                c.sfx(Sfx::Clunk);
                c.toast("The valve handle snaps on. It was very keen.");
            } else {
                self.quip(c, &["This lever has no handle. It is, strictly speaking, a hole.", "Nothing to pull. A handle would be a promising start."]);
            }
            return false;
        }
        if self.seal.active() { c.toast("The brass parade on the shared blueprint holds the door shut."); return false; }
        if !self.levers_live() {
            c.sfx_me(Sfx::Clunk);
            if c.era == Era::Curator && !self.clock_ok {
                self.quip(c, &["Locked. The grandfather clock holds the key, and a grudge.", "The lever is locked until the tall clock is satisfied."]);
            } else if c.era == Era::Curator {
                self.quip(c, &["Your lever is ready. The one in 1994 is not. Typical.", "Nothing yet. 1994 is still assembling its half of the door."]);
            } else {
                self.quip(c, &["Your lever is ready. The one in 1924 is still locked.", "Nothing yet. 1924 has a clock to attend to."]);
            }
            return false;
        }
        let me = c.era.idx();
        if self.levers[me].is_some() { self.quip(c, &["It is already down. Shouting to your colleague may help.", "Still down. The other lever is the variable here."]); return false; }
        self.levers[me] = Some(c.t);
        c.sfx(Sfx::Lever);
        // Stale levers were released above, so any lever still down is within the window.
        if self.levers[c.era.other().idx()].is_some() {
            self.done = true;
            c.solved("E1.4");
            c.say("Synchronised, across seventy years. Do mind the attic stairs.");
            return true;
        }
        c.toast("Your lever is down. Now would be an excellent time for the other.");
        c.toast_in(c.era.other(), "The other lever is down. Yours, if you please. Promptly.");
        false
    }

    /// A close-up opens only when there is something to read or operate; otherwise the click acts directly.
    pub fn panel(&self, era: Era, id: PropId) -> Option<Panel> {
        match (era, id) {
            (Era::Curator, PropId::Portrait) if self.portrait_open => panel("Ticket, left half", vec![
                text("Behind the portrait: half a railway ticket. Four symbols, each with its notches."),
                PItem::Glyphs(self.ticket.iter().map(|(g, n)| GlyphCell::new(*g, format!("{} {n}", dots(*n)))).collect()),
                text("The order of punching was printed on the other half. Naturally.")]),
            (Era::Curator, PropId::WallClock) if !self.wall_clock_open => {
                let entry = (0..4).map(|i| match self.clock_entry.get(i) {
                    Some(g) => GlyphCell::new(*g, g.name()),
                    None => GlyphCell { lit: false, ..GlyphCell::new(Glyph::Dash, format!("{}", i + 1)) },
                }).collect();
                let mut b: Vec<_> = self.dial.iter().enumerate().map(|(i, g)| PButton::new(i as u8, Some(*g), g.name())).collect();
                b.push(PButton::new(CLOCK_CLEAR, None, "Clear"));
                panel("Wall clock", vec![
                    text("Symbols where the numbers ought to be. \"Present ticket, in order of punching.\""),
                    PItem::Glyphs(entry), PItem::Buttons(b)])
            }
            (Era::Curator, PropId::Crow) if self.crow_open => panel("The crow's glass eye", vec![
                text("Engraved inside the eye, in a very small and disapproving hand:"),
                PItem::Big(self.crow_half())]),
            (Era::Curator, PropId::Mirror) if self.mirror_turned => panel("The mirror", vec![
                text("The mirror shows writing on the wall behind you:"),
                PItem::Big(self.mirror_half_reflected()),
                text("This is a reflection. It is back to front, as is customary.")]),
            (Era::Curator, PropId::GrandfatherClock) if self.cog_fitted && !self.clock_ok => panel("Grandfather clock", vec![
                PItem::Big(format!("{}:{:02}", self.hands.0, self.hands.1)),
                text("A twelve-hour face. It has never heard of thirteen o'clock."),
                PItem::Buttons(["-1 hour", "+1 hour", "-15 min", "+15 min", "Set"].iter().enumerate().map(|(i, l)| PButton::new(i as u8, None, *l)).collect())]),
            (Era::Archivist, PropId::CardReader) if self.reader_tugs >= 3 => panel("Ticket, right half", vec![
                text("Half a railway ticket. Notches, in the order they were punched:"),
                PItem::Glyphs(self.punch_order.iter().zip(["1st", "2nd", "3rd", "4th"]).map(|(n, o)| GlyphCell::new(Glyph::Ticket, format!("{o}: {} {n}", dots(*n)))).collect()),
                text("The symbols were printed on the other half. Naturally.")]),
            (Era::Archivist, PropId::SootFlue) => {
                let mut items = vec![text(match self.bellows {
                    0 => "A flue, spotless since 1924. Any soot would have to come from there.",
                    1 | 2 => "Soot is settling into marks. There is room for more.",
                    _ => "Three soot marks. Each shape has an opinion about direction.",
                })];
                items.extend(self.soot_marks().into_iter().map(|(g, d)| PItem::Glyphs(vec![
                    GlyphCell::new(g, g.name()), GlyphCell { rot: dir_rot(d), ..GlyphCell::new(Glyph::Arrow, dir_name(d)) }])));
                panel("Sooty flue", items)
            }
            (Era::Archivist, PropId::Printer) if self.power && self.printer_read => {
                let [x, y] = self.riddles();
                panel("Printed memo", vec![
                    PItem::Mono(format!("TO:   WHOM IT MAY CONCERN\nRE:   TERMINAL CODE, 6 CHARACTERS\n\nFIRST THREE:\n  {x}\nLAST THREE:\n  {y}")),
                    text("Neither crow nor mirror is on the 1994 inventory. Perhaps ask around.")])
            }
            (Era::Archivist, PropId::Terminal) if self.power && !self.terminal_ok => panel("Archive terminal", vec![
                PItem::Mono(format!("MANOR HERITAGE ARCHIVE v2.1\nACCESS CODE REQUIRED\nREFUSALS TO DATE: {}\n(NOBODY IS COUNTING)", self.terminal_tries)),
                PItem::Input { placeholder: "6 characters".into(), max: 8 }]),
            (Era::Archivist, PropId::WallDisplay) if self.power && self.display_read => panel("Wall display", vec![
                PItem::Big(format!("{:02}:{:02}", self.target.0, self.target.1)),
                text("Frozen. Twenty-four-hour format, as head office prefers.")]),
            _ => None,
        }
    }

    pub fn label(&self, era: Era, id: PropId) -> String {
        let s = match id {
            PropId::Portrait => if self.portrait_open { "Ticket behind the portrait" } else { "Portrait of Great-Uncle Mortimer" },
            PropId::WallClock => if self.wall_clock_open { "Wall clock (open)" } else { "Wall clock with symbols" },
            PropId::Furnace => if !self.furnace_lit { "Cold furnace" } else if self.bellows < 3 { "Furnace bellows" } else { "Furnace (burning nicely)" },
            PropId::Dumbwaiter => if self.power && !self.cog_taken { "Dumbwaiter (occupied)" } else { "Dumbwaiter" },
            PropId::Crow => "Stuffed crow",
            PropId::Mirror => if self.mirror_turned { "Mirror (turned)" } else { "Swivelling mirror" },
            PropId::GrandfatherClock => if self.clock_ok { "Grandfather clock (content)" } else if self.cog_fitted { "Grandfather clock" } else { "Grandfather clock (stopped)" },
            PropId::CardReader => if self.reader_tugs >= 3 { "Ticket from the card reader" } else { "Jammed card reader" },
            PropId::SootFlue => "Ventilation flue",
            PropId::Breaker(i) => return match (self.breaker_glyph.get(i as usize), self.breakers.get(i as usize)) {
                (Some(g), Some(d)) => format!("Breaker, {}: {}", g.name(), dir_name(*d)),
                _ => "Breaker".into(),
            },
            PropId::MainSwitch => if self.power { "Main switch (on)" } else { "Main switch" },
            PropId::Printer => if self.power { "Dot-matrix printer" } else { "Printer (no power)" },
            PropId::Terminal => if self.power { "Archive terminal" } else { "Terminal (no power)" },
            PropId::WallDisplay => if self.power { "Frozen wall display" } else { "Wall display (no power)" },
            PropId::ExitLever => if era == Era::Archivist && !self.handle_fitted { "Exit lever (handle missing)" } else if era == Era::Curator && !self.clock_ok { "Exit lever (locked)" } else { "Exit lever" },
            PropId::Tube => "Pneumatic tube",
            _ => return format!("{id:?}"),
        };
        s.into()
    }

    pub fn active(&self, era: Era, id: PropId) -> bool {
        if self.done { return false; }
        if id == PropId::Blueprint { return self.seal.active(); }
        let lever = self.levers_live() && self.levers[era.idx()].is_none();
        match (era, id) {
            (Era::Curator, PropId::Portrait) => !self.portrait_open,
            (Era::Curator, PropId::WallClock) => self.portrait_open && self.reader_tugs >= 3 && !self.wall_clock_open,
            (Era::Curator, PropId::Furnace) => self.bellows < 3 && !self.power,
            (Era::Curator, PropId::Dumbwaiter) => self.power && !self.cog_taken,
            (Era::Curator, PropId::Crow) => self.power && !self.terminal_ok,
            (Era::Curator, PropId::Mirror) => !self.terminal_ok && if self.mirror_turned { self.power } else { self.wall_clock_open },
            (Era::Curator, PropId::GrandfatherClock) => self.cog_taken && !self.clock_ok,
            (Era::Curator, PropId::ExitLever) => lever,
            (Era::Archivist, PropId::CardReader) => !self.wall_clock_open,
            (Era::Archivist, PropId::SootFlue) => self.bellows > 0 && !self.power,
            (Era::Archivist, PropId::Breaker(i)) => i < 3 && self.bellows >= 3 && !self.power,
            (Era::Archivist, PropId::MainSwitch) => self.bellows >= 3 && !self.power,
            (Era::Archivist, PropId::Printer | PropId::Terminal) => self.power && !self.terminal_ok,
            (Era::Archivist, PropId::WallDisplay) => self.power && !self.clock_ok,
            (Era::Archivist, PropId::ExitLever) => (self.terminal_ok && !self.handle_fitted) || lever,
            _ => false,
        }
    }

    pub fn objective(&self, era: Era) -> String {
        if self.seal.active() { return self.seal.objective(era); }
        if self.done { return "The attic stairs are down. After you.".into(); }
        if self.levers_live() {
            return if self.levers[era.idx()].is_some() { "Your lever is down. Encourage your colleague." } else { "Pull both exit levers at the same moment. Counting aloud is permitted." }.into();
        }
        let mut o: Vec<&str> = vec![];
        match era {
            Era::Curator => {
                if !self.portrait_open { o.push("One of the portraits hangs rather loosely."); }
                else if !self.wall_clock_open { o.push("The wall clock wants your ticket's symbols, in an order only 1994 knows."); }
                if !self.furnace_lit { o.push("It is chilly. The furnace could be lit."); }
                else if self.bellows < 3 { o.push("The bellows have more to give. 1994 may notice."); }
                else if !self.power { o.push("The chimney is clear. Ask 1994 what arrived."); }
                else if !self.cog_taken { o.push("The dumbwaiter has brought something up."); }
                else if !self.cog_fitted { o.push("The grandfather clock is missing a cog."); }
                else if !self.clock_ok { o.push("Set the grandfather clock. Ask 1994 what time things stopped."); }
                if self.wall_clock_open && !self.mirror_turned && !self.terminal_ok { o.push("That crank must turn something. Something vain, perhaps."); }
                else if self.crow_open && self.mirror_turned && !self.terminal_ok { o.push("Tell 1994 what the crow and the mirror have to say."); }
                else if self.power && !self.terminal_ok { o.push("1994 needs a code. Something in this room is hiding part of it."); }
                if o.is_empty() { o.push("Your exit lever is ready. 1994 is still assembling theirs."); }
            }
            Era::Archivist => {
                if self.reader_tugs < 3 { o.push("Something is stuck in the card reader. Be persistent."); }
                else if !self.wall_clock_open { o.push("Tell 1924 the punching order on your ticket half."); }
                if self.bellows == 0 && !self.power { o.push("No power. The flue is clean, and might be less so with help from 1924."); }
                else if self.bellows < 3 && !self.power { o.push("Soot is appearing on the flue. Ask 1924 for more."); }
                else if !self.power { o.push("Set the breakers to match the soot, then throw the main switch."); }
                else {
                    if !self.printer_read && !self.terminal_ok { o.push("The printer has something to say."); }
                    else if !self.terminal_ok { o.push("The terminal wants a code. The memo's clues are in 1924."); }
                    else if !self.handle_fitted { o.push("The exit lever is missing a handle. You are holding one."); }
                    if !self.clock_ok { o.push("The wall display stopped at a certain time. 1924 owns a clock."); }
                }
                if o.is_empty() { o.push("Your exit lever is ready. 1924 is nearly there."); }
            }
        }
        o.truncate(2);
        o.join("\n")
    }

    // ---- solver ----
    fn solve_ticket(&self) -> Option<(Era, Action)> {
        if self.wall_clock_open { return None; }
        if !self.portrait_open { return Some((Era::Curator, Action::Click(PropId::Portrait))); }
        if self.reader_tugs < 3 { return Some((Era::Archivist, Action::Click(PropId::CardReader))); }
        let code = self.ticket_code();
        let n = self.clock_entry.len();
        let b = if n < 4 && code.starts_with(&self.clock_entry) { self.dial.iter().position(|g| *g == code[n]).map_or(CLOCK_CLEAR, |i| i as u8) } else { CLOCK_CLEAR };
        Some((Era::Curator, Action::Button(PropId::WallClock, b)))
    }
    fn solve_chimney(&self) -> Option<(Era, Action)> {
        if self.power { return None; }
        if self.bellows < 3 { return Some((Era::Curator, Action::Click(PropId::Furnace))); }
        Some((Era::Archivist, match (0..3).find(|i| self.breakers[*i] != self.breaker_target[*i]) {
            Some(i) if (self.breakers[i] + 1) % 3 == self.breaker_target[i] => Action::Click(PropId::Breaker(i as u8)),
            Some(i) => Action::Alt(PropId::Breaker(i as u8)),
            None => Action::Click(PropId::MainSwitch),
        }))
    }
    /// The next correct action from any reachable state.
    pub fn solve(&self, _inv: &[Vec<Item>; 2]) -> Option<(Era, Action)> {
        if let Some(step) = self.seal.solve() { return Some(step); }
        use Era::*;
        if self.done { return None; }
        if let Some(s) = self.solve_ticket().or_else(|| self.solve_chimney()) { return Some(s); }
        let (a, b) = (|p| Some((Curator, Action::Click(p))), |p| Some((Archivist, Action::Click(p))));
        if !self.cog_taken { return a(PropId::Dumbwaiter); }
        if !self.terminal_ok {
            if !self.printer_read { return b(PropId::Printer); }
            if !self.crow_open { return a(PropId::Crow); }
            if !self.mirror_turned { return a(PropId::Mirror); }
            return Some((Archivist, Action::Text(PropId::Terminal, self.code.clone())));
        }
        if !self.cog_fitted { return a(PropId::GrandfatherClock); }
        if !self.clock_ok {
            if !self.display_read { return b(PropId::WallDisplay); }
            let q = |(h, m): (u8, u8)| (h % 12) as i32 * 4 + (m / 15) as i32;
            let d = (q(self.target12()) - q(self.hands)).rem_euclid(48);
            let button = match d { 0 => HANDS_SET, _ if d % 4 == 3 => 2, _ if d % 4 != 0 => 3, _ if d <= 24 => 1, _ => 0 };
            return Some((Curator, Action::Button(PropId::GrandfatherClock, button)));
        }
        if !self.handle_fitted { return b(PropId::ExitLever); }
        if self.levers[0].is_none() { a(PropId::ExitLever) } else { b(PropId::ExitLever) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Era::*;

    fn act(g: &mut Game, dt: u64, era: Era, action: Action) -> Vec<Effect> {
        let fx = g.apply(&Stamped { t: g.now + dt, era, action });
        for e in &fx { match e {
            Effect::Say(s) | Effect::Toast { text: s, .. } => assert!(s.chars().count() <= 80, "too long: {s}"),
            _ => {}
        } }
        fx
    }
    fn click(g: &mut Game, era: Era, p: PropId) -> Vec<Effect> { act(g, 100, era, Action::Click(p)) }
    fn solved(fx: &[Effect], id: &str) -> bool { fx.contains(&Effect::Solved(id.into())) }
    /// Follow the solver until `stop` or the end of the chapter.
    fn run(g: &mut Game, stop: impl Fn(&Study) -> bool) {
        for step in 0.. {
            if g.chapter != Chapter::Study || stop(&g.study) { return; }
            assert!(step < 120, "stuck: {:?}", g.study);
            let (era, a) = g.study.solve(&g.inv).expect("solver gave up");
            let before = g.study.clone();
            // A correct action is always reachable through the UI: panel input needs a panel, a click needs none.
            match &a {
                Action::Click(p) | Action::Alt(p) => assert!(g.panel(era, *p).is_none(), "{a:?} hidden by a panel"),
                Action::Button(p, i) => assert!(g.panel(era, *p).unwrap().items.iter().any(|x| matches!(x, PItem::Buttons(b) if b.iter().any(|b| b.id == *i)))),
                Action::Text(p, _) => assert!(g.panel(era, *p).unwrap().items.iter().any(|x| matches!(x, PItem::Input { .. }))),
                _ => panic!("odd action {a:?}"),
            }
            act(g, 200, era, a.clone());
            assert!(g.chapter != Chapter::Study || g.study != before, "no progress from {a:?}");
        }
    }
    fn props() -> Vec<PropId> {
        use PropId::*;
        vec![Tube, ExitLever, Goose, Portrait, WallClock, Furnace, Dumbwaiter, Crow, Mirror, GrandfatherClock, CardReader, SootFlue,
            Breaker(0), Breaker(1), Breaker(2), Breaker(200), MainSwitch, Printer, Terminal, WallDisplay, Board(3), Phone]
    }
    fn is_a(p: PropId) -> bool { use PropId::*; matches!(p, Portrait | WallClock | Furnace | Dumbwaiter | Crow | Mirror | GrandfatherClock) }
    fn is_b(p: PropId) -> bool { use PropId::*; matches!(p, CardReader | SootFlue | Breaker(_) | MainSwitch | Printer | Terminal | WallDisplay) }

    #[test]
    fn generation_is_fair() {
        for seed in 0..2000 {
            let s = Study::new(seed);
            assert_eq!(s, Study::new(seed));
            let mut d = s.dial.map(|g| g.name()).to_vec(); d.sort(); d.dedup();
            assert_eq!(d.len(), 6);
            assert!(s.ticket_code().iter().all(|g| s.dial.contains(g)));
            assert_ne!(s.ticket_code(), s.ticket.map(|(g, _)| g));
            assert_ne!(s.punch_order, [1, 2, 3, 4]);
            let mut n = s.ticket.map(|t| t.1); n.sort();
            assert_eq!(n, [1, 2, 3, 4]);
            assert_ne!(s.breaker_target, s.breakers);
            assert!(s.breaker_glyph[0] != s.breaker_glyph[1] && s.breaker_glyph[1] != s.breaker_glyph[2] && s.breaker_glyph[0] != s.breaker_glyph[2]);
            assert_eq!(s.code.len(), 6);
            assert!(!s.code.contains(['0', 'O', '1', 'I', 'L']));
            let m = s.mirror_half_reflected();
            assert_ne!(m, m.chars().rev().collect::<String>());
            assert!((13..=23).contains(&s.target.0) && s.target.1 % 15 == 0 && s.target.1 < 60);
            assert!((1..=11).contains(&s.target12().0));
        }
        assert_eq!(Study { target: (13, 15), ..Study::new(0) }.target12(), (1, 15));
    }

    #[test]
    fn solvable_300_seeds() {
        for seed in 0..300 {
            let mut g = Game::new(seed);
            run(&mut g, |_| false);
            assert_eq!(g.chapter, Chapter::Clocktower);
            assert!(g.journal[0].len() >= 3 && g.journal[1].len() >= 4);
        }
    }

    #[test]
    fn tracks_in_either_order() {
        for seed in 0..100 {
            for chimney_first in [false, true] {
                let mut g = Game::new(seed);
                for first in [true, false] {
                    while let Some((e, a)) = if chimney_first == first { g.study.solve_chimney() } else { g.study.solve_ticket() } { act(&mut g, 200, e, a); }
                    assert_eq!(g.study.power, chimney_first || !first);
                    assert_eq!(g.study.wall_clock_open, !chimney_first || !first);
                }
                run(&mut g, |_| false);
                assert_eq!(g.chapter, Chapter::Clocktower);
            }
        }
    }

    #[test]
    fn wrong_inputs_recover() {
        let mut g = Game::new(7);
        // Wall clock: four identical symbols are never right.
        for _ in 0..4 { act(&mut g, 100, Curator, Action::Button(PropId::WallClock, 0)); }
        assert!(g.study.clock_entry.is_empty() && !g.study.wall_clock_open);
        act(&mut g, 100, Curator, Action::Button(PropId::WallClock, 1));
        act(&mut g, 100, Curator, Action::Button(PropId::WallClock, CLOCK_CLEAR));
        assert!(g.study.clock_entry.is_empty());
        // Main switch: refuses before the soot, even with the right breakers.
        g.study.breakers = g.study.breaker_target;
        click(&mut g, Archivist, PropId::MainSwitch);
        assert!(!g.study.power && g.study.breakers == g.study.breaker_target);
        for _ in 0..4 { click(&mut g, Curator, PropId::Furnace); }
        click(&mut g, Archivist, PropId::Breaker(0));
        click(&mut g, Archivist, PropId::MainSwitch);
        assert!(!g.study.power && g.study.breakers == [1; 3]);
        // Terminal: dark without power.
        let code = g.study.code.clone();
        act(&mut g, 100, Archivist, Action::Text(PropId::Terminal, code.clone()));
        assert!(!g.study.terminal_ok);
        run(&mut g, |s| s.power && s.wall_clock_open);
        for bad in ["", "   ", "ABC", "AAAAAA", "ß√∂ƒé", &"9".repeat(500)] {
            act(&mut g, 100, Archivist, Action::Text(PropId::Terminal, bad.into()));
            assert!(!g.study.terminal_ok);
        }
        let swapped = format!("{}{}", &code[3..], &code[..3]);
        assert!(act(&mut g, 100, Archivist, Action::Text(PropId::Terminal, swapped)).iter().any(|e| matches!(e, Effect::Toast { text, .. } if text.contains("wrong queue"))));
        let fx = act(&mut g, 100, Archivist, Action::Text(PropId::Terminal, format!(" {}-{} ", &code[..3].to_lowercase(), &code[3..])));
        assert!(solved(&fx, "E1.3"));
        run(&mut g, |s| s.cog_fitted);
        act(&mut g, 100, Curator, Action::Button(PropId::GrandfatherClock, HANDS_SET));
        assert!(!g.study.clock_ok);
        run(&mut g, |_| false);
        assert_eq!(g.chapter, Chapter::Clocktower);
    }

    #[test]
    fn hands_wrap() {
        let mut g = Game::new(1);
        g.study.cog_fitted = true;
        for (b, want) in [(2, (11, 45)), (3, (12, 0)), (1, (1, 0)), (2, (12, 45)), (0, (11, 45)), (1, (12, 45)), (3, (1, 0))] {
            act(&mut g, 100, Curator, Action::Button(PropId::GrandfatherClock, b));
            assert_eq!(g.study.hands, want);
        }
    }

    #[test]
    fn props_belong_to_their_era() {
        for seed in 0..20 {
            let mut g = Game::new(seed);
            while g.chapter == Chapter::Study {
                for p in props() { for (era, foreign) in [(Curator, is_b(p)), (Archivist, is_a(p))] { if foreign {
                    assert!(g.study.panel(era, p).is_none() && !g.study.active(era, p));
                    for a in [Action::Click(p), Action::Alt(p), Action::Button(p, 0), Action::Text(p, g.study.code.clone())] {
                        let (s, inv) = (g.study.clone(), g.inv.clone());
                        assert!(g.apply(&Stamped { t: g.now, era, action: a }).is_empty());
                        assert!(g.study == s && g.inv == inv);
                    }
                } } }
                let (e, a) = g.study.solve(&g.inv).unwrap();
                act(&mut g, 200, e, a);
            }
        }
    }

    #[test]
    fn something_is_always_active_and_explained() {
        for seed in 0..50 {
            let mut g = Game::new(seed);
            while g.chapter == Chapter::Study {
                for era in [Curator, Archivist] {
                    let o = g.study.objective(era);
                    assert!(!o.is_empty() && o.lines().count() <= 2);
                }
                let (e, a) = g.study.solve(&g.inv).unwrap();
                let p = match &a { Action::Click(p) | Action::Alt(p) | Action::Button(p, _) | Action::Text(p, _) => *p, _ => unreachable!() };
                assert!(g.study.active(e, p), "{p:?} should be highlighted");
                act(&mut g, 200, e, a);
            }
        }
    }

    #[test]
    fn panels_do_not_leak() {
        for seed in 0..50 {
            let mut g = Game::new(seed);
            while g.chapter == Chapter::Study {
                let dump = |era| props().into_iter().filter_map(|p| g.study.panel(era, p)).map(|p| format!("{p:?}")).collect::<String>() + &g.study.objective(era) + &format!("{:?}", g.journal[era.idx()]);
                let (a, b) = (dump(Curator), dump(Archivist));
                let s = &g.study;
                assert!(!a.contains(&format!("{}:{:02}", s.target.0, s.target.1)));
                assert!(!b.contains(&s.crow_half()) && !b.contains(&s.mirror_half_reflected()) && !b.contains(&s.code));
                for (g, d) in s.soot_marks() { assert!(!a.contains(&format!("{} points {}", g.name(), dir_name(d)))); }
                let (e, act_) = g.study.solve(&g.inv).unwrap();
                act(&mut g, 200, e, act_);
            }
        }
    }

    fn at_levers(seed: u64) -> Game { let mut g = Game::new(seed); run(&mut g, |s| s.levers_live()); g }

    #[test]
    fn levers_need_everything() {
        let mut g = Game::new(3);
        for era in [Curator, Archivist] { click(&mut g, era, PropId::ExitLever); }
        assert_eq!(g.study.levers, [None; 2]);
        run(&mut g, |s| s.terminal_ok);
        click(&mut g, Archivist, PropId::ExitLever);
        assert!(g.study.handle_fitted && !g.study.levers_live());
        for era in [Curator, Archivist] { click(&mut g, era, PropId::ExitLever); }
        assert_eq!(g.study.levers, [None; 2]);
        run(&mut g, |_| false);
        assert_eq!(g.chapter, Chapter::Clocktower);
    }

    #[test]
    fn lever_window() {
        for (relaxed, secs, window) in [(false, 6, 6000), (false, 12, 12000), (true, 6, 60000)] {
            for first in [Curator, Archivist] {
                let mut g = at_levers(5);
                act(&mut g, 0, first, Action::SetRelaxed(relaxed));
                act(&mut g, 0, first, Action::SetSyncWindow(secs));
                // Too late, released by the clock.
                click(&mut g, first, PropId::ExitLever);
                act(&mut g, window, Curator, Action::Tick);
                assert!(g.study.levers[first.idx()].is_some());
                let fx = act(&mut g, 1, Curator, Action::Tick);
                assert!(g.study.levers == [None; 2] && fx.iter().any(|e| matches!(e, Effect::Say(_))));
                assert!(act(&mut g, 200, Curator, Action::Tick).is_empty());
                // Too late, and no tick arrived in between.
                click(&mut g, first, PropId::ExitLever);
                act(&mut g, window + 1, first.other(), Action::Click(PropId::ExitLever));
                assert!(g.chapter == Chapter::Study && g.study.levers[first.idx()].is_none());
                // Pulling again does not stretch the window; just in time works.
                act(&mut g, window + 1, Curator, Action::Tick);
                click(&mut g, first, PropId::ExitLever);
                act(&mut g, window / 2, first, Action::Click(PropId::ExitLever));
                let fx = act(&mut g, window - window / 2, first.other(), Action::Click(PropId::ExitLever));
                assert!(solved(&fx, "E1.4") && g.study.done && g.chapter == Chapter::Clocktower);
            }
        }
    }

    #[test]
    fn fuzz_then_solve() {
        let ps = props();
        for seed in 0..60 {
            let mut g = Game::new(seed);
            let mut r = Rng::new(seed + 1000);
            for _ in 0..1500 {
                let era = if r.below(2) == 0 { Curator } else { Archivist };
                let p = r.pick(&ps);
                let a = match r.below(12) {
                    0..=4 => Action::Click(p), 5 => Action::Alt(p), 6 | 7 => Action::Button(p, r.below(9) as u8),
                    8 => Action::Text(p, ["", "goose", "ABCDEF", "é"][r.below(4)].into()), 9 => Action::Tick,
                    // Now and then a helpful step, so the fuzz reaches deep states too.
                    10 if r.below(8) == 0 => match g.study.solve(&g.inv) { Some((e, a)) => { act(&mut g, 50, e, a); continue } None => break },
                    _ => Action::Button(p, 255),
                };
                act(&mut g, r.below(3000) as u64, era, a);
                if g.chapter != Chapter::Study { break; }
                for p in &ps { for e in [Curator, Archivist] { g.panel(e, *p); g.label(e, *p); g.active(e, *p); g.objective(e); } }
            }
            let back: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
            assert_eq!(back, g);
            run(&mut g, |_| false);
            assert_ne!(g.chapter, Chapter::Study);
        }
    }
}
