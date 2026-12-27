//! Shared vocabulary of the puzzle simulation. No Bevy in `sim/`: it is pure, deterministic Rust.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Era { /// 1924, Player A
    Curator, /// 1994, Player B
    Archivist }
impl Era {
    pub fn other(self) -> Era { match self { Era::Curator => Era::Archivist, Era::Archivist => Era::Curator } }
    pub fn idx(self) -> usize { self as usize }
    pub fn year(self) -> &'static str { match self { Era::Curator => "1924", Era::Archivist => "1994" } }
    pub fn title(self) -> &'static str { match self { Era::Curator => "The Curator", Era::Archivist => "The Archivist" } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Chapter { Study, Clocktower, Observatory, Victory }

/// Every icon in the game. Each is a distinct silhouette: nothing relies on colour alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Glyph {
    Circle, Triangle, Square, Spiral, Wave, Star, Diamond, Cross,
    Bird, Cog, Hourglass, Keyhole, Moth, Crown,
    Sun, Moon, Comet, Planet, Eye, Hand, Key, Goose, Bell, Drop, Flask, Ticket, Fork, Cartridge,
    Lever, Valve, Clock, Phone, Book, Gear, Speaker, Pause, Rook, Knight, Bishop, Arrow, Check, Dot, Dash, Heart, Skull,
}
impl Glyph {
    pub const ALL: [Glyph; 45] = { use Glyph::*; [
        Circle, Triangle, Square, Spiral, Wave, Star, Diamond, Cross, Bird, Cog, Hourglass, Keyhole, Moth, Crown,
        Sun, Moon, Comet, Planet, Eye, Hand, Key, Goose, Bell, Drop, Flask, Ticket, Fork, Cartridge,
        Lever, Valve, Clock, Phone, Book, Gear, Speaker, Pause, Rook, Knight, Bishop, Arrow, Check, Dot, Dash, Heart, Skull] };
    pub fn name(self) -> String { format!("{self:?}") }
}

/// Anything clickable. The same id may exist in both eras (Board, Phone, VaultKey, ExitLever, Blueprint, Goose, Tube).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropId {
    // everywhere
    Blueprint, Tube, ExitLever, Goose,
    // Ch1, 1924
    Portrait, WallClock, Furnace, Dumbwaiter, Crow, Mirror, GrandfatherClock,
    // Ch1, 1994
    CardReader, SootFlue, Breaker(u8), MainSwitch, Printer, Terminal, WallDisplay,
    // Ch2, both / 1924 / 1994
    Board(u8), ChessReset,
    Window, Valve(u8), BoilerPlate, Automaton, Tooth(u8), BellCard, RopeShort, RopeLong,
    Chalkboard, Cylinder(u8), Dispenser(u8), CalcifiedCog, Oscilloscope, SchemBtn(u8), Seismograph, TelegraphDot, TelegraphDash, TelegraphClear,
    // Ch3
    OrreryInner, OrreryOuter, DomeFloor, Pigeon, VaultDial,
    Slide(u8), Projector, DishControl, VaultMonitor, Fusebox,
    Phone, VaultKey(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PingIcon { Look, Press, Wait, NeedCode }
impl PingIcon {
    pub const ALL: [PingIcon; 4] = [PingIcon::Look, PingIcon::Press, PingIcon::Wait, PingIcon::NeedCode];
    pub fn glyph(self) -> Glyph { match self { PingIcon::Look => Glyph::Eye, PingIcon::Press => Glyph::Hand, PingIcon::Wait => Glyph::Hourglass, PingIcon::NeedCode => Glyph::Key } }
    pub fn label(self) -> &'static str { match self { PingIcon::Look => "Look here", PingIcon::Press => "Press / turn", PingIcon::Wait => "Wait", PingIcon::NeedCode => "Need code" } }
}

/// What a player (or the host clock) does. This is the ONLY thing sent over the network.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    /// Direct click on a 3D prop.
    Click(PropId),
    /// Reverse / secondary click (right click).
    Alt(PropId),
    /// Button `id` inside the panel of a prop.
    Button(PropId, u8),
    /// Text submitted in the panel of a prop.
    Text(PropId, String),
    Ping { icon: PingIcon, pos: [f32; 3], prop: Option<PropId> },
    Chat(String),
    /// Index into `QUICK_CHAT`.
    Quick(u8),
    /// Host clock, about 5 per second. Drives timeouts.
    Tick,
    SetRelaxed(bool),
    /// Exit lever window in seconds, 6..=12.
    SetSyncWindow(u8),
}

pub const QUICK_CHAT: [(Glyph, &str); 8] = [
    (Glyph::Eye, "What do you see?"), (Glyph::Check, "Got it!"), (Glyph::Cross, "That's not it."), (Glyph::Hourglass, "One moment."),
    (Glyph::Key, "I need a code."), (Glyph::Hand, "Your turn!"), (Glyph::Lever, "Ready on the lever."), (Glyph::Goose, "I blame the goose."),
];

/// An action with authoritative host time and author. Applying the same list gives the same `Game` everywhere.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stamped { pub t: u64, pub era: Era, pub action: Action }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Item { TicketLeft, TicketRight, BrassCog, MirrorCrank, ValveHandle, Chronokey, TuningFork, ScopeCartridge, EscapeGear, PendulumKey, MemoLeft, FuseKey }
impl Item {
    pub fn glyph(self) -> Glyph { use Item::*; match self { TicketLeft | TicketRight => Glyph::Ticket, BrassCog => Glyph::Cog, MirrorCrank => Glyph::Lever, ValveHandle => Glyph::Valve, Chronokey | PendulumKey | FuseKey => Glyph::Key, TuningFork => Glyph::Fork, ScopeCartridge => Glyph::Cartridge, EscapeGear => Glyph::Gear, MemoLeft => Glyph::Book } }
    pub fn name(self) -> &'static str { use Item::*; match self { TicketLeft => "Ticket, left half", TicketRight => "Ticket, right half", BrassCog => "Brass Cog", MirrorCrank => "Mirror Crank", ValveHandle => "Magnetized Valve Handle", Chronokey => "Brass Chronokey", TuningFork => "Copper Tuning Fork", ScopeCartridge => "Oscilloscope Cartridge", EscapeGear => "Master Escape Gear", PendulumKey => "Pendulum Key", MemoLeft => "Watchmaker's Memo", FuseKey => "Override Fuse" } }
    pub fn blurb(self) -> &'static str { use Item::*; match self {
        TicketLeft => "Four symbols, each with a number of notches. No order given. Typical railway.",
        TicketRight => "Notch counts in punching order. No symbols given. Also typical railway.",
        BrassCog => "Fits something tall that has stopped ticking.",
        MirrorCrank => "For turning a mirror. Vanity not included.",
        ValveHandle => "Extremely magnetic. Keep away from floppies, fillings and regrets.",
        Chronokey => "Opens the attic hatch. Smells faintly of Tuesday.",
        TuningFork => "Hums in 1924, heard in 1994. Post it through the tube.",
        ScopeCartridge => "Slots into the oscilloscope. Do not blow on it. You will anyway.",
        EscapeGear => "It was always free. Try not to think about it.",
        PendulumKey => "Winds the tower bell.",
        MemoLeft => "Half a joke, professionally typed.",
        FuseKey => "The fuse for overriding overrides." } }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry { pub chapter: Chapter, pub title: String, pub text: String, pub glyphs: Vec<Glyph> }

/// Sound cues. `caption()` is shown when SFX captions are on; empty means do not caption.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Sfx {
    UiHover, UiClick, UiBack, PingLook, PingPress, PingWait, PingCode,
    WoodSlide, Clunk, GearTurn, Lever, Switch, Sputter, Success, Solve, ItemGet,
    MatchStrike, Bellows, Steam, PowerUp, Printer, Keys, Floppy, Crt, Tick, ClockChime,
    Wipe, ChessMove, Fizz, Pour, ToothPlink, BellShort, BellLong, Beep, BeepLong, Tube,
    Lens, Peck, Coo, PhoneRing, PhonePick, ErrorTone, VaultPress, VaultOpen,
    Honk, SlideWhistle, Clang, Boing, Thump, PartyHorn, PaperSlap, Fanfare, Babble, Alarm, Birdsong, Buzz,
}
impl Sfx {
    pub fn caption(self) -> &'static str { use Sfx::*; match self {
        UiHover | UiClick | UiBack | Babble | Tick | Keys => "",
        PingLook => "Ping: look here", PingPress => "Ping: press or turn", PingWait => "Ping: wait", PingCode => "Ping: need code",
        WoodSlide => "Wood slides", Clunk => "Heavy clunk", GearTurn => "Brass gear clanks", Lever => "Lever ratchets", Switch => "Switch snaps", Sputter => "Embarrassed sputter",
        Success => "Pleased chime", Solve => "Triumphant chime", ItemGet => "Item jingles", MatchStrike => "Match strikes", Bellows => "Bellows wheeze", Steam => "Steam hisses",
        PowerUp => "Power hums up", Printer => "Dot-matrix chatter", Floppy => "Floppy disk grinds", Crt => "CRT whines", ClockChime => "Clock chimes", Wipe => "Glass squeaks",
        ChessMove => "Chess piece taps", Fizz => "Fizzing", Pour => "Liquid pours", ToothPlink => "Metal tooth plinks", BellShort => "Bell, short", BellLong => "Bell, looong",
        Beep => "Short beep", BeepLong => "Long beep", Tube => "Pneumatic whoosh", Lens => "Lens glides", Peck => "Pigeon pecks lens", Coo => "Pigeon coos smugly",
        PhoneRing => "Phone rings", PhonePick => "Receiver lifts", ErrorTone => "Disappointed tone", VaultPress => "Vault key thunks", VaultOpen => "Vault unbolts",
        Honk => "HONK", SlideWhistle => "Slide whistle", Clang => "Metallic clang", Boing => "Tiny spring boing", Thump => "Pneumatic thump", PartyHorn => "Party horn wheezes",
        PaperSlap => "Soft paper slap", Fanfare => "Golden fanfare", Alarm => "Polite alarm", Birdsong => "Calm birdsong", Buzz => "Fluorescent buzz" } }
}

/// Things that happen as a result of an action. `era: None` means both players perceive it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    Sfx { sfx: Sfx, era: Option<Era> },
    /// Barnaby speaks (both players).
    Say(String),
    /// Short note for one player.
    Toast { era: Era, text: String },
    /// Enigma solved, e.g. "E1.1".
    Solved(String),
    Got { era: Era, item: Item },
    Sent { item: Item },
    ChapterDone(Chapter),
    Ping { from: Era, icon: PingIcon, pos: [f32; 3], prop: Option<PropId> },
    Chat { from: Era, text: String },
    Victory,
}

// ---- Close-up panels: a declarative description, drawn by ui/panel.rs ----
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Panel { pub title: String, pub items: Vec<PItem> }
#[derive(Clone, Debug, PartialEq)]
pub enum PItem {
    /// Paragraph.
    Text(String),
    /// Large display line (clock face, code).
    Big(String),
    /// Row of icons.
    Glyphs(Vec<GlyphCell>),
    /// Row of buttons (wraps).
    Buttons(Vec<PButton>),
    /// Text entry; submits `Action::Text`.
    Input { placeholder: String, max: usize },
    /// Bar trace: heights 0..=100 (seismograph).
    Graph(Vec<u8>),
    /// Monospaced printout / terminal block.
    Mono(String),
}
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphCell { pub glyph: Glyph, /// clockwise degrees
    pub rot: f32, pub caption: String, pub lit: bool }
impl GlyphCell { pub fn new(glyph: Glyph, caption: impl Into<String>) -> Self { Self { glyph, rot: 0.0, caption: caption.into(), lit: true } } }
#[derive(Clone, Debug, PartialEq)]
pub struct PButton { pub id: u8, pub glyph: Option<Glyph>, pub label: String, /// drawn selected
    pub on: bool }
impl PButton { pub fn new(id: u8, glyph: Option<Glyph>, label: impl Into<String>) -> Self { Self { id, glyph, label: label.into(), on: false } } }
