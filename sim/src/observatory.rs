//! Chapter 3: The Rooftop Observatory. E3.1 constellation slides, E3.2 telephone tennis, E3.3 symbol vault.
use super::{rng::Rng, *};

pub const VAULT_GLYPHS: [Glyph; 6] = [Glyph::Bird, Glyph::Cog, Glyph::Hourglass, Glyph::Keyhole, Glyph::Moth, Glyph::Crown];
pub const VAULT_HITS: u8 = 8;
pub const VAULT_MS: u64 = 15_000;

/// One line of the Watchmaker's voicemail password.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhoneRound { /// who hears the opening half and the secretary's note; the other era picks the ending
    pub hearer: Era, pub opening: String, /// clue letting the pair deduce the right ending
    pub note: String, pub options: [String; 3], pub answer: u8 }
impl PhoneRound {
    fn full(&self) -> String { format!("{} {}", self.opening.trim_end_matches('—'), self.options[self.answer as usize].trim_start_matches('—')) }
}

/// A line of the pool: (opening, secretary's note, right ending, two decoys). The note must point at the right ending only,
/// without quoting it, and every ending must be grammatical after the opening.
type Line = (&'static str, &'static str, &'static str, [&'static str; 2]);
const LINES: [Line; 18] = [
    ("The goose does not—", "Filed under: landlords, complaints from.", "—pay rent on Tuesdays.", ["—care for opera.", "—float, despite the brochure."]),
    ("Never trust a clock that—", "He had just opened its invoice.", "—charges by the hour.", ["—winks at the vicar.", "—runs when it is chased."]),
    ("My finest invention was—", "It collected rain splendidly. Nobody had asked it to.", "—the upside-down umbrella.", ["—a door that apologises.", "—the edible monocle."]),
    ("Kindly instruct the moon—", "He was trying to sleep at the time, and had no curtains.", "—to dim itself after ten.", ["—to return my ladder.", "—to stop following my carriage."]),
    ("I would have married, but—", "The baker never spoke of it again. Nor did the ceiling.", "—the cake exploded.", ["—her parrot objected.", "—I had mislaid the church."]),
    ("In an emergency, always—", "The boy resigned soon after. Nobody had learned his name.", "—blame the apprentice.", ["—finish your soup.", "—salute the nearest lamp."]),
    ("The secret of a long life is—", "He lived, ate and slept entirely on the ground floor.", "—avoiding staircases.", ["—a very short diary.", "—never opening the post."]),
    ("A gentleman never removes—", "Something once nested on his scalp. He took precautions.", "—his hat near a seagull.", ["—another man's moustache.", "—the lid of a ticking parcel."]),
    ("I leave my entire fortune to—", "The solicitor reports that the beneficiary quacked throughout.", "—a very persuasive duck.", ["—the gas company, by accident.", "—whoever returns my trousers."]),
    ("The trouble with soup is—", "He tried it with a clock key. Twice. It splashed.", "—that it cannot be wound.", ["—that it knows too much.", "—that it attracts bishops."]),
    ("Should the butler begin to hum,—", "The tomatoes were to be led out first, in single file.", "—evacuate the greenhouse.", ["—hum back, but lower.", "—check him for bees."]),
    ("On Sundays I prefer to—", "The cutlery drawer ran strictly from A to Z.", "—alphabetise the spoons.", ["—argue with the weather.", "—wear both coats."]),
    ("My doctor has forbidden—", "The neighbours sent flowers. The brass band sent condolences.", "—any further trombone.", ["—cheese after midnight.", "—any more ladders."]),
    ("The ghost in the attic only wants—", "Leave the kettle on the landing and step back. Two sugars.", "—a decent cup of tea.", ["—its own front door key.", "—a reference from the bishop."]),
    ("Time flies, but—", "His suitcases are still going round and round without him.", "—it always loses my luggage.", ["—it lands badly on Mondays.", "—it refuses to sit by the window."]),
    ("Science has yet to explain—", "He owned eleven, and complained of one cold foot.", "—where the other sock goes.", ["—why the piano is damp.", "—my nephew."]),
    ("The last man to pull that lever—", "The choir was delighted. He was moved up two rows.", "—is now a gifted soprano.", ["—still owes me a biscuit.", "—has been framed for the hallway."]),
    ("Every great machine needs—", "Look behind the flywheel. Cucumber, no crusts.", "—somewhere to hide the sandwiches.", ["—a smaller, angrier machine.", "—a stern talking-to."]),
];

const PHONE_WRONG: [&str; 7] = [
    "The number you have guessed is not in service.",
    "Your answer is important to us. It is also wrong.",
    "That sentence has been disconnected at the customer's request.",
    "Please hang on to your dignity and try again.",
    "The Watchmaker did not say that. His solicitor was quite clear.",
    "You have reached the wrong ending. Press nothing to regret it.",
    "All our correct answers are busy. Please try another.",
];
const DISH_WRONG: [&str; 6] = [
    "The pigeon pecks the lens. It has reviewed your constellation.",
    "The aperture declines. The shadows, it says, are the wrong shadows.",
    "Peck. That is pigeon for 'no'. It is also pigeon for everything else.",
    "The heavens have been consulted, and would rather not.",
    "Peck, peck. A bold arrangement. Not the correct one.",
    "The dish turned, considered matters, and turned back.",
];
const PIGEON_BEFORE: [&str; 6] = [
    "The pigeon pecks the lens. It calls this astronomy.",
    "The pigeon does not recognise your authority.",
    "It has a small badge. The badge says 'Dome Inspector'.",
    "The pigeon will move when the aperture does. It has a contract.",
    "You may not pet the pigeon. The pigeon may pet you, by appointment.",
    "The pigeon has pecked out a message. The message is 'peck'.",
];
const PIGEON_AFTER: [&str; 4] = [
    "The pigeon coos. It is taking full credit.",
    "The pigeon has retired. It served eleven minutes.",
    "The pigeon admires the moon. It is planning something.",
    "Coo. That is pigeon for 'adequate'.",
];
const VAULT_WRONG: [&str; 5] = [
    "Wrong symbol. The keys have moved, to spare you the memory.",
    "The vault coughs politely and rearranges itself.",
    "Close. Not to the right answer, but close to the vault.",
    "That key was decorative. They are all decorative until correct.",
    "An excellent press. Of the wrong key.",
];
const VAULT_LATE: [&str; 4] = [
    "Time. The vault has gone back to the beginning, and put the kettle on.",
    "Too slow, I regret. The vault has forgotten you both. Do start again.",
    "The vault waited fifteen seconds. It considers this generous. From the top.",
    "The vault nodded off. Its count has returned to nought.",
];
fn nth<'a>(lines: &[&'a str], n: u32) -> &'a str { lines[n as usize % lines.len()] }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observatory {
    #[serde(default)]
    pub(crate) seal: Seal,
    // E3.1. 8 celestial icons sit around the orrery; each ring points at one and casts its shadow on the dome floor.
    // Exactly two icons appear on all three of B's slides: A points one ring at each (any order), then B presses DishControl.
    pub sky: [Glyph; 8],
    /// Index into `sky`, 0..8.
    pub inner: u8,
    pub outer: u8,
    /// slides[i][j]: slide i shows sky[j].
    pub slides: [[bool; 8]; 3],
    /// Which slides are on the projector.
    pub slide_on: [bool; 3],
    pub aperture_open: bool,
    // E3.2
    pub on_phone: [bool; 2],
    pub rounds: [PhoneRound; 3],
    /// Rounds completed: 0..=3 (3 once `phone_done`), so guard before indexing `rounds`.
    pub round: u8,
    pub phone_done: bool,
    // E3.3. Needs aperture + phone, then the Fusebox (1994) is switched on. Even hits: target on B's VaultMonitor, A presses.
    // Odd hits: target on A's VaultDial, B presses. Grid reshuffles after each press.
    pub fuse_on: bool,
    /// grid[i] = glyph on VaultKey(i) (same in both eras).
    pub grid: [Glyph; 6],
    pub target: Glyph,
    pub hits: u8,
    /// Deadline of the current target; None in Relaxed Mode or before the first press.
    pub deadline: Option<u64>,
    pub done: bool,
    /// Randomness during play is derived from `seed` and `rolls`, so every peer agrees.
    pub seed: u64,
    pub rolls: u32,
    /// Mistake and joke counters: they only vary Barnaby's lines.
    pub dish_wrong: u32,
    pub phone_wrong: u32,
    pub vault_wrong: u32,
    pub vault_late: u32,
    pub pigeon_pats: u32,
}

impl Observatory {
    pub fn new(seed: u64) -> Self {
        use Glyph::*;
        let mut r = Rng::new(seed);
        let mut sky = [Sun, Moon, Star, Comet, Planet, Eye, Diamond, Bell];
        r.shuffle(&mut sky);

        // order[0..2] is the pair on every slide; order[2..5] are each missing from one slide, so any two slides share at
        // least three icons; the rest are on one or two slides.
        let mut order = [0usize, 1, 2, 3, 4, 5, 6, 7];
        r.shuffle(&mut order);
        let mut slides = [[false; 8]; 3];
        for (n, &j) in order.iter().enumerate() {
            let on = match n {
                0 | 1 => [true; 3],
                2..=4 => std::array::from_fn(|s| s != n - 2),
                _ => { let (s, invert) = (r.below(3), r.below(2) == 0); std::array::from_fn(|i| (i == s) != invert) }
            };
            for s in 0..3 { slides[s][j] = on[s]; }
        }
        // Both rings start on icons outside the pair.
        let mut start = [order[2], order[3], order[4], order[5], order[6], order[7]];
        r.shuffle(&mut start);

        let mut pool: Vec<usize> = (0..LINES.len()).collect();
        r.shuffle(&mut pool);
        let rounds = std::array::from_fn(|n| {
            let (opening, note, right, decoys) = LINES[pool[n]];
            let mut o = [right, decoys[0], decoys[1]];
            r.shuffle(&mut o);
            PhoneRound { hearer: if n % 2 == 0 { Era::Curator } else { Era::Archivist }, opening: opening.into(), note: note.into(),
                answer: o.iter().position(|x| *x == right).unwrap_or(0) as u8, options: o.map(String::from) }
        });

        let mut grid = VAULT_GLYPHS;
        r.shuffle(&mut grid);
        let target = r.pick(&VAULT_GLYPHS);
        Self { seal: Seal::Idle, sky, inner: start[0] as u8, outer: start[1] as u8, slides, slide_on: [false; 3], aperture_open: false,
            on_phone: [false; 2], rounds, round: 0, phone_done: false,
            fuse_on: false, grid, target, hits: 0, deadline: None, done: false,
            seed: r.next(), rolls: 0, dish_wrong: 0, phone_wrong: 0, vault_wrong: 0, vault_late: 0, pigeon_pats: 0 }
    }

    /// Does this prop exist in this era?
    fn here(era: Era, id: PropId) -> bool {
        use PropId::*;
        match id {
            Phone => true,
            VaultKey(i) => i < 6,
            OrreryInner | OrreryOuter | DomeFloor | Pigeon | VaultDial => era == Era::Curator,
            Slide(i) => i < 3 && era == Era::Archivist,
            Projector | DishControl | VaultMonitor | Fusebox => era == Era::Archivist,
            _ => false,
        }
    }
    /// Sky indices of the two icons on every slide.
    fn pair(&self) -> [u8; 2] {
        let mut it = (0..8u8).filter(|&j| self.slides.iter().all(|s| s[j as usize]));
        [it.next().unwrap_or(0), it.next().unwrap_or(0)]
    }
    fn aligned(&self) -> bool { let [a, b] = self.pair(); (self.inner, self.outer) == (a, b) || (self.inner, self.outer) == (b, a) }
    /// The telephone round in progress, once both receivers are up.
    fn call(&self) -> Option<&PhoneRound> { if self.on_phone == [true; 2] && !self.phone_done { self.rounds.get(self.round as usize) } else { None } }
    fn vault_live(&self) -> bool { self.fuse_on && !self.done }
    /// Whose turn it is to press a vault key. The other era sees the target.
    pub fn presser(&self) -> Era { if self.hits % 2 == 0 { Era::Curator } else { Era::Archivist } }
    /// The vault target as displayed in `era` (1924: VaultDial, 1994: VaultMonitor); None when that display is blank.
    pub fn target_for(&self, era: Era) -> Option<Glyph> { (self.vault_live() && era != self.presser()).then_some(self.target) }

    /// Move every vault key about. `new_target` also draws a different symbol. The target never lands on key `avoid`.
    fn reshuffle(&mut self, new_target: bool, avoid: Option<u8>) {
        self.rolls += 1;
        let mut r = Rng::new(self.seed ^ (self.rolls as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93));
        if new_target {
            let others: Vec<Glyph> = VAULT_GLYPHS.into_iter().filter(|g| *g != self.target).collect();
            self.target = r.pick(&others);
        }
        let old = self.grid;
        // Bounded: a tampered game with nine equal cards must not hang the server.
        for _ in 0..64 { if self.grid != old && avoid != self.target_key() { break; } r.shuffle(&mut self.grid); }
    }
    fn target_key(&self) -> Option<u8> { self.grid.iter().position(|g| *g == self.target).map(|i| i as u8) }

    /// Write the current call into both journals: each side gets only its own half.
    fn note_call(&self, c: &mut Ctx) {
        let Some(r) = self.call() else { return };
        let title = format!("Telephone, call {}", self.round + 1);
        c.note(r.hearer, &title, format!("I hear: \"{}\" Secretary's note: {}", r.opening, r.note), vec![Glyph::Phone]);
        c.note(r.hearer.other(), &title, format!("Possible endings: {}", r.options.join(" / ")), vec![Glyph::Phone]);
    }
    fn both_tracks_done(&mut self, c: &mut Ctx) {
        if self.aperture_open && self.phone_done { self.seal.reveal(c); }
    }

    pub fn apply(&mut self, a: &Action, c: &mut Ctx) -> bool {
        if self.done { return false; }
        if c.relaxed { self.deadline = None; }
        match a {
            Action::Button(PropId::Blueprint, id) => {
                if self.seal.press(*id, c) { c.say("The shutters agree. Time to fit that fuse in 1994."); }
                false
            }
            Action::Tick => { self.tick(c); false }
            Action::Click(id) | Action::Alt(id) | Action::Button(id, _) | Action::Text(id, _) if !Self::here(c.era, *id) => false,
            Action::Click(PropId::OrreryInner) => { self.turn(true, 1, c); false }
            Action::Alt(PropId::OrreryInner) => { self.turn(true, 7, c); false }
            Action::Click(PropId::OrreryOuter) => { self.turn(false, 1, c); false }
            Action::Alt(PropId::OrreryOuter) => { self.turn(false, 7, c); false }
            Action::Click(PropId::Slide(i)) => { self.toggle_slide(*i as usize, c); false }
            Action::Click(PropId::DishControl) => { self.press_dish(c); false }
            Action::Click(PropId::Pigeon) => {
                let (lines, sfx) = if self.aperture_open { (&PIGEON_AFTER[..], Sfx::Coo) } else { (&PIGEON_BEFORE[..], Sfx::Peck) };
                c.sfx_me(sfx);
                c.toast(nth(lines, self.pigeon_pats));
                self.pigeon_pats = self.pigeon_pats.wrapping_add(1);
                false
            }
            Action::Click(PropId::Phone) => { self.lift(c); false }
            Action::Button(PropId::Phone, i) => { self.answer(*i, c); false }
            Action::Click(PropId::Fusebox) => { self.fuse(c); false }
            Action::Click(PropId::VaultMonitor | PropId::VaultDial) => {
                if !self.fuse_on { c.toast("Blank. It appears to be waiting for electricity, or an apology."); }
                false
            }
            Action::Click(PropId::VaultKey(i)) => self.press_key(*i, c),
            _ => false,
        }
    }

    fn turn(&mut self, inner: bool, by: u8, c: &mut Ctx) {
        if self.aperture_open { c.toast("The heavens are arranged. Kindly leave them so."); return; }
        let ring = if inner { &mut self.inner } else { &mut self.outer };
        *ring = (*ring + by) % 8;
        let icon = self.sky[*ring as usize];
        c.sfx(Sfx::GearTurn);
        c.toast(format!("{} ring: {}.", if inner { "Inner" } else { "Outer" }, icon.name()));
        c.note(Era::Curator, "The orrery", "Two brass rings, eight icons, in this order. Each ring casts the shadow of one icon on the dome floor.", self.sky.to_vec());
    }

    fn toggle_slide(&mut self, i: usize, c: &mut Ctx) {
        self.slide_on[i] = !self.slide_on[i];
        c.sfx(Sfx::Lens);
        if !self.slide_on[i] { c.toast(format!("Slide {} returned to its sleeve.", i + 1)); return; }
        c.toast(format!("Slide {} is on the projector.", i + 1));
        c.note(Era::Archivist, &format!("Slide {}", i + 1), "Icons on this slide.", self.slide_glyphs(|j| self.slides[i][j]));
        c.note(Era::Archivist, "Projector operator's note", "The two icons found on every one of the three slides must overlap the lens. Then press the dish control.", vec![]);
    }
    /// Sorted by icon, not by sky position: where they sit on the orrery is 1924's business.
    fn slide_glyphs(&self, f: impl Fn(usize) -> bool) -> Vec<Glyph> {
        let mut v: Vec<Glyph> = (0..8).filter(|j| f(*j)).map(|j| self.sky[j]).collect();
        v.sort_by_key(|g| *g as u8);
        v
    }

    fn press_dish(&mut self, c: &mut Ctx) {
        if self.aperture_open { c.toast("The aperture is open. Opening it further would be showing off."); return; }
        c.sfx(Sfx::Switch);
        if !self.aligned() {
            c.sfx(Sfx::Peck);
            let line = nth(&DISH_WRONG, self.dish_wrong);
            self.dish_wrong = self.dish_wrong.wrapping_add(1);
            for era in [Era::Curator, Era::Archivist] { c.toast_in(era, line); }
            return;
        }
        self.aperture_open = true;
        c.sfx(Sfx::Lens);
        c.sfx(Sfx::Coo);
        c.solved("E3.1");
        c.say("The aperture opens. The pigeon has stopped pecking, out of respect.");
        self.both_tracks_done(c);
    }

    fn lift(&mut self, c: &mut Ctx) {
        if self.phone_done { c.toast("The line is silent. The Watchmaker has said quite enough."); return; }
        if self.on_phone[c.era.idx()] { return; }
        self.on_phone[c.era.idx()] = true;
        c.sfx_me(Sfx::PhonePick);
        if self.on_phone == [true; 2] {
            c.sfx(Sfx::Beep);
            c.say("You are connected. The Watchmaker left a message, in halves.");
            self.note_call(c);
        } else {
            let other = c.era.other();
            c.sfx_in(other, Sfx::PhoneRing);
            c.toast(format!("Receiver lifted. It is ringing in {}.", other.year()));
            c.toast_in(other, "The telephone is ringing. It is, improbably, for you.");
        }
    }

    fn answer(&mut self, i: u8, c: &mut Ctx) {
        let Some(r) = self.call() else { return };
        if c.era == r.hearer || i > 2 { return; }
        if i != r.answer {
            c.sfx(Sfx::ErrorTone);
            let line = nth(&PHONE_WRONG, self.phone_wrong);
            self.phone_wrong = self.phone_wrong.wrapping_add(1);
            for era in [Era::Curator, Era::Archivist] { c.toast_in(era, line); }
            return;
        }
        let full = r.full();
        self.round += 1;
        c.sfx(Sfx::Success);
        for era in [Era::Curator, Era::Archivist] { c.toast_in(era, full.clone()); }
        if self.round < 3 { self.note_call(c); return; }
        self.phone_done = true;
        c.solved("E3.2");
        c.give(Era::Archivist, Item::FuseKey);
        c.say("Password accepted. A fuse has dropped out of the 1994 telephone.");
        self.both_tracks_done(c);
    }

    fn fuse(&mut self, c: &mut Ctx) {
        if self.fuse_on { c.toast("The fuse is in. Please do not admire it with your fingers."); return; }
        if !self.phone_done { c.toast("One fuse short. The telephone may know something about it."); return; }
        if !self.aperture_open { c.toast("The vault wants moonlight first. The aperture is still shut."); return; }
        if self.seal.active() { c.toast("Set the shutters on the shared blueprint before fitting the fuse."); return; }
        c.take(Era::Archivist, Item::FuseKey);
        self.fuse_on = true;
        c.sfx(Sfx::PowerUp);
        c.say("The Symbol Vault is awake. One of you sees. The other presses.");
        let rule = "Eight correct presses. The symbol is shown in one era and pressed in the other, then the roles swap. The keys move every time.";
        c.note(Era::Curator, "The Symbol Vault", format!("{rule} My dial shows the symbol when 1994 must press."), VAULT_GLYPHS.to_vec());
        c.note(Era::Archivist, "The Symbol Vault", format!("{rule} My monitor shows the symbol when 1924 must press."), VAULT_GLYPHS.to_vec());
    }

    fn press_key(&mut self, i: u8, c: &mut Ctx) -> bool {
        if !self.fuse_on { c.toast("The key is unpowered, though it appreciates the attention."); return false; }
        if c.era != self.presser() { c.toast(format!("Patience, please. The vault is expecting {}.", self.presser().year())); return false; }
        c.sfx(Sfx::VaultPress);
        if self.grid[i as usize] != self.target {
            c.sfx(Sfx::Sputter);
            c.toast(nth(&VAULT_WRONG, self.vault_wrong));
            self.vault_wrong = self.vault_wrong.wrapping_add(1);
            self.reshuffle(false, Some(i));
            if self.deadline.is_none() && !c.relaxed { self.deadline = Some(c.t + VAULT_MS); }
            return false;
        }
        self.hits += 1;
        if self.hits >= VAULT_HITS {
            self.done = true;
            self.deadline = None;
            c.sfx(Sfx::VaultOpen);
            c.solved("E3.3");
            c.say("The vault is open. I am, within regulations, proud of you both.");
            return true;
        }
        self.reshuffle(true, Some(i));
        self.deadline = if c.relaxed { None } else { Some(c.t + VAULT_MS) };
        c.sfx(Sfx::Success);
        let next = self.presser();
        c.toast_in(next, format!("{} of {VAULT_HITS}. Your turn to press.", self.hits));
        c.toast_in(next.other(), format!("{} of {VAULT_HITS}. Your turn to describe.", self.hits));
        false
    }

    fn tick(&mut self, c: &mut Ctx) {
        if !self.deadline.is_some_and(|d| c.t >= d) { return; }
        self.hits = 0;
        self.deadline = None;
        self.reshuffle(true, None);
        c.sfx(Sfx::SlideWhistle);
        let line = nth(&VAULT_LATE, self.vault_late);
        self.vault_late = self.vault_late.wrapping_add(1);
        for era in [Era::Curator, Era::Archivist] { c.toast_in(era, line); }
    }

    pub fn panel(&self, era: Era, id: PropId) -> Option<Panel> {
        if !Self::here(era, id) { return None; }
        let text = |s: &str| PItem::Text(s.into());
        let (title, items) = match id {
            PropId::DomeFloor => {
                let cell = |i: u8, name: &str| GlyphCell::new(self.sky[i as usize], format!("{name}: {}", self.sky[i as usize].name()));
                let mut v = vec![PItem::Glyphs(vec![cell(self.inner, "Inner ring"), cell(self.outer, "Outer ring")])];
                v.push(text(if self.aperture_open { "Moonlight falls exactly where it was told to." }
                    else if self.inner == self.outer { "Both rings cast the same shadow. Economical, but the dome expects two." }
                    else { "Two shadows, cast by the brass rings. Which two the dome wants is not written here." }));
                ("Dome Floor", v)
            }
            PropId::Projector => {
                let loaded: Vec<usize> = (0..3).filter(|i| self.slide_on[*i]).collect();
                let count = |j: usize| loaded.iter().filter(|i| self.slides[**i][j]).count();
                let mut v = Vec::new();
                if loaded.is_empty() { v.push(text("The lamp is on and nothing is in front of it. Load a slide.")); } else {
                    let names: Vec<String> = loaded.iter().map(|i| (i + 1).to_string()).collect();
                    v.push(text(&format!("Loaded: slide {}. Below each icon: how many of the loaded slides show it.", names.join(" + "))));
                    v.push(PItem::Glyphs(self.slide_glyphs(|j| count(j) > 0).into_iter().map(|g| {
                        let n = self.sky.iter().position(|s| *s == g).map_or(0, count);
                        GlyphCell { lit: n == loaded.len(), ..GlyphCell::new(g, format!("{}: {n} of {}", g.name(), loaded.len())) }
                    }).collect()));
                }
                v.push(text("Operator's note: \"The two icons on EVERY one of the three slides must overlap the lens. The rings that do it are not in this decade.\""));
                ("Overhead Projector", v)
            }
            PropId::Phone => {
                if !self.on_phone[era.idx()] || self.phone_done { return None; }
                let Some(r) = self.call() else {
                    return Some(Panel { title: "Telephone".into(), items: vec![text(&format!("It is ringing in {}. Somebody there should lift the receiver.", era.other().year()))] });
                };
                let mut v = vec![text(&format!("Message {} of 3", self.round + 1))];
                if era == r.hearer {
                    v.push(PItem::Big(format!("\"{}\"", r.opening)));
                    v.push(text(&format!("Secretary's note: {}", r.note)));
                    v.push(text("The ending is on the other telephone. Do read both of these aloud."));
                } else {
                    v.push(text("You hear only endings. Your partner has the beginning, and a note. Which ending belongs?"));
                    v.push(PItem::Buttons(r.options.iter().enumerate().map(|(i, o)| PButton::new(i as u8, None, o.clone())).collect()));
                }
                ("Telephone", v)
            }
            PropId::VaultMonitor | PropId::VaultDial => {
                if !self.vault_live() { return None; }
                let mut v = vec![PItem::Big(format!("{} of {VAULT_HITS}", self.hits))];
                match self.target_for(era) {
                    Some(g) => { v.push(PItem::Glyphs(vec![GlyphCell::new(g, g.name())])); v.push(text(&format!("{} must press this symbol. Describe it briskly.", era.other().year()))); }
                    None => v.push(text(&format!("Blank. {} can see the symbol. You press the key.", era.other().year()))),
                }
                (if era == Era::Curator { "Vault Dial" } else { "Vault Monitor" }, v)
            }
            _ => return None,
        };
        Some(Panel { title: title.into(), items })
    }

    pub fn label(&self, era: Era, id: PropId) -> String {
        if !Self::here(era, id) { return String::new(); }
        match id {
            PropId::OrreryInner => "Orrery, inner ring (right-click turns back)".into(),
            PropId::OrreryOuter => "Orrery, outer ring (right-click turns back)".into(),
            PropId::DomeFloor => "Shadows on the dome floor".into(),
            PropId::Pigeon => if self.aperture_open { "Pigeon, retired" } else { "Pigeon, on duty" }.into(),
            PropId::VaultDial => "Vault dial".into(),
            PropId::Slide(i) => format!("Star slide {}{}", i + 1, if self.slide_on[i as usize] { " (on the projector)" } else { "" }),
            PropId::Projector => "Overhead projector".into(),
            PropId::DishControl => "Satellite dish control".into(),
            PropId::VaultMonitor => "Vault monitor".into(),
            PropId::Fusebox => if self.fuse_on { "Fusebox, humming" } else { "Fusebox, one fuse short" }.into(),
            PropId::Phone => if self.on_phone[era.idx()] { "Telephone, off the hook" } else { "Telephone" }.into(),
            PropId::VaultKey(i) => if self.fuse_on { format!("Vault key: {}", self.grid[i as usize].name()) } else { "Vault key, unpowered".into() },
            _ => String::new(),
        }
    }

    pub fn active(&self, era: Era, id: PropId) -> bool {
        if !Self::here(era, id) || self.done { return false; }
        match id {
            PropId::OrreryInner | PropId::OrreryOuter | PropId::DomeFloor => !self.aperture_open,
            PropId::Slide(i) => !self.aperture_open && !self.slide_on[i as usize],
            PropId::Projector => !self.aperture_open && self.slide_on != [false; 3],
            PropId::DishControl => !self.aperture_open && self.slide_on == [true; 3],
            PropId::Phone => !self.phone_done && (!self.on_phone[era.idx()] || self.call().is_some()),
            PropId::Fusebox => self.aperture_open && self.phone_done && !self.seal.active() && !self.fuse_on,
            PropId::VaultMonitor | PropId::VaultDial => self.target_for(era).is_some(),
            PropId::VaultKey(_) => self.vault_live() && era == self.presser(),
            _ => false,
        }
    }

    pub fn objective(&self, era: Era) -> String {
        if self.seal.active() { return self.seal.objective(era); }
        if self.done { return "The vault is open. Do step back.".into(); }
        let a = era == Era::Curator;
        if self.fuse_on {
            return if era == self.presser() { format!("Vault, {} of {VAULT_HITS}: ask your partner which symbol, then press that key.", self.hits) }
                else { format!("Vault, {} of {VAULT_HITS}: read the symbol on your {} aloud.", self.hits, if a { "dial" } else { "monitor" }) };
        }
        if self.aperture_open && self.phone_done { return if a { "The vault needs power. That is a 1994 sort of problem." } else { "Fit the new fuse in the fusebox." }.into(); }
        let mut v = Vec::new();
        if !self.aperture_open {
            v.push(if a { "Turn the orrery rings so their two shadows match what 1994 describes." }
                else if self.slide_on != [true; 3] { "Load all three star slides and study the projector." }
                else { "Find the two icons on every slide, tell 1924, then press the dish control." });
        }
        if !self.phone_done {
            v.push(match self.call() {
                Some(r) if r.hearer == era => "Telephone: read the opening and the secretary's note aloud.",
                Some(_) => "Telephone: ask how the sentence begins, then choose its ending.",
                None if self.on_phone[era.idx()] => "The telephone is ringing at the other end. Somebody should answer.",
                None => "Lift the telephone. It takes two.",
            });
        }
        v.join("\n")
    }

    pub fn solve(&self, _inv: &[Vec<Item>; 2]) -> Option<(Era, Action)> {
        if let Some(step) = self.seal.solve() { return Some(step); }
        if self.done { return None; }
        self.solve_sky().or_else(|| self.solve_phone()).or_else(|| Some(self.solve_vault()))
    }
    fn solve_sky(&self) -> Option<(Era, Action)> {
        if self.aperture_open { return None; }
        if let Some(i) = self.slide_on.iter().position(|on| !on) { return Some((Era::Archivist, Action::Click(PropId::Slide(i as u8)))); }
        let [a, b] = self.pair();
        // Forward steps needed for each ring; take whichever assignment is the shorter.
        let fwd = |from: u8, to: u8| (to + 8 - from) % 8;
        let cost = |f: u8| f.min(8 - f);
        let (x, y) = [(a, b), (b, a)].map(|(i, o)| (fwd(self.inner, i), fwd(self.outer, o))).into_iter().min_by_key(|(i, o)| cost(*i) + cost(*o))?;
        let (ring, f) = if x != 0 { (PropId::OrreryInner, x) } else if y != 0 { (PropId::OrreryOuter, y) } else { return Some((Era::Archivist, Action::Click(PropId::DishControl))) };
        Some((Era::Curator, if f <= 4 { Action::Click(ring) } else { Action::Alt(ring) }))
    }
    fn solve_phone(&self) -> Option<(Era, Action)> {
        if self.phone_done { return None; }
        for era in [Era::Curator, Era::Archivist] { if !self.on_phone[era.idx()] { return Some((era, Action::Click(PropId::Phone))); } }
        self.call().map(|r| (r.hearer.other(), Action::Button(PropId::Phone, r.answer)))
    }
    fn solve_vault(&self) -> (Era, Action) {
        if !self.fuse_on { return (Era::Archivist, Action::Click(PropId::Fusebox)); }
        (self.presser(), Action::Click(PropId::VaultKey(self.target_key().unwrap_or(0))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Era::{Archivist as B, Curator as A};

    fn game(seed: u64) -> Game { let mut g = Game::new(seed); g.chapter = Chapter::Observatory; g }
    /// Apply at `g.now + dt`, checking invariants that must hold for every action.
    fn go(g: &mut Game, dt: u64, era: Era, action: Action) -> Vec<Effect> {
        let relaxing = matches!(action, Action::SetRelaxed(_));
        let fx = g.apply(&Stamped { t: g.now.max(1) + dt, era, action });
        for e in &fx { if let Effect::Say(s) | Effect::Toast { text: s, .. } = e { assert!(s.chars().count() <= 80, "too long: {s}"); } }
        assert!(g.obs.inner < 8 && g.obs.outer < 8);
        let mut sorted = g.obs.grid; sorted.sort_by_key(|x| *x as u8);
        let mut all = VAULT_GLYPHS; all.sort_by_key(|x| *x as u8);
        assert_eq!(sorted, all);
        assert!(!g.relaxed || relaxing || g.obs.deadline.is_none());
        fx
    }
    fn click(g: &mut Game, era: Era, id: PropId) -> Vec<Effect> { go(g, 50, era, Action::Click(id)) }
    fn finish(g: &mut Game) {
        for n in 0.. {
            assert!(n < 100, "stuck: {:?}", g.obs);
            let Some((era, a)) = g.solve() else { break };
            if let Action::Click(p) = &a { assert!(g.panel(era, *p).is_none(), "{p:?} would open a panel instead of clicking"); }
            if let Action::Button(p, _) = &a { assert!(g.panel(era, *p).is_some()); }
            if let Action::Click(p) | Action::Alt(p) | Action::Button(p, _) = &a { assert!(g.active(era, *p), "{p:?} should be highlighted"); }
            let before = g.obs.clone();
            go(g, 200, era, a);
            assert_ne!(before, g.obs, "solver action did nothing");
        }
        assert_eq!(g.chapter, Chapter::Victory);
    }
    /// Play until the vault is powered.
    fn to_vault(seed: u64) -> Game { let mut g = game(seed); while !g.obs.fuse_on { let (e, a) = g.solve().unwrap(); go(&mut g, 10, e, a); } g }
    fn right_key(g: &Game) -> PropId { PropId::VaultKey(g.obs.target_key().unwrap()) }
    fn wrong_key(g: &Game) -> PropId { PropId::VaultKey((g.obs.target_key().unwrap() + 1) % 6) }
    fn has(fx: &[Effect], id: &str) -> bool { fx.contains(&Effect::Solved(id.into())) }
    fn heard(fx: &[Effect], s: Sfx) -> bool { fx.iter().any(|e| matches!(e, Effect::Sfx { sfx, .. } if *sfx == s)) }
    fn every_prop() -> Vec<PropId> {
        use PropId::*;
        let mut v = vec![OrreryInner, OrreryOuter, DomeFloor, Pigeon, VaultDial, Projector, DishControl, VaultMonitor, Fusebox, Phone, ExitLever, Tube, Portrait];
        v.extend((0..5).map(Slide)); v.extend((0..8).map(VaultKey)); v.extend([Slide(255), VaultKey(255)]);
        v
    }

    #[test]
    fn solvable_and_deterministic() {
        for seed in 0..300 {
            let (mut g, mut h) = (game(seed), game(seed));
            finish(&mut g);
            finish(&mut h);
            assert_eq!(g, h);
        }
    }
    #[test]
    fn both_track_orders() {
        for seed in 0..300 {
            let mut g = game(seed);
            while let Some((e, a)) = g.obs.solve_phone() { go(&mut g, 10, e, a); }
            assert!(g.obs.phone_done && !g.obs.aperture_open && g.inv[1] == [Item::FuseKey]);
            click(&mut g, B, PropId::Fusebox);
            assert!(!g.obs.fuse_on && g.inv[1] == [Item::FuseKey], "fuse must wait for the aperture");
            finish(&mut g);

            let mut g = game(seed);
            while let Some((e, a)) = g.obs.solve_sky() { go(&mut g, 10, e, a); }
            assert!(g.obs.aperture_open && !g.obs.phone_done);
            click(&mut g, B, PropId::Fusebox);
            assert!(!g.obs.fuse_on);
            finish(&mut g);
        }
    }
    #[test]
    fn slides_need_all_three() {
        for seed in 0..2000 {
            let o = Observatory::new(seed);
            let shared = |s: &[usize]| (0..8).filter(|j| s.iter().all(|i| o.slides[*i][*j])).count();
            assert_eq!(shared(&[0, 1, 2]), 2);
            for two in [[0, 1], [0, 2], [1, 2]] { assert!(shared(&two) >= 3); }
            assert!(!o.aligned() && o.inner != o.outer);
            assert!(!o.pair().contains(&o.inner) && !o.pair().contains(&o.outer));
        }
    }
    #[test]
    fn dish_accepts_either_order_and_rejects_the_rest() {
        for seed in 0..40 {
            let [a, b] = Observatory::new(Game::new(seed).seed ^ 3).pair();
            for i in 0..8 { for o in 0..8 {
                let mut g = game(seed);
                (g.obs.inner, g.obs.outer) = (i, o);
                let fx = click(&mut g, B, PropId::DishControl);
                let ok = (i, o) == (a, b) || (i, o) == (b, a);
                assert_eq!(g.obs.aperture_open, ok);
                assert_eq!(has(&fx, "E3.1"), ok);
                assert_eq!(heard(&fx, Sfx::Peck), !ok);
                assert_eq!(heard(&fx, Sfx::Coo), ok);
            } }
        }
    }
    #[test]
    fn rings_wrap_both_ways() {
        let mut g = game(4);
        let start = (g.obs.inner, g.obs.outer);
        for p in [PropId::OrreryInner, PropId::OrreryOuter] {
            for _ in 0..8 { click(&mut g, A, p); }
            assert_eq!((g.obs.inner, g.obs.outer), start);
            for _ in 0..3 { go(&mut g, 1, A, Action::Alt(p)); }
            for _ in 0..3 { click(&mut g, A, p); }
            assert_eq!((g.obs.inner, g.obs.outer), start);
        }
    }
    #[test]
    fn phone_lines_are_fair() {
        let mut openings = std::collections::HashSet::new();
        for (opening, note, right, decoys) in LINES {
            assert!(openings.insert(opening));
            assert!(opening.ends_with('—'));
            for e in [right, decoys[0], decoys[1]] { assert!(e.starts_with('—') && e.ends_with('.')); }
            assert!(right != decoys[0] && right != decoys[1] && decoys[0] != decoys[1]);
            // The note may not quote any ending.
            let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| w.len() > 3).map(String::from).collect::<Vec<_>>();
            for e in [right, decoys[0], decoys[1]] { for w in words(e) { assert!(!words(note).contains(&w), "note for {opening} quotes '{w}'"); } }
        }
        for seed in 0..500 {
            let o = Observatory::new(seed);
            assert_eq!(o.rounds.each_ref().map(|r| r.hearer), [A, B, A]);
            for r in &o.rounds {
                let line = LINES.iter().find(|l| l.0 == r.opening).unwrap();
                assert_eq!(r.options[r.answer as usize], line.2);
            }
            assert!(o.rounds[0].opening != o.rounds[1].opening && o.rounds[1].opening != o.rounds[2].opening && o.rounds[0].opening != o.rounds[2].opening);
        }
    }
    #[test]
    fn phone_halves_stay_in_their_era_and_wrong_is_free() {
        for seed in 0..100 {
            let mut g = game(seed);
            click(&mut g, A, PropId::Phone);
            assert!(format!("{:?}", g.panel(A, PropId::Phone)).contains("ringing in 1994"));
            for i in 0..3 { go(&mut g, 1, B, Action::Button(PropId::Phone, i)); }
            assert_eq!(g.obs.round, 0, "nobody may answer before both receivers are up");
            click(&mut g, B, PropId::Phone);
            for n in 0..3u8 {
                let r = g.obs.rounds[n as usize].clone();
                let (hear, pick) = (format!("{:?}", g.panel(r.hearer, PropId::Phone)), format!("{:?}", g.panel(r.hearer.other(), PropId::Phone)));
                assert!(hear.contains(&r.note) && hear.contains(&r.opening) && !pick.contains(&r.note) && !pick.contains(&r.opening));
                for o in &r.options { assert!(pick.contains(o) && !hear.contains(o)); }
                let title = format!("Telephone, call {}", n + 1);
                let entry = |e: Era| g.journal[e.idx()].iter().find(|j| j.title == title).unwrap().text.clone();
                assert!(entry(r.hearer).contains(&r.note) && !entry(r.hearer.other()).contains(&r.note));
                go(&mut g, 1, r.hearer, Action::Button(PropId::Phone, r.answer));
                assert_eq!(g.obs.round, n, "the hearer cannot answer");
                let fx = go(&mut g, 1, r.hearer.other(), Action::Button(PropId::Phone, (r.answer + 1) % 3));
                assert!(heard(&fx, Sfx::ErrorTone) && g.obs.round == n);
                let fx = go(&mut g, 1, r.hearer.other(), Action::Button(PropId::Phone, r.answer));
                assert_eq!(g.obs.round, n + 1);
                assert_eq!(has(&fx, "E3.2"), n == 2);
            }
            assert!(g.obs.phone_done && g.inv[1].contains(&Item::FuseKey));
            finish(&mut g);
        }
    }
    #[test]
    fn vault_shows_the_target_to_one_era_only() {
        for seed in 0..100 {
            let mut g = to_vault(seed);
            assert!(!g.inv[1].contains(&Item::FuseKey));
            assert_eq!(g.obs.deadline, None);
            for n in 0..VAULT_HITS {
                let presser = if n % 2 == 0 { A } else { B };
                let screen = |e: Era| if e == A { PropId::VaultDial } else { PropId::VaultMonitor };
                let shown = |e: Era| g.panel(e, screen(e)).unwrap().items.iter().any(|i| matches!(i, PItem::Glyphs(_)));
                assert!(shown(presser.other()) && !shown(presser));
                let (before, key) = (g.obs.clone(), right_key(&g));
                click(&mut g, presser.other(), key);
                assert_eq!(g.obs, before, "the wrong player is ignored");
                let fx = click(&mut g, presser, key);
                assert_eq!(g.obs.hits, n + 1);
                if n + 1 < VAULT_HITS {
                    assert!(g.obs.target != before.target && g.obs.grid != before.grid && right_key(&g) != key);
                    assert_eq!(g.obs.deadline, Some(g.now + VAULT_MS));
                } else { assert!(has(&fx, "E3.3") && heard(&fx, Sfx::VaultOpen) && g.obs.deadline.is_none() && fx.contains(&Effect::Victory)); }
            }
            assert_eq!(g.chapter, Chapter::Victory);
        }
    }
    #[test]
    fn wrong_key_keeps_hits() {
        let mut g = to_vault(9);
        let key = right_key(&g); click(&mut g, A, key);
        let (before, key) = (g.obs.clone(), wrong_key(&g));
        let fx = click(&mut g, B, key);
        assert!(heard(&fx, Sfx::Sputter) && heard(&fx, Sfx::VaultPress));
        assert_eq!((g.obs.hits, g.obs.target, g.obs.deadline), (1, before.target, before.deadline));
        assert_ne!(g.obs.grid, before.grid);
        finish(&mut g);
    }
    #[test]
    fn timeout_starts_over() {
        let mut g = to_vault(11);
        go(&mut g, VAULT_MS * 9, A, Action::Tick);
        assert_eq!(g.obs.vault_late, 0, "no clock before the first press");
        for era in [A, B, A] { let key = right_key(&g); click(&mut g, era, key); }
        go(&mut g, VAULT_MS - 1, A, Action::Tick);
        assert_eq!(g.obs.hits, 3);
        go(&mut g, 1, A, Action::Tick);
        assert_eq!((g.obs.hits, g.obs.deadline, g.obs.vault_late), (0, None, 1));
        go(&mut g, VAULT_MS * 2, A, Action::Tick);
        assert_eq!(g.obs.vault_late, 1);
        finish(&mut g);
    }
    #[test]
    fn relaxed_mode_has_no_clock() {
        let mut g = to_vault(12);
        // Switching it on halfway cancels a running clock.
        let key = right_key(&g); click(&mut g, A, key);
        assert!(g.obs.deadline.is_some());
        go(&mut g, 1, A, Action::SetRelaxed(true));
        go(&mut g, VAULT_MS * 3, A, Action::Tick);
        assert_eq!((g.obs.hits, g.obs.deadline), (1, None));
        while g.chapter == Chapter::Observatory {
            let key = wrong_key(&g); let era = g.obs.presser(); click(&mut g, era, key);
            assert_eq!(g.obs.deadline, None);
            let (era, a) = g.solve().unwrap();
            go(&mut g, VAULT_MS * 3, era, a);
            go(&mut g, VAULT_MS * 3, A, Action::Tick);
            assert_eq!(g.obs.deadline, None);
        }
        assert_eq!(g.chapter, Chapter::Victory);
    }
    #[test]
    fn nothing_happens_out_of_era() {
        for mut g in [game(5), to_vault(5)] {
            for era in [A, B] { for p in every_prop() {
                if Observatory::here(era, p) { continue; }
                assert!(g.panel(era, p).is_none() && !g.active(era, p) && g.label(era, p).is_empty());
                let before = g.clone();
                for a in [Action::Click(p), Action::Alt(p), Action::Button(p, 0), Action::Text(p, "x".into())] {
                    assert!(go(&mut g, 1, era, a).is_empty());
                    assert_eq!((&g.obs, &g.inv, &g.journal), (&before.obs, &before.inv, &before.journal));
                }
            } }
        }
    }
    #[test]
    fn slides_are_journalled() {
        let mut g = game(8);
        for i in 0..3 { click(&mut g, B, PropId::Slide(i)); }
        for i in 0..3 {
            let e = g.journal[1].iter().find(|j| j.title == format!("Slide {}", i + 1)).unwrap();
            assert_eq!(e.glyphs.len(), g.obs.slides[i].iter().filter(|x| **x).count());
        }
        let Some(PItem::Glyphs(cells)) = g.panel(B, PropId::Projector).unwrap().items.into_iter().find(|i| matches!(i, PItem::Glyphs(_))) else { panic!() };
        assert_eq!(cells.iter().filter(|c| c.lit).count(), 2);
        assert!(g.journal[0].is_empty());
        click(&mut g, A, PropId::OrreryInner);
        assert_eq!(g.journal[0][0].glyphs, g.obs.sky);
    }
    #[test]
    fn fuzz_then_solve() {
        let props = every_prop();
        for seed in 0..60 {
            let (mut g, mut r) = (game(seed), Rng::new(seed ^ 77));
            for n in 0..4000 {
                if g.chapter != Chapter::Observatory { break; }
                let era = if r.below(2) == 0 { A } else { B };
                let p = r.pick(&props);
                let a = match r.below(12) { 0..=6 => Action::Click(p), 7 | 8 => Action::Alt(p), 9 => Action::Button(p, r.below(5) as u8), 10 => Action::Tick,
                    _ => match r.below(8) { 0 => Action::SetRelaxed(r.below(2) == 0), 1 => Action::Text(p, "moon".into()), _ => Action::Button(PropId::Phone, r.below(4) as u8) } };
                let dt = r.below(1500) as u64;
                go(&mut g, dt, era, a);
                for e in [A, B] { g.panel(e, p); g.label(e, p); g.active(e, p); assert!(!g.objective(e).is_empty()); }
                if n % 500 == 0 {
                    let back: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
                    assert_eq!(back, g);
                    finish(&mut g.clone());
                }
            }
            if g.chapter == Chapter::Observatory { finish(&mut g); }
        }
    }
}
