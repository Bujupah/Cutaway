# Cutaway 🪿

**Two Eras. One Brain Cell.**

A puff of soot goes up your chimney in 1924. Seventy years later, it’s a clue in your friend’s fireplace. Welcome to Cutaway, a cozy puzzle game for two to four people, or one person with a very good memory.

[Visit the manor](https://bujupah.github.io/Cutaway/) · [Get the prerelease](https://github.com/Bujupah/Cutaway/releases/tag/v0.2.0) · [Report a bug](https://github.com/Bujupah/Cutaway/issues/new)

| The Study in 1924 | The Study in 1994 |
|:---:|:---:|
| ![A warm study with a gramophone and a fireplace](site/art/study-a.webp) | ![The same study with computers and a tangle of cables](site/art/study-b.webp) |

## Pick your download

**v0.2.0 is a prerelease.** Expect a few loose floorboards. If something goes wrong, tell us your device, what you tried, and what happened.

| Platform | Download | Getting started |
|---|---|---|
| Windows | [x64 ZIP](https://github.com/Bujupah/Cutaway/releases/download/v0.2.0/Cutaway-0.2.0-Windows-x64.zip) | Extract the whole folder and open `Cutaway.exe`. The app is unsigned. |
| macOS | [Universal ZIP](https://github.com/Bujupah/Cutaway/releases/download/v0.2.0/Cutaway-0.2.0-macOS-universal.zip) | Unzip and move Cutaway to Applications. Works on Apple silicon and Intel. [Opening on Mac](#opening-on-mac) |
| Linux | [x86-64 tar.gz](https://github.com/Bujupah/Cutaway/releases/download/v0.2.0/Cutaway-0.2.0-Linux-x86_64.tar.gz) | Extract the archive, open the Cutaway folder and run `./Cutaway`. |
| Android 9+ | [ARM64 test APK](https://github.com/Bujupah/Cutaway/releases/download/v0.2.0/Cutaway-0.2.0-Android-arm64-debug.apk) | Open the debug-signed APK on your device to install. Play in landscape. |
| iOS & iPadOS 16+ | [Xcode kit](https://github.com/Bujupah/Cutaway/releases/download/v0.2.0/Cutaway-0.2.0-iOS-Xcode.zip) | You’ll need a Mac with Xcode. [How to install](#installing-on-iphone-or-ipad) |

Keep the `assets` folder next to the game on Windows and Linux. You’ll find checksums and the raw unsigned IPA on the [release page](https://github.com/Bujupah/Cutaway/releases/tag/v0.2.0).

### Opening on Mac

This build is ad hoc signed and hasn’t been notarized by Apple. Try opening it first. If macOS can’t verify the developer and you trust the download, choose **System Settings → Privacy & Security → Open Anyway**. [Apple’s guide](https://support.apple.com/en-us/102445)

### Installing on iPhone or iPad

1. Unzip the kit on your Mac and open `START HERE.txt`. The game is already built.
2. Connect your device. Open `packaging/Cutaway.xcodeproj`, select your signing team and a unique bundle ID, choose your device, and press **⌘R**.
3. Enable [Developer Mode](https://developer.apple.com/documentation/xcode/enabling-developer-mode-on-a-device) if asked. If iOS says “Untrusted Developer”, go to **Settings → General → VPN & Device Management** and trust only your own developer profile.

With a [free Personal Team](https://developer.apple.com/help/account/basics/about-your-developer-account/), run the same project again after seven days to renew the profile.

## Your first visit

Choose a name once. The little profile button beside Settings lets you change it later.

- **With a friend**, choose **Online → Get a code** and share it. Up to three friends choose **Join** and type it in. Once everybody is ready, some of you become Curators in 1924 and the others Archivists in 1994.
- **On your own**, choose **Local**, pick **The Tuesday Protocol** and press **Begin**. Swap between eras with **Tab** or the hourglass.
- **Take your time.** Try relaxed mode for gentler timing. Solo games and games you host are saved on your device. Choose **Continue** when you come back.

Explore the Study, Clocktower and Observatory. There are 14 puzzles, and the answers change between games. Five more cases are pinned up as [blueprints](docs/CASES.md). They’re locked until the ink dries. Watch for fresh ink on your shared blueprint and leave each other notes on the chalk squares.

## Controls

**On a phone or tablet**, turn the screen sideways. Tap to use an object, hold and release for its second action, drag to look around and pinch to zoom.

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

## Behind the scenes

Curious about how the manor works? The [developer guide](docs/DEVELOP.md) covers builds, tests, networking and packaging. Meet the makers in the [credits](credits.txt).
