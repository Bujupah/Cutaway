//! Authoritative puzzle state. `Game::apply` is the single entry point; it is deterministic.
mod blueprint;
use blueprint::Seal;
pub mod cases;
pub mod rng;
pub mod study;
pub mod clocktower;
pub mod observatory;
pub mod types;
pub mod wire;
pub use types::*;
pub use cases::{CASES, CaseId, MODES, PlayMode};
use serde::{Deserialize, Serialize};

/// Context handed to chapter code while applying one action.
pub struct Ctx<'a> { pub seed: u64, pub t: u64, pub era: Era, pub relaxed: bool, pub sync_ms: u64, pub chapter: Chapter, pub fx: &'a mut Vec<Effect>, pub inv: &'a mut [Vec<Item>; 2], pub journal: &'a mut [Vec<JournalEntry>; 2] }
impl Ctx<'_> {
    /// Sound both eras hear.
    pub fn sfx(&mut self, sfx: Sfx) { self.fx.push(Effect::Sfx { sfx, era: None }); }
    /// Sound only the acting player hears.
    pub fn sfx_me(&mut self, sfx: Sfx) { let era = self.era; self.sfx_in(era, sfx); }
    pub fn sfx_in(&mut self, era: Era, sfx: Sfx) { self.fx.push(Effect::Sfx { sfx, era: Some(era) }); }
    pub fn say(&mut self, s: impl Into<String>) { self.fx.push(Effect::Say(s.into())); }
    pub fn toast(&mut self, s: impl Into<String>) { let era = self.era; self.toast_in(era, s); }
    pub fn toast_in(&mut self, era: Era, s: impl Into<String>) { self.fx.push(Effect::Toast { era, text: s.into() }); }
    pub fn solved(&mut self, id: &str) { self.fx.push(Effect::Solved(id.into())); self.sfx(Sfx::Solve); }
    pub fn give(&mut self, era: Era, item: Item) { if !self.has(era, item) { self.inv[era.idx()].push(item); self.fx.push(Effect::Got { era, item }); self.sfx_in(era, Sfx::ItemGet); } }
    pub fn has(&self, era: Era, item: Item) -> bool { self.inv[era.idx()].contains(&item) }
    /// Remove an item once it is permanently installed somewhere.
    pub fn take(&mut self, era: Era, item: Item) { self.inv[era.idx()].retain(|i| *i != item); }
    /// Record a clue. Same title updates the existing entry, so calling twice is harmless.
    pub fn note(&mut self, era: Era, title: &str, text: impl Into<String>, glyphs: Vec<Glyph>) {
        let e = JournalEntry { chapter: self.chapter, title: title.into(), text: text.into(), glyphs };
        let j = &mut self.journal[era.idx()];
        match j.iter_mut().find(|x| x.title == e.title && x.chapter == e.chapter) { Some(x) => *x = e, None => j.push(e) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Game {
    /// Missing in saves from before there was a choice.
    #[serde(default)] pub case: CaseId,
    #[serde(default)] pub mode: PlayMode,
    pub seed: u64,
    pub now: u64,
    pub chapter: Chapter,
    pub relaxed: bool,
    pub sync_secs: u8,
    pub study: study::Study,
    pub tower: clocktower::Clocktower,
    pub obs: observatory::Observatory,
    pub inv: [Vec<Item>; 2],
    pub journal: [Vec<JournalEntry>; 2],
    /// Shared chalk stamps on the blueprint (index into `STAMPS`, 0 = blank), wiped per chapter.
    pub stamps: [u8; 8],
    pub goose_honks: u32,
    pub started: u64,
    pub finished: Option<u64>,
}
pub const STAMPS: [Option<Glyph>; 15] = { use Glyph::*; [None, Some(Circle), Some(Triangle), Some(Square), Some(Spiral), Some(Wave), Some(Star), Some(Diamond), Some(Cross), Some(Arrow), Some(Dot), Some(Dash), Some(Moth), Some(Crown), Some(Goose)] };

impl Game {
    pub fn new(seed: u64) -> Self {
        Self { case: CaseId::default(), mode: PlayMode::default(), seed, now: 0, chapter: Chapter::Study, relaxed: false, sync_secs: 6,
            study: study::Study::new(seed ^ 1), tower: clocktower::Clocktower::new(seed ^ 2), obs: observatory::Observatory::new(seed ^ 3),
            inv: default_pair(), journal: default_pair(), stamps: [0; 8], goose_honks: 0, started: 0, finished: None }
    }

    /// Whether this case and mode have left the drawing board.
    pub fn unlocked(&self) -> bool { self.case.case().open && self.mode.info().open }

    /// Apply one action. Never panics on nonsense input: unknown or out-of-place actions are ignored.
    pub fn apply(&mut self, s: &Stamped) -> Vec<Effect> {
        let mut fx = Vec::new();
        if self.now == 0 { self.started = s.t; }
        self.now = self.now.max(s.t);
        match &s.action {
            Action::Ping { icon, pos, prop } => {
                fx.push(Effect::Ping { from: s.era, icon: *icon, pos: *pos, prop: *prop });
                let sfx = match icon { PingIcon::Look => Sfx::PingLook, PingIcon::Press => Sfx::PingPress, PingIcon::Wait => Sfx::PingWait, PingIcon::NeedCode => Sfx::PingCode };
                fx.push(Effect::Sfx { sfx, era: None });
            }
            Action::Chat(t) => { let text: String = t.chars().filter(|c| !c.is_control()).take(120).collect(); if !text.trim().is_empty() { fx.push(Effect::Chat { from: s.era, text }); } }
            Action::Quick(i) => if let Some((_, t)) = QUICK_CHAT.get(*i as usize) { fx.push(Effect::Chat { from: s.era, text: (*t).into() }); },
            Action::SetRelaxed(r) => self.relaxed = *r,
            Action::SetSyncWindow(n) => self.sync_secs = (*n).clamp(6, 12),
            Action::Button(PropId::Blueprint, i @ 0..=7) => if let Some(x) = self.stamps.get_mut(*i as usize) {
                *x = (*x + 1) % STAMPS.len() as u8;
                fx.push(Effect::Sfx { sfx: Sfx::PaperSlap, era: None });
            },
            Action::Click(PropId::Goose) => {
                self.goose_honks += 1;
                fx.push(Effect::Sfx { sfx: Sfx::Honk, era: None });
                match self.goose_honks { 5 => fx.push(Effect::Say("Please stop squeezing the goose. It is on the payroll.".into())), 20 => fx.push(Effect::Say("The goose has filed a grievance. In triplicate.".into())), _ => {} }
            }
            _ => {
                let chapter = self.chapter;
                let mut c = Ctx { seed: self.seed, t: self.now, era: s.era, relaxed: self.relaxed, sync_ms: self.sync_secs as u64 * 1000, chapter, fx: &mut fx, inv: &mut self.inv, journal: &mut self.journal };
                let done = match chapter {
                    Chapter::Study => self.study.apply(&s.action, &mut c),
                    Chapter::Clocktower => self.tower.apply(&s.action, &mut c),
                    Chapter::Observatory => self.obs.apply(&s.action, &mut c),
                    Chapter::Victory => false,
                };
                if done {
                    self.inv = default_pair();
                    self.stamps = [0; 8];
                    fx.push(Effect::ChapterDone(chapter));
                    self.chapter = match chapter { Chapter::Study => Chapter::Clocktower, Chapter::Clocktower => Chapter::Observatory, _ => { self.finished = Some(self.now); fx.push(Effect::Victory); Chapter::Victory } };
                }
            }
        }
        fx
    }

    fn seal(&self) -> &Seal {
        match self.chapter {
            Chapter::Study => &self.study.seal,
            Chapter::Clocktower => &self.tower.seal,
            Chapter::Observatory => &self.obs.seal,
            Chapter::Victory => &Seal::Idle,
        }
    }

    /// Close-up panel for a prop, if clicking it should open one right now. `None` => the click is sent as `Action::Click`.
    pub fn panel(&self, era: Era, id: PropId) -> Option<Panel> {
        if id == PropId::Blueprint {
            let b = self.stamps.iter().enumerate().map(|(i, s)| PButton::new(i as u8, STAMPS[*s as usize], if *s == 0 { "blank" } else { "" })).collect();
            let mut items = self.seal().items(era);
            items.push(PItem::Text("Shared chalk marks  /  Choose a square to change it in both eras.".into()));
            items.push(PItem::Buttons(b));
            return Some(Panel { title: self.seal().title().into(), items });
        }
        match self.chapter { Chapter::Study => self.study.panel(era, id), Chapter::Clocktower => self.tower.panel(era, id), Chapter::Observatory => self.obs.panel(era, id), Chapter::Victory => None }
    }
    /// Player-facing name of a prop (tooltip).
    pub fn label(&self, era: Era, id: PropId) -> String {
        match id { PropId::Blueprint => return self.seal().title().into(), PropId::Goose => return "Clockwork goose".into(), _ => {} }
        match self.chapter { Chapter::Study => self.study.label(era, id), Chapter::Clocktower => self.tower.label(era, id), Chapter::Observatory => self.obs.label(era, id), Chapter::Victory => String::new() }
    }
    /// Whether interacting is currently useful (drives highlight markers; never blocks clicks).
    pub fn active(&self, era: Era, id: PropId) -> bool {
        match id { PropId::Blueprint => return self.seal().active(), PropId::Goose => return false, _ => {} }
        match self.chapter { Chapter::Study => self.study.active(era, id), Chapter::Clocktower => self.tower.active(era, id), Chapter::Observatory => self.obs.active(era, id), Chapter::Victory => false }
    }
    /// One or two short lines: what this player could do next. Shown in the journal.
    pub fn objective(&self, era: Era) -> String {
        match self.chapter { Chapter::Study => self.study.objective(era), Chapter::Clocktower => self.tower.objective(era), Chapter::Observatory => self.obs.objective(era), Chapter::Victory => "Relax. Your shift is over.".into() }
    }
    /// Solver: the next correct action, using full knowledge. Used by tests, autoplay and screenshots.
    pub fn solve(&self) -> Option<(Era, Action)> {
        match self.chapter { Chapter::Study => self.study.solve(&self.inv), Chapter::Clocktower => self.tower.solve(&self.inv), Chapter::Observatory => self.obs.solve(&self.inv), Chapter::Victory => None }
    }
    pub fn progress(&self) -> usize { match self.chapter { Chapter::Study => 0, Chapter::Clocktower => 1, Chapter::Observatory => 2, Chapter::Victory => 3 } }
}
fn default_pair<T>() -> [Vec<T>; 2] { [Vec::new(), Vec::new()] }

#[cfg(test)]
mod tests {
    use super::*;
    /// The whole campaign must be solvable for many seeds, and survive a serde round trip at every step.
    #[test]
    fn campaign_solvable() {
        for seed in 0..200u64 {
            let mut g = Game::new(seed);
            let mut t = 1;
            for step in 0.. {
                assert!(step < 600, "seed {seed} stuck in {:?}", g.chapter);
                let Some((era, action)) = g.solve() else { break };
                t += 200;
                g.apply(&Stamped { t, era, action });
            }
            assert_eq!(g.chapter, Chapter::Victory, "seed {seed}");
            let back: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
            assert_eq!(back, g);
        }
    }
}
