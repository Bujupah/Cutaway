# Developing Cutaway

[Back to the player guide](../README.md) · [Architecture](ARCHITECTURE.md) · [Server](../server/README.md)

## Run locally

To reproduce the prerelease, use the tagged source. This includes the Android build
scripts and the prebuilt iOS signing kit generator.

```sh
git clone --branch v0.2.0 https://github.com/Bujupah/Cutaway.git
cd Cutaway
cargo run --locked
```

Install Rust with rustup and use stable Rust (tested with 1.99). On Linux install
the development packages below first. Bevy takes a while to compile the first time.
For desktop iteration, `cargo run --features dev-dynamic` enables Bevy dynamic linking.
Leave that feature off for distribution so the game runs without local Rust libraries.
Use `cargo run --release` for an optimized game.

## Tests and tools

- `docs/CASES.md` describes every map and mode, including the locked ones.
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
  `cases`, `brief`, `locked`, `online`, `join`, `name` or `lobby` in debug builds. Set `CUTAWAY_LOBBY=1` for a sample room.
- For input checks in debug builds, use `cargo run -- --shot chat.png --review chat --size 844x390 --safe 44,0,44,21`.
  Use `--review replies` to leave the chooser open, or `--ui menu --review settings` to try the settings controls.
  With `VICTORY_AT=60` and `--ui victory`, the `victory`, `scenery` and `finish` review routes test the
  eye toggle and return to the menu. For name checks use `--ui menu --profile-test` with the review routes
  `first`, `register`, `restart`, `edit` and `edited`, in order, starting with an empty test profile.
- `cargo run -- --shot out/x.png --panels --chapter study --size 844x390 --safe 44,0,44,21` photographs every close-up of a
  chapter into `out/` and prints which ones scroll, distort an icon or overflow. Run it after touching `src/ui/panel.rs` or
  a puzzle's text; `--chapter tower` and `--chapter obs` do the others.
- `CUTAWAY_KEYS=1` opens the on-screen keyboard for the mouse too, in debug builds. `--ui menu --review keys` types a join
  code on it, and `--ui menu --review goose` bothers the goose.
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

### Optional local linkers

Cargo reads linker overrides from `.cargo/config.toml`. These settings require
Clang and LLD on Linux or the Rust LLD linker on Windows. The Windows ZIP
script uses the GNU target, so the MSVC setting only affects native MSVC builds.

```toml
[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=-fuse-ld=lld"]

[target.x86_64-pc-windows-msvc]
linker = "rust-lld.exe"
```

For v0.1.0 and v0.2.0, macOS and Windows used `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=4`.
Linux used `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=false`
and `CARGO_PROFILE_RELEASE_OPT_LEVEL=2` with a Debian 12 sysroot.

## Android test APK

On macOS or Linux, set `ANDROID_HOME` to the Android SDK and put JDK 17, Python 3.11+,
FFmpeg and Rust on PATH. Install Android SDK Platform 36, Build Tools 36.0.0, and
NDK 28.2.13676358. Set `ANDROID_NDK_HOME` to override the NDK location.

```sh
rustup target add aarch64-linux-android
python3 packaging/android.py
```

The script writes a debug-signed APK to `releases/` for ARM64 phones running
Android 9 or newer. It uses the local Android debug key for updates. Open the APK
on your phone to install, then play in landscape. Text fields open the game's own
keyboard (`src/ui/keyboard.rs`) on Android, iOS and touch browsers. The system keyboard is never used.

## iOS

Use Xcode, Python 3.11+, FFmpeg and Rust on an Apple silicon Mac.

```sh
rustup target add aarch64-apple-ios aarch64-apple-ios-sim
python3 packaging/ios.py
```

Pass `simulator` or `device` to build just one. The simulator ZIP contains an ARM64
app. The device IPA is unsigned. The Xcode ZIP includes a prebuilt game,
the signing project and instructions in `START HERE.txt`. To sign for development, open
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

## Browser build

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

## Website

GitHub Pages publishes the static files in `site/` under `/Cutaway/`.
Run `python3 -m http.server 8000 --directory site --bind 127.0.0.1` for a local preview.
The website has no dependency on the browser game or server. When cutting a release,
update the versioned download links in `site/index.html` and `README.md`, and verify
the public assets before publishing the links.
