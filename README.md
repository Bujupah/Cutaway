# Cutaway

*Two Eras. One Brain Cell.* A co-op puzzle game in two rooms: the same manor in 1924 and in 1994.
What one player learns or changes, the other one needs.

## Play

```
cargo run --release
```

The first build takes a while (Bevy is large). `cargo run` also works and builds faster.

The same game also runs in a phone or desktop browser. Build it with `python3 packaging/web.py`, start the server, then open `http://127.0.0.1:5925/web/`. Play in landscape. Tap a prop to use it, hold for its second action, drag to orbit, and pinch to zoom.

- First launch asks for a name of up to 20 characters. Your partner sees it in the waiting room.
  The game remembers it on this device. To change it, select the profile icon beside the settings gear.
- **Local**: you play both eras and press Tab to swap. Pick a seed and relaxed mode, then Begin.
- **Online**: type a join code, or *Get a join code* and tell it to your friend. Both of you ready up; the server
  picks who is Curator and who is Archivist, then the game starts after a short countdown. *Same network, no server*
  still shows your address instead (UDP port 5924).

The Study, the Clocktower and the Observatory contain 14 enigmas. Each new game changes the codes and answers.
Once per chapter, new ink appears on the shared blueprint. Compare the two eras' clues to arrange a parade,
balance the lift or line up the observatory shutters. The chalk squares still work for passing notes.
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

Use **+** and **−** in the lower right to zoom in small steps. Select the percentage to reset zoom, pan
and rotation. The eye toggles prop markers. Select an inventory item to read its description.

Open chat to type a message and press Enter or select Send. The speech bubble beside Close opens
quick replies. Selecting one sends it immediately and preserves your draft.
After the finale, use the eye to hide or show your results. Select Main menu to return.

Keys can be changed under Settings, Controls. Text size, contrast, captions, reduced motion and relaxed timing are there too.

## Development

- `docs/ARCHITECTURE.md` explains the code. The rules of the game live in `sim/` and do not depend on Bevy.
- `server/` is the online game server, see its README. `CUTAWAY_SERVER=ws://...` points the game at another one.
  Open `http://127.0.0.1:5925/live` while it is running to watch rooms, players and games in real time.
  The browser build is served at `http://127.0.0.1:5925/web/` after `python3 packaging/pipeline.py`.
- `cargo test --workspace` runs everything, including complete campaigns over a simulated bad network.
- `cargo run -- --playtest [--seed N] [--chapter study|tower|obs] [--menu]` plays the game by itself with real clicks and
  key presses, and fails if something needed cannot be reached.
  Add `--compact` to check the zoom controls and use the on-screen era swap at 844 x 390.
  `--online host` and `--online CODE` do the same for two copies playing together.
  Add `--wait-for-guest` to the host command to test joining before the host enters the manor.
- `cargo run -- --shot out.png [--chapter ...] [--era a|b] [--steps N]` saves a screenshot without opening a window.
  Use `--ui settings --size 844x390 --safe 44,0,44,21` to preview a landscape phone with left, top, right and bottom insets.
  Add `--text-scale 1.5` to check enlarged text. For menu previews use `--ui menu` and set `CUTAWAY_PAGE` to
  `local`, `online`, `name` or `lobby` in debug builds. Set `CUTAWAY_LOBBY=1` for a sample room.
- For input checks in debug builds, use `cargo run -- --shot chat.png --review chat --size 844x390 --safe 44,0,44,21`.
  Use `--review replies` to leave the chooser open, or `--ui menu --review settings` to try the settings controls.
  With `VICTORY_AT=60` and `--ui victory`, the `victory`, `scenery` and `finish` review routes test the
  eye toggle and return to the menu. For name checks use `--ui menu --profile-test` with the review routes
  `first`, `register`, `restart`, `edit` and `edited`, in order, starting with an empty test profile.
- `tools/blender/*.py` regenerate the models in `assets/models`. `credits.txt` lists where everything comes from.

## Desktop releases

On macOS, install the Xcode command line tools and Python 3.11 or newer.
For Windows, extract the universal macOS UCRT build of
[LLVM-MinGW](https://github.com/mstorsjo/llvm-mingw/releases/tag/20261215)
so that `target/llvm-mingw/bin` contains the cross-compiler, or add its bin directory to PATH.

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin x86_64-pc-windows-gnu
python3 packaging/release.py
```

Pass `macos` or `windows` to build just that platform. The script creates versioned ZIPs in
`releases/` and generates native icons from `packaging/Cutaway.png`. The universal Mac
app is ad-hoc signed. The Windows x64 executable is unsigned. Extract the whole Windows
folder so that `assets` stays next to `Cutaway.exe`.

### Linux x86-64

On an x86-64 Linux host with Rust, Python 3.11+, binutils, pkg-config, and the ALSA, Wayland and
udev development packages, run `python3 packaging/release.py linux`. This creates a
tar.gz archive with the executable, models, desktop icon, controls and credits.
Extract the entire archive, then run `./Cutaway` inside its folder.

### iOS

Use Xcode, Python 3.11+, FFmpeg and Rust on an Apple silicon Mac.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
python3 packaging/ios.py
```

Pass `simulator` or `device` to build just one. The simulator ZIP contains an ARM64
app. The device IPA is unsigned. To sign for development, open
`packaging/Cutaway.xcodeproj` after building, choose your team in Signing & Capabilities
and select the intended device. The project signs the prepared app under
`target/ios-pack/`. Rerun the Python script after changing the game or its assets.

For an iOS 27 launch check, use a device or simulator running iOS 27 or later.
An older simulator can reach the menu even if the scene configuration is missing.
The manifest in `packaging/ios.py` names the delegate in `src/bridge/scene.m`,
which connects the primary Bevy window to the iOS scene.

Play in landscape. Tap a prop to use it, hold for half a second and release for its
second action, drag to orbit, or use two fingers to pan and pinch to zoom. Tap the
hourglass at the lower left to swap eras in solo play. Swipe vertically for longer journal entries, chat history, and panels that overflow at larger text sizes.

### Web and phones

The browser build is the mobile web version: touch controls, join codes, and saves in
the browser. Same-network hosting still needs the desktop or native app.

```sh
rustup target add wasm32-unknown-unknown
python3 packaging/web.py
HOST=127.0.0.1 cargo run -p cutaway-server
```

Then open `http://127.0.0.1:5925/web/`. `python3 packaging/pipeline.py` builds the web
game and the server together. The public server runs the Docker image
`ghcr.io/bujupah/cutaway-server`.
