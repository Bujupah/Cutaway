//! Colour palettes from the design spec, per chapter and era.
use crate::sim::{Chapter, Era, Glyph};
use bevy::prelude::*;
pub fn hex(h: u32) -> Color { Color::srgb_u8((h >> 16) as u8, (h >> 8) as u8, h as u8) }
/// [structure/floor, walls, secondary, void/background]
#[derive(Clone, Copy)] pub struct Palette { pub floor: u32, pub wall: u32, pub second: u32, pub void: u32, pub accent: u32, pub marker: Glyph }
pub fn palette(c: Chapter, e: Era) -> Palette {
    use Chapter::*; use Era::*;
    let (accent, marker) = match c { Study => (0xE3A535, Glyph::Circle), Clocktower => (0x32CFC0, Glyph::Diamond), _ => (0xF89318, Glyph::Star) };
    let [floor, wall, second, void] = match (c, e) {
        (Study, Curator) => [0x966A3E, 0xEEE093, 0x627962, 0xEDEDED], (Study, Archivist) => [0x556067, 0x8A9495, 0x132025, 0xDFE8E9],
        (Clocktower, Curator) => [0xBD5943, 0xD9CCB5, 0x8F836B, 0xF5C199], (Clocktower, Archivist) => [0x6E7470, 0x272652, 0x75B8A9, 0xC7CBD6],
        (_, Curator) => [0xAB8C65, 0x8F5775, 0xC2B4A8, 0xF4BB54], (_, Archivist) => [0x4E6266, 0x111A1F, 0x7AA59A, 0x8B198E],
    };
    Palette { floor, wall, second, void, accent, marker }
}
