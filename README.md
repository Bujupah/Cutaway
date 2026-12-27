# Cutaway

*Two Eras. One Brain Cell.* A co-op puzzle game in two rooms: the same manor in 1924 and in 1994.
What one player learns or changes, the other one needs.

## Play

```
cargo run --release
```

The first build takes a while (Bevy is large). `cargo run` also works and builds faster.

- **New solo game**: you play both eras and press Tab to swap.
- **Host online game**: the lobby shows your address. The game listens on UDP port 5924, so for play over the internet
  that port has to be forwarded to the host.
- **Join online game**: type the host's address.

Three chapters: the Study, the Clocktower and the Observatory. Every new game has different codes and answers.
Solo and hosted games are saved, and the main menu offers to continue.

## Controls

| Action | Mouse and keyboard | Gamepad |
|---|---|---|
| Use a thing | Left click, or arrows + Enter | D-pad/left stick + A |
| Second action (turn the other way, ...) | Right click, or R | X |
| Look around / zoom | Right-drag, A/D, wheel, W/S | Right stick, triggers |
| Reset the view | C | Press right stick |
| Swap era (solo) | Tab | Bumpers |
| Ping a spot | Q | Select |
| Show what is usable | hold H | Press left stick |
| Journal / chat / pause | J / T / P | Y / - / Start |
| Skip a cutscene | Space | A |

Keys can be changed under Settings, Controls. Text size, contrast, captions, reduced motion and relaxed timing are there too.

## Development

- `docs/ARCHITECTURE.md` explains the code. The rules of the game live in `src/sim` and do not depend on Bevy.
- `cargo test` runs everything, including complete campaigns over a simulated bad network.
- `cargo run -- --playtest [--seed N] [--chapter study|tower|obs] [--menu]` plays the game by itself with real clicks and
  key presses, and fails if something needed cannot be reached.
- `cargo run -- --shot out.png [--chapter ...] [--era a|b] [--steps N]` saves a screenshot without opening a window.
- `tools/blender/*.py` regenerate the models in `assets/models`. `credits.txt` lists where everything comes from.
