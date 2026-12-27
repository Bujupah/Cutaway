//! What the game and `cutaway-server` say to each other: one JSON message per WebSocket text frame.
//!
//!   player -> server  `Hello`, then one of `Create` / `Join` / `Rejoin`, then `Intent`s
//!   server -> player  `Refused` | `Denied` | `Seat`, then `Snapshot`, then `Applied` for everything the server applies,
//!                     and now and then `Check` so that a diverged player can ask for a fresh snapshot.
use crate::{Action, Era, Game, Stamped};
use serde::{Deserialize, Serialize};

/// Bump when messages change meaning without changing the rules; everything else is caught by `version()`.
const WIRE: u64 = 1;
/// Path of the WebSocket on the server.
pub const PATH: &str = "/play";
pub const DEFAULT_PORT: u16 = 5925;
/// No message is ever larger. A finished game is well below this.
pub const MAX_MESSAGE: usize = 512 * 1024;
/// Both sides give up on a connection that has been silent this long. The server pings more often than that.
pub const SILENCE_SECS: u64 = 15;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ToServer {
    /// Always first. Keep unchanged: every version must be able to read it.
    Hello { version: u64 },
    /// Open a room with this game (new or continued). The sender owns it and plays `era`.
    Create { game: Box<Game>, era: Era },
    /// Take the free seat of a room.
    Join { code: String },
    /// Come back after a lost connection. If the server forgot the room (restart), it is rebuilt from `game`.
    Rejoin { seat: Seat, game: Option<Box<Game>> },
    /// Owner only: leave the lobby and start the clock.
    Begin,
    Intent(Action),
    /// Nothing; the server reads keep-alive frames as this.
    Idle,
    Resync,
    /// After the finale: another shift in the same room. The sender plays `era`.
    Again { game: Box<Game>, era: Era },
}
#[derive(Serialize, Deserialize, Clone, Debug)]
pub enum ToPlayer {
    /// Keep unchanged: every version must be able to read it.
    Refused { version: u64 },
    Denied(Deny),
    Seat(Seat),
    Snapshot { game: Box<Game>, your_era: Era },
    Applied(Stamped),
    Check(u64),
    /// Is the other player connected?
    Partner(bool),
}
/// A player's place in a room, and the proof that it is theirs.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Seat { pub code: String, /// secret of the room, known to its two players
    pub key: String, pub era: Era, pub owner: bool, /// false while the owner is still in the lobby
    pub began: bool }
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deny { NoSuchRoom, Full, ServerFull, TooManyTries, BadGame }
impl Deny {
    pub fn text(self) -> &'static str {
        match self {
            Deny::NoSuchRoom => "There is no game with that code. Check it with your colleague; codes stop working a while after everybody has left.",
            Deny::Full => "That game already has two players. If you just dropped out, wait a few seconds and try again.",
            Deny::ServerFull => "The server is full at the moment. Try again later.",
            Deny::TooManyTries => "Too many wrong codes. Check the code and try again.",
            Deny::BadGame => "The server could not continue this game.",
        }
    }
}

/// Equal only if messages and puzzle rules match. New puzzles or a changed `Game` alter it by themselves.
pub fn version() -> u64 { fingerprint(&Game::new(1959)).rotate_left(7) ^ WIRE }

/// FNV-1a over the serialised game: the same on every platform and build.
pub fn fingerprint(g: &Game) -> u64 {
    serde_json::to_vec(g).unwrap_or_default().iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

/// What a remote player may ask for, with sizes capped. `None` = ignore. The rules (relaxed mode, lever window) are fixed when a game is opened.
pub fn sanitize(a: Action) -> Option<Action> {
    let cut = |t: String, n: usize| t.chars().filter(|c| !c.is_control()).take(n).collect::<String>();
    Some(match a {
        Action::Click(_) | Action::Alt(_) | Action::Button(..) | Action::Quick(_) => a,
        Action::Text(p, t) => Action::Text(p, cut(t, 64)),
        Action::Chat(t) => Action::Chat(cut(t, 120)),
        Action::Ping { icon, pos, prop } if pos.iter().all(|v| v.is_finite()) => Action::Ping { icon, pos: pos.map(|v| v.clamp(-50.0, 50.0)), prop },
        Action::Ping { .. } | Action::Tick | Action::SetRelaxed(_) | Action::SetSyncWindow(_) => return None,
    })
}

const WORDS: [&str; 48] = ["GOOSE", "CLOCK", "BRASS", "MOTH", "CROW", "LEVER", "VALVE", "STEAM", "FLOPPY", "MODEM", "TICKET", "TEAPOT", "COMET", "ORBIT", "PIGEON", "CANDLE",
    "MIRROR", "PISTON", "ROCKET", "BISHOP", "KNIGHT", "ANVIL", "BARREL", "PEDAL", "SPRING", "CHIME", "WHISTLE", "BUTTON", "CACTUS", "MARBLE", "PEPPER", "RIBBON",
    "SAUCER", "TUNNEL", "VELVET", "WALNUT", "ZIPPER", "BISCUIT", "COPPER", "DYNAMO", "FALCON", "GADGET", "HAMMER", "KETTLE", "LANTERN", "MUSTARD", "NAPKIN", "PICKLE"];
/// "GOOSE-VALVE-427": easy to say on the phone, about two million of them.
pub fn code_from(random: u64) -> String {
    let n = WORDS.len() as u64;
    format!("{}-{}-{}", WORDS[(random % n) as usize], WORDS[(random / n % n) as usize], 100 + random / (n * n) % 900)
}
/// Tidy a typed code; None if it cannot be one (so it is an address, or a typo).
pub fn parse_code(text: &str) -> Option<String> {
    let parts: Vec<String> = text.split(|c: char| c == '-' || c.is_whitespace()).filter(|p| !p.is_empty()).map(str::to_uppercase).collect();
    let [a, b, n] = parts.as_slice() else { return None };
    let word = |w: &String| (2..=10).contains(&w.len()) && w.bytes().all(|c| c.is_ascii_uppercase());
    (word(a) && word(b) && n.len() == 3 && n.bytes().all(|c| c.is_ascii_digit())).then(|| parts.join("-"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn codes() {
        for i in 0..5000u64 { let c = code_from(i.wrapping_mul(0x9E37_79B9_7F4A_7C15)); assert_eq!(parse_code(&c), Some(c)); }
        assert_eq!(parse_code("  goose valve 427 ").as_deref(), Some("GOOSE-VALVE-427"));
        for bad in ["", "GOOSE-427", "192.168.1.20", "192.168.1.20:5924", "my-host-1", "a.b-c-123", "localhost"] { assert_eq!(parse_code(bad), None, "{bad}"); }
    }
    #[test] fn games_fit_in_a_message() {
        let mut g = Game::new(3); let mut t = 1;
        while let Some((era, action)) = g.solve() { t += 200; g.apply(&Stamped { t, era, action }); let n = serde_json::to_vec(&g).unwrap().len(); assert!(n < MAX_MESSAGE / 8, "{n}"); }
        assert_eq!(version(), version());
    }
}
