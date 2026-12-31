# Cutaway: architecture

Asymmetric co-op puzzle game for two to four players in Bevy 0.20.1. One manor, two eras: the Curator (1924, warm) and the
Archivist (1994, cool). Each sees only their own diorama; every lock in one era depends on information or an action in
the other. Three chapters (Study, Clocktower, Observatory), 14 enigmas (5, 5 and 4), an intro and a victory cinematic.
Design rules: no failure penalty (wrong = comedic sputter + instant reset), no soft-locks (nothing is consumed before it
is installed for good), both players always have something to do, nothing relies on colour alone, max 3 flashes/second.

That is the first case, The Tuesday Protocol. The other cases and modes in `sim/src/cases.rs` are locked designs, see
[CASES.md](CASES.md). A room has as many seats as its case allows. Two seats start a game; people who share an era share
its items and journal. `Applied` and `Fx` carry the seat that acted, so chat and pings can show a name.

## Data flow

    click / key / panel button -> Intent{era, action} -> (host stamps time) -> Authoritative(Stamped)
        -> Game::apply (pure, deterministic, sim/src) -> Vec<Effect> -> Fx messages -> audio, HUD, pings, subtitles
    3D visuals never receive events: they are closures `Fn(&Game) -> value` re-evaluated each frame (src/kit.rs).

`sim/src` has no Bevy. Both peers hold an identical `Game` because they apply the same `Stamped` list. Guests get one
serde snapshot on join. Frame order is `core::Flow`: Input -> Net -> Apply -> React.

## Files

| Path | Purpose |
|---|---|
| sim/src/types.rs, lib.rs | vocabulary: Era, PropId, Action, Effect, Item, Sfx, Glyph, Panel; Game |
| sim/src/cases.rs | catalogue of cases and modes, and which ones are open |
| sim/src/wire.rs | messages, join codes and version check shared with the server |
| server/ | online game server: rooms in memory over WebSocket; `/live` is the public dashboard; `/web` is the browser build |
| packaging/web.py, packaging/pipeline.py | mobile web build, then the server that hosts it |
| Dockerfile | linux/amd64 image of the online server, published to GHCR |
| src/online.rs | the game's side of it; both players are `Mode::Join` |
| src/playtest.rs | plays the game through the real input path |
| sim/src/{study,clocktower,observatory}.rs | puzzle logic, text, panels, solver per chapter |
| sim/src/blueprint.rs | Seeded blueprint puzzles, era-specific clues and solver. Button IDs 0 through 7 remain chalk stamps. |
| src/core.rs | Session, AppState, Overlay, messages, authoritative pipeline |
| src/kit.rs | geometry kit and state bindings used by rooms |
| src/rooms/*_a.rs, *_b.rs | dioramas (a = 1924, b = 1994) |
| src/face.rs | rasterises text + glyphs into textures |
| src/bridge/* | camera, input mapping, picking/highlights, pings |
| src/ui/* | theme + widgets, focus nav, HUD, panels, journal, menus, subtitles |
| src/ui/menu/{home,alive,cases,rooms}.rs | front page, its small life, case files, join code and waiting room |
| src/ui/keyboard.rs | on-screen keyboard for touch; `SafeArea::keyboard` moves pages out of its way |
| src/audio.rs | synthesised SFX, music, Barnaby's babble |
| src/net.rs | Lightyear host/join |
| src/intro.rs, victory.rs | cinematics |
| src/shot.rs | headless screenshots (see the header for flags) |
| tools/blender/*.py | scripts that generate assets/models/*.glb |

## Room space

Floor 10 x 10 centred on the origin, top at y = 0, walls 5 high. The camera looks from (+x, +y, +z) towards the corner
where `BackX` (x = -5) and `BackZ` (z = -5) meet; those two walls are what players see. Put clickable props on or near
them, or on low furniture; keep the front (+x / +z) area low so nothing hides behind anything. Players can orbit; walls
that face the camera sink. Interactive props are oversized (at least 0.5 units on screen) and brass/accent coloured.

## Models (assets/models/<name>.glb), base centre at origin, front faces +z, 1 unit = 1 room unit

1924: armchair, bookcase, workbench, globe, gramophone, rug_round, potted_fern, grandfather_body, vanity, desk_victorian, stool, crate, candelabra, telescope, anvil, barrel, coat_stand, crow
1994: crt_monitor, beige_pc, office_desk, office_chair, filing_cabinet, server_rack, dot_matrix_printer, water_cooler, ceiling_light, floppy_box, coffee_mug, dead_plant, cardboard_box, brick_phone, overhead_projector, satellite_dish, trash_can, fan
characters: curator, archivist, goose, pigeon, teapot, lawn_chair

## Working in the swarm

* Edit ONLY the files you own. If you need a change elsewhere, work around it and say so in your report.
* Work in a private copy so half-finished code of others never breaks you:
  `mkdir -p $S/<you> && rsync -a --exclude target --exclude .git /Users/khalilmejdi/Games/Cutaway/ $S/<you>/` where
  S=/private/tmp/claude-501/s/534693265289/scratchpad. Build there with `CARGO_TARGET_DIR=/Users/khalilmejdi/Games/Cutaway/target cargo build`
  (shared dependency cache, so a build takes well under a minute; the lock may make you wait, that is normal).
  The shared target means `target/debug/Cutaway` is overwritten by others: always run with `cargo run -- ...` using the same env, or
  copy the binary to your folder right after building.
* When finished (and at a usable milestone), copy only your own files back into /Users/khalilmejdi/Games/Cutaway.
* Headless screenshots: run with `BEVY_ASSET_ROOT=$PWD` set if you call the binary directly, e.g.
  `BEVY_ASSET_ROOT=$PWD ./Cutaway-mine --shot out.png --chapter study --era a --steps 10`. The CPU is shared by a dozen agents: batch edits, build rarely.
  Details: see src/shot.rs. Look at them with the Read tool and iterate until it genuinely looks good. No windows, please.
* Bevy 0.20 is newer than your memory. Check real APIs in ~/.cargo/registry/src/*/bevy*-0.20.1 (examples are in bevy-0.20.1/examples).
* Do not add dependencies, do not download anything, do not git commit, do not spawn further agents.
* Report in under 150 words: what works, what you verified, what is missing.

## Conventions agreed along the way

* `Glyph::Arrow` points UP at rotation 0; rotation is clockwise degrees (left = -90, right = +90). Breaker/soot directions: 0 = left, 1 = up, 2 = right.
* Vault: use `obs.target_for(era)` (None when that era must not see it), never `obs.target`. `obs.presser()` = whose turn. `obs.round` reaches 3 when finished: never index `rounds[round]` unguarded.
* Study helpers: `ticket_code()`, `soot_marks()`, `crow_half()`, `mirror_half_reflected()`, `levers_live()`. Printer and WallDisplay need one `Click` before their panel exists.
* A panel can become `None` while open (puzzle solved): the panel UI must then close itself.
* Character rigs (named child nodes, identity at rest, game space): people Body/Head/ArmL/ArmR/LegL/LegR; goose Body/Neck>Beak/LegL/LegR/WingL/WingR/WindKey; pigeon Body/Head/WingL/WingR; teapot Body/Lid. Arms and legs swing about X (negative = forward), ArmL +Z / ArmR -Z spreads, Head/Neck Y turns and +X nods, Beak +X opens (0 to 0.4), WindKey spins about local Y. Parts are siblings: move the model root to bob or lean the whole figure.
* Tower helpers: `lit()` (glowing cylinder), `scope_tooth()`, `forehead_button()` (0-based, shown +1), `hymn_ok()`, `to_move()`, `trace()`, `square_name(sq)`, `mirror(sq)`. Six teeth, six schematic buttons. Row 1 is nearest 1994. Read sim/src/*.rs for exact signatures.
* grandfather_body: dial recess centre (0, 2.9), usable radius 0.415, back plane z = 0.22, brass ring front z = 0.355; pendulum space x +-0.27, y 0.97 to 2.2, z -0.19 to +0.26. crt_monitor: screen centre y = 0.65, 0.95 x 0.7, plane z = 0.5 (overlay quad at z = 0.52). overhead_projector bed at y = 0.9. Models have no UVs. The crow's glass eye faces +X/+Z.
