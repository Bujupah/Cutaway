//! The estate's case files: every map and every way to play it. One is open. The rest are designs (docs/CASES.md):
//! they are shown as blueprints in the menu, and neither the game nor the server will start them until `open` is set.
use crate::Glyph;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CaseId { #[default] Tuesday, Sleeper, GullRock, Pigeon, Carousel, Marmalade }

pub struct Case {
    pub id: CaseId,
    pub name: &'static str,
    pub place: &'static str,
    pub years: [&'static str; 2],
    /// Fewest and most players online. Both eras always need somebody.
    pub players: [u8; 2],
    pub chapters: [&'static str; 3],
    pub enigmas: u8,
    pub hook: &'static str,
    /// The idea that makes this case different from the others.
    pub twist: &'static str,
    pub open: bool,
}
/// The most seats any case asks for.
pub const MAX_CREW: usize = 4;

pub const CASES: [Case; 6] = [
    Case { id: CaseId::Tuesday, name: "The Tuesday Protocol", place: "The Horological Estate", years: ["1924", "1994"], players: [2, 4],
        chapters: ["The Study", "The Clocktower", "The Observatory"], enigmas: 14, open: true,
        hook: "The manor has locked itself until its staff learn to communicate. The goose was not consulted.",
        twist: "What you do in 1924 leaves a clue in 1994. Swap notes to get out." },
    Case { id: CaseId::Sleeper, name: "The Midnight Sleeper", place: "Somewhere past Vienna", years: ["1931", "2001"], players: [2, 3],
        chapters: ["The Dining Car", "The Mail Van", "The Engine"], enigmas: 12, open: false,
        hook: "A night train that has been seventy years late since it left.",
        twist: "Shunt a carriage in 1931 and the train in 2001 has always been that way round." },
    Case { id: CaseId::GullRock, name: "Low Tide at Gull Rock", place: "A lighthouse, mostly", years: ["1908", "1978"], players: [2, 4],
        chapters: ["The Boathouse", "The Spiral Stair", "The Lamp Room"], enigmas: 13, open: false,
        hook: "Somebody keeps lighting the lamp. Nobody has worked here since the gulls unionised.",
        twist: "The tide runs opposite ways in each era. When yours is out, theirs is in." },
    Case { id: CaseId::Pigeon, name: "The Grand Pigeon Hotel", place: "Checkout was yesterday", years: ["1955", "2025"], players: [3, 4],
        chapters: ["The Lobby", "The Thirteenth Floor", "The Roof Coop"], enigmas: 15, open: false,
        hook: "Every guest has the same room key. Every pigeon has a better one.",
        twist: "One lift serves both eras. Someone has to ride it, and someone has to hold the door." },
    Case { id: CaseId::Carousel, name: "The Carousel Never Closed", place: "Pier 9, out of season", years: ["1938", "2008"], players: [2, 4],
        chapters: ["The Midway", "The Hall of Mirrors", "The Carousel"], enigmas: 12, open: false,
        hook: "The music stops when somebody confesses. It has been a long summer.",
        twist: "The mirrors show the other era. Stand in the right place and point." },
    Case { id: CaseId::Marmalade, name: "Moonbase Marmalade", place: "Sea of Tranquillity, back door", years: ["1969", "2039"], players: [3, 4],
        chapters: ["The Airlock", "The Greenhouse", "Mission Control"], enigmas: 16, open: false,
        hook: "One small step for the goose. The marmalade was load-bearing.",
        twist: "Every message takes four seconds to arrive. Speak early, or in advance." },
];
impl CaseId {
    pub fn case(self) -> &'static Case { &CASES[self as usize] }
    pub fn seats(self) -> usize { (self.case().players[1] as usize).clamp(2, MAX_CREW) }
}

/// House rules on top of a case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlayMode { #[default] Story, Switcheroo, GooseLoose, Kettle, Hush, Daily }
pub struct ModeInfo { pub id: PlayMode, pub name: &'static str, pub blurb: &'static str, pub glyph: Glyph, pub open: bool }
pub const MODES: [ModeInfo; 6] = [
    ModeInfo { id: PlayMode::Story, name: "Story shift", blurb: "The whole case at your own pace. Wrong answers only cost dignity.", glyph: Glyph::Book, open: true },
    ModeInfo { id: PlayMode::Switcheroo, name: "Switcheroo", blurb: "Every five minutes the clock strikes and everybody swaps eras.", glyph: Glyph::Hourglass, open: false },
    ModeInfo { id: PlayMode::GooseLoose, name: "Goose loose", blurb: "The goose hides one tool per chapter. Follow the honks across the decades.", glyph: Glyph::Goose, open: false },
    ModeInfo { id: PlayMode::Kettle, name: "Beat the kettle", blurb: "The tea is on. Each enigma you solve takes the kettle off the boil.", glyph: Glyph::Flask, open: false },
    ModeInfo { id: PlayMode::Hush, name: "Quiet carriage", blurb: "No chat. Pings, chalk marks and meaningful looks only.", glyph: Glyph::Bell, open: false },
    ModeInfo { id: PlayMode::Daily, name: "Daily shift", blurb: "One seed a day, the same for everyone. Compare times over breakfast.", glyph: Glyph::Sun, open: false },
];
impl PlayMode { pub fn info(self) -> &'static ModeInfo { &MODES[self as usize] } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn catalogue_is_in_order_and_one_case_is_open() {
        for (i, c) in CASES.iter().enumerate() {
            assert_eq!(c.id as usize, i);
            assert!(c.players[0] >= 2 && c.players[0] <= c.players[1] && c.players[1] as usize <= MAX_CREW, "{}", c.name);
            assert_eq!(c.years[1].parse::<u32>().unwrap() - c.years[0].parse::<u32>().unwrap(), 70, "{}", c.name);
        }
        for (i, m) in MODES.iter().enumerate() { assert_eq!(m.id as usize, i); }
        assert_eq!(CASES.iter().filter(|c| c.open).map(|c| c.id).collect::<Vec<_>>(), [CaseId::Tuesday]);
        assert_eq!(MODES.iter().filter(|m| m.open).map(|m| m.id).collect::<Vec<_>>(), [PlayMode::Story]);
    }
}
