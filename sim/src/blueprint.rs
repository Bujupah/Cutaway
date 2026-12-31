//! A hidden layer of the shared blueprint appears once per chapter.
//! The original chalk squares keep button IDs 0..8. Each seal has its own
//! range so a late panel action cannot change a different puzzle.
use super::*;
use Era::{Archivist, Curator};
use rng::Rng;

const CRESTS: [Glyph; 4] = [Glyph::Moth, Glyph::Crown, Glyph::Key, Glyph::Goose];
// Every three-weight sum is unique.
const WEIGHTS: [u8; 6] = [2, 3, 5, 9, 15, 26];
// Each lever flips its own shutter and the one to its right, if any.
const LEVERS: [u8; 4] = [0b0011, 0b0110, 0b1100, 0b1000];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum Seal {
    #[default]
    Idle,
    Parade {
        order: [u8; 4],
        entry: Vec<u8>,
    },
    Balance {
        weights: [u8; 3],
        entry: Vec<u8>,
    },
    Eclipse {
        sky: u8,
        shutters: u8,
    },
    Solved,
}

fn total(ids: &[u8]) -> u16 {
    ids.iter()
        .filter_map(|&i| WEIGHTS.get(i as usize))
        .map(|&w| u16::from(w))
        .sum()
}

fn sky_cells(bits: u8) -> Vec<GlyphCell> {
    (0..4)
        .map(|i| {
            let glyph = if bits & (1 << i) != 0 {
                Glyph::Sun
            } else {
                Glyph::Moon
            };
            GlyphCell::new(glyph, format!("{}  {}", i + 1, glyph.name()))
        })
        .collect()
}

impl Seal {
    pub fn reveal(&mut self, c: &mut Ctx) {
        if *self != Self::Idle {
            return;
        }
        let mut r = Rng::new(c.seed ^ 0x4250_4c41_4e);
        *self = match c.chapter {
            Chapter::Study => {
                let mut order = [0, 1, 2, 3];
                r.shuffle(&mut order);
                Self::Parade {
                    order,
                    entry: vec![],
                }
            }
            Chapter::Clocktower => {
                let mut ids = [0, 1, 2, 3, 4, 5];
                r.shuffle(&mut ids);
                Self::Balance {
                    weights: [ids[0], ids[1], ids[2]],
                    entry: vec![],
                }
            }
            Chapter::Observatory => {
                let sky = 1 + r.below(14) as u8;
                // Scramble with two or more distinct moves.
                let moves = r.pick(&[3u8, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15]);
                let mut shutters = sky;
                for (i, mask) in LEVERS.iter().enumerate() {
                    if moves & (1 << i) != 0 {
                        shutters ^= mask;
                    }
                }
                Self::Eclipse { sky, shutters }
            }
            Chapter::Victory => return,
        };
        for era in [Curator, Archivist] {
            c.toast_in(era, "New ink on the shared blueprint. Compare both copies.");
            let glyphs = match self {
                Self::Eclipse { sky, .. } if era == Curator => {
                    sky_cells(*sky).iter().map(|g| g.glyph).collect()
                }
                _ => vec![],
            };
            c.note(era, self.title(), self.clue(era), glyphs);
        }
    }

    pub fn active(&self) -> bool {
        !matches!(self, Self::Idle | Self::Solved)
    }

    pub fn title(&self) -> &'static str {
        match self {
            Self::Parade { .. } => "The Brass Parade",
            Self::Balance { .. } => "Going Up",
            Self::Eclipse { .. } => "A Private Eclipse",
            _ => "Shared Blueprint",
        }
    }

    fn clue(&self, era: Era) -> String {
        match self {
            Self::Parade { order, .. } => {
                let [a, b, c, d] = order.map(|i| CRESTS[i as usize].name());
                if era == Curator {
                    format!("Read both pairs to 1994. {c} marches just before {d}. {a} marches just before {b}.")
                } else {
                    format!("{b} marches just before {c}. Ask 1924 for the other pairs, then choose all four in order.")
                }
            }
            Self::Balance { weights, .. } if era == Archivist =>
                format!("Lift manifest: {} kg, including the goose. Tell 1924 the total to balance.", total(weights)),
            Self::Balance { .. } =>
                "Ask 1994 for the lift load. Hang exactly three different weights to match it.".into(),
            Self::Eclipse { .. } if era == Curator =>
                "Read the sky from left to right to 1994. Their shutters must match this pattern.".into(),
            Self::Eclipse { .. } =>
                "Match the sky in 1924. Each lever flips its shutter and the next one to the right. Lever 4 flips only itself.".into(),
            _ => String::new(),
        }
    }

    pub fn objective(&self, era: Era) -> String {
        format!("Shared blueprint / {}\n{}", self.title(), self.clue(era))
    }

    pub fn items(&self, era: Era) -> Vec<PItem> {
        if !self.active() {
            return vec![];
        }
        let mut items = vec![PItem::Text(self.clue(era))];
        match self {
            Self::Parade { entry, .. } if era == Archivist => {
                let buttons = CRESTS
                    .iter()
                    .enumerate()
                    .map(|(i, &glyph)| {
                        let place = entry.iter().position(|&n| n as usize == i);
                        let mut b = PButton::new(
                            10 + i as u8,
                            Some(glyph),
                            place.map_or_else(
                                || glyph.name(),
                                |n| format!("{}. {}", n + 1, glyph.name()),
                            ),
                        );
                        b.on = place.is_some();
                        b
                    })
                    .collect();
                items.push(PItem::Buttons(buttons));
                items.push(PItem::Buttons(vec![PButton::new(14, None, "Clear order")]));
            }
            Self::Balance { entry, .. } if era == Curator => {
                items.push(PItem::Text(format!(
                    "{} of 3 weights attached   /   {} kg",
                    entry.len(),
                    total(entry)
                )));
                items.push(PItem::Buttons(
                    WEIGHTS
                        .iter()
                        .enumerate()
                        .map(|(i, w)| {
                            let mut b = PButton::new(20 + i as u8, None, format!("{w} kg"));
                            b.on = entry.contains(&(i as u8));
                            b
                        })
                        .collect(),
                ));
            }
            Self::Eclipse { sky, shutters } => {
                items.push(PItem::Glyphs(sky_cells(if era == Curator {
                    *sky
                } else {
                    *shutters
                })));
                if era == Archivist {
                    items.push(PItem::Buttons(
                        (0..4)
                            .map(|i| PButton::new(30 + i, None, format!("Lever {}", i + 1)))
                            .collect(),
                    ));
                }
            }
            _ => {}
        }
        items
    }

    /// Returns true only on the transition to solved.
    pub fn press(&mut self, id: u8, c: &mut Ctx) -> bool {
        let solved = match (&mut *self, c.era, id) {
            (Self::Parade { entry, .. }, Archivist, 14) => {
                entry.clear();
                c.sfx_me(Sfx::Wipe);
                return false;
            }
            (Self::Parade { order, entry }, Archivist, 10..=13) => {
                let index = id - 10;
                if entry.contains(&index) {
                    return false;
                }
                entry.push(index);
                c.sfx_me(Sfx::PaperSlap);
                if entry.len() < 4 {
                    return false;
                }
                if entry != order {
                    entry.clear();
                    c.sfx_me(Sfx::Sputter);
                    c.toast("The parade has marched into a wall. Check the three pairs.");
                    return false;
                }
                "E1.5"
            }
            (Self::Balance { weights, entry }, Curator, 20..=25) => {
                let index = id - 20;
                c.sfx_me(Sfx::Clunk);
                if entry.contains(&index) {
                    entry.retain(|&x| x != index);
                    return false;
                }
                entry.push(index);
                if entry.len() < 3 {
                    return false;
                }
                let load = total(entry);
                if load != total(weights) {
                    entry.clear();
                    c.sfx_me(Sfx::Sputter);
                    c.toast(format!(
                        "{load} kg. The lift disagrees. Try three other weights."
                    ));
                    return false;
                }
                "E2.5"
            }
            (Self::Eclipse { sky, shutters }, Archivist, 30..=33) => {
                *shutters ^= LEVERS[(id - 30) as usize];
                c.sfx_me(Sfx::Lens);
                if shutters != sky {
                    return false;
                }
                "E3.4"
            }
            _ => return false,
        };
        *self = Self::Solved;
        c.solved(solved);
        true
    }

    pub fn solve(&self) -> Option<(Era, Action)> {
        let (era, button) = match self {
            Self::Parade { order, entry } => (
                Archivist,
                if order.starts_with(entry) {
                    10 + order[entry.len()]
                } else {
                    14
                },
            ),
            Self::Balance { weights, entry } => {
                // Unhook a stray weight before adding a missing one.
                let id = entry
                    .iter()
                    .find(|i| !weights.contains(i))
                    .or_else(|| weights.iter().find(|i| !entry.contains(i)))?;
                (Curator, 20 + id)
            }
            Self::Eclipse { sky, shutters } => {
                (Archivist, 30 + (sky ^ shutters).trailing_zeros() as u8)
            }
            _ => return None,
        };
        Some((era, Action::Button(PropId::Blueprint, button)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PropId::Blueprint;

    fn act(g: &mut Game, era: Era, action: Action) -> Vec<Effect> {
        g.apply(&Stamped {
            era,
            action,
            t: g.now + 50,
        })
    }

    fn at_seal(chapter: Chapter, seed: u64) -> Game {
        let mut g = Game::new(seed);
        g.chapter = chapter;
        for _ in 0..100 {
            if g.seal().active() {
                return g;
            }
            let (era, action) = g.solve().unwrap();
            act(&mut g, era, action);
            assert_eq!(g.chapter, chapter);
        }
        panic!("never reached blueprint");
    }

    #[test]
    fn shared_stamps_private_clues_and_recovery() {
        for (chapter, player, first, id) in [
            (Chapter::Study, Archivist, 10, "E1.5"),
            (Chapter::Clocktower, Curator, 20, "E2.5"),
            (Chapter::Observatory, Archivist, 30, "E3.4"),
        ] {
            for seed in 0..30 {
                let mut g = at_seal(chapter, seed);
                let initial = g.seal().clone();
                let has_key = |era, id| {
                    g.panel(era, Blueprint).unwrap().items.iter().any(|item|
                    matches!(item, PItem::Buttons(keys) if keys.iter().any(|b| b.id == id)))
                };
                assert!(has_key(player, first) && !has_key(player.other(), first));
                assert!(has_key(player, 0) && has_key(player.other(), 0));
                assert_ne!(g.objective(player), g.objective(player.other()));
                for era in [Curator, Archivist] {
                    assert!(
                        g.journal[era.idx()]
                            .iter()
                            .any(|n| n.title == initial.title())
                    );
                }
                act(&mut g, player.other(), Action::Button(Blueprint, first));
                act(&mut g, player, Action::Button(Blueprint, 255));
                act(&mut g, player, Action::Button(Blueprint, 0));
                assert_eq!(g.stamps[0], 1);
                assert_eq!(*g.seal(), initial);

                // Deliberately submit a wrong permutation or triple, or move a shutter.
                let wrong = match initial.clone() {
                    Seal::Parade { order, .. } => {
                        order.into_iter().rev().map(|i| first + i).collect()
                    }
                    Seal::Balance { weights, .. } => (0..6)
                        .filter(|i| !weights.contains(i))
                        .map(|i| first + i)
                        .collect(),
                    Seal::Eclipse { .. } => vec![first],
                    _ => unreachable!(),
                };
                for key in wrong {
                    act(&mut g, player, Action::Button(Blueprint, key));
                }
                assert!(g.seal().active());
                if chapter != Chapter::Observatory {
                    assert_eq!(*g.seal(), initial);
                    act(&mut g, player, Action::Button(Blueprint, first + 1));
                }
                let mut solved = 0;
                for _ in 0..8 {
                    g = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
                    if !g.seal().active() {
                        break;
                    }
                    let (era, action) = g.solve().unwrap();
                    assert_eq!(era, player);
                    let effects = act(&mut g, era, action);
                    solved += effects
                        .iter()
                        .filter(|e| **e == Effect::Solved(id.into()))
                        .count();
                }
                assert_eq!(solved, 1);
                assert_eq!(*g.seal(), Seal::Solved);
                assert!(act(&mut g, player, Action::Button(Blueprint, first)).is_empty());
                assert_eq!(g.stamps[0], 1);
            }
        }
    }

    #[test]
    fn gates_do_not_consume_items_or_start_timers() {
        let mut g = at_seal(Chapter::Study, 1);
        act(&mut g, Archivist, Action::Click(PropId::ExitLever));
        assert!(g.study.handle_fitted);
        assert!(!g.study.levers_live());
        let mut g = at_seal(Chapter::Clocktower, 1);
        act(&mut g, Curator, Action::Click(PropId::ExitLever));
        assert!(!g.tower.elevator_open && g.tower.levers == [None; 2]);
        let mut g = at_seal(Chapter::Observatory, 1);
        act(&mut g, Archivist, Action::Click(PropId::Fusebox));
        assert!(!g.obs.fuse_on && g.obs.deadline.is_none());
        assert!(g.inv[1].contains(&Item::FuseKey));
    }

    #[test]
    fn old_saves_load_and_each_lift_load_is_unique() {
        let mut old = serde_json::to_value(Game::new(17)).unwrap();
        for k in ["study", "tower", "obs"] {
            old[k].as_object_mut().unwrap().remove("seal");
        }
        for k in ["case", "mode"] { old.as_object_mut().unwrap().remove(k); }
        assert_eq!(serde_json::from_value::<Game>(old).unwrap(), Game::new(17));

        let mut sums = std::collections::HashSet::new();
        for i in 0..6 {
            for j in 0..i {
                for k in 0..j {
                    assert!(sums.insert(total(&[i, j, k])));
                }
            }
        }
    }
}
