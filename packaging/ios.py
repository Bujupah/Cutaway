"""Create device and simulator releases with Xcode's SDK and Rust on Apple silicon."""
import argparse
import json
import os
from pathlib import Path
import plistlib
import shutil
from subprocess import run
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
VERSION = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
MIN_IOS = "16.0"
WORK = ROOT / "target/ios-pack"
OUT = ROOT / "releases"
BUNDLE = "com.cutaway.game"


def icons():
    catalog = WORK / "Assets.xcassets"
    appicon = catalog / "AppIcon.appiconset"
    appicon.mkdir(parents=True, exist_ok=True)
    (appicon / "Contents.json").write_text(json.dumps({
        "images": [{"idiom": "universal", "platform": "ios",
                    "size": "1024x1024", "filename": "Icon.png"}],
        "info": {"author": "xcode", "version": 1}}))
    # iOS requires a square, opaque icon. Composite the desktop corners over navy.
    run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x10183b:s=1024x1024",
         "-i", "packaging/Cutaway.png", "-filter_complex",
         "[1:v]scale=1024:1024[icon];[0:v][icon]overlay=format=rgb,format=rgb24",
         "-frames:v", "1", appicon / "Icon.png"], check=True)


def compile_icons(sim):
    name = "sim-icons" if sim else "icons"
    target = WORK / name
    target.mkdir(exist_ok=True)
    run(["xcrun", "actool", "--platform", "iphonesimulator" if sim else "iphoneos",
         "--minimum-deployment-target", MIN_IOS, "--target-device", "iphone",
         "--target-device", "ipad", "--app-icon", "AppIcon", "--output-partial-info-plist",
         WORK / (name + ".plist"), "--compile", target, WORK / "Assets.xcassets"], check=True)


def bundle(sim, app):
    name = "sim-icons" if sim else "icons"
    triple = "aarch64-apple-ios-sim" if sim else "aarch64-apple-ios"
    binary = ROOT / "target" / triple / "ios/Cutaway"
    platform = "iPhoneSimulator" if sim else "iPhoneOS"
    info = plistlib.loads((WORK / (name + ".plist")).read_bytes())
    info.update(CFBundleName="Cutaway", CFBundleDisplayName="Cutaway",
                CFBundleIdentifier=BUNDLE, CFBundleExecutable="Cutaway",
                CFBundlePackageType="APPL", CFBundleVersion=VERSION,
                CFBundleShortVersionString=VERSION, CFBundleInfoDictionaryVersion="6.0",
                CFBundleSupportedPlatforms=[platform], MinimumOSVersion=MIN_IOS,
                LSRequiresIPhoneOS=True, UIDeviceFamily=[1, 2], UIRequiresFullScreen=True,
                UIRequiredDeviceCapabilities=["arm64", "metal"],
                UIApplicationSceneManifest={
                    "UIApplicationSupportsMultipleScenes": False,
                    "UISceneConfigurations": {
                        "UIWindowSceneSessionRoleApplication": [{
                            "UISceneConfigurationName": "Cutaway",
                            "UISceneDelegateClassName": "CutawaySceneDelegate",
                        }],
                    },
                },
                UISupportedInterfaceOrientations=["UIInterfaceOrientationLandscapeLeft",
                                                  "UIInterfaceOrientationLandscapeRight"],
                UIStatusBarHidden=True, UILaunchScreen={},
                NSLocalNetworkUsageDescription="Connect to another Cutaway player on your local network.")
    shutil.copytree(WORK / name, app)
    (app / "Info.plist").write_bytes(plistlib.dumps(info))
    shutil.copyfile("credits.txt", app / "credits.txt")
    shutil.copytree("assets", app / "assets", ignore=shutil.ignore_patterns(".*"))
    run(["xcrun", "strip", "-x", "-o", app / "Cutaway", binary], check=True)
    (app / "Cutaway").chmod(0o755)
    if sim:
        run(["codesign", "--force", "--sign", "-", app], check=True)
        run(["codesign", "--verify", "--strict", app], check=True)


def signing_info(prepared):
    info = plistlib.loads((prepared / "Info.plist").read_bytes())
    del info["UIDeviceFamily"]
    info["CFBundleIdentifier"] = "$(PRODUCT_BUNDLE_IDENTIFIER)"
    (prepared.parent / "SigningInfo.plist").write_bytes(plistlib.dumps(info))


def signing_kit(prepared):
    """Ship the device binary and only the inputs needed to sign it in Xcode."""
    dest = OUT / f"Cutaway-{VERSION}-iOS-Xcode.zip"
    project = Path("packaging/Cutaway.xcodeproj/project.pbxproj")
    with zipfile.ZipFile(dest, "w", zipfile.ZIP_DEFLATED) as z:
        z.write("packaging/ios-install.txt", "Cutaway/START HERE.txt")
        z.write(project, "Cutaway/" + str(project))
        info = prepared.parent / "SigningInfo.plist"
        z.write(info, "Cutaway/" + str(info.relative_to(ROOT)))
        for path in sorted(prepared.rglob("*")):
            if not path.is_file() or path.name.startswith("."):
                continue
            # Xcode's resources phase looks for assets beside packaging/.
            base = prepared if path.is_relative_to(prepared / "assets") else ROOT
            z.write(path, "Cutaway/" + str(path.relative_to(base)))
    print(dest)


def package(sim):
    suffix = "Simulator-arm64.zip" if sim else "arm64-unsigned.ipa"
    dest = OUT / f"Cutaway-{VERSION}-iOS-{suffix}"
    platform = "iphonesimulator" if sim else "iphoneos"
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        stage = Path(tmp)
        app = (stage if sim else stage / "Payload") / "Cutaway.app"
        bundle(sim, app)
        with zipfile.ZipFile(stage / dest.name, "w", zipfile.ZIP_DEFLATED) as z:
            for path in sorted(app.rglob("*")):
                if path.is_file():
                    z.write(path, path.relative_to(stage))
        (stage / dest.name).replace(dest)
        # Retain the same payload as input for development signing in Xcode.
        prepared = WORK / platform / "Cutaway.app"
        prepared.parent.mkdir(exist_ok=True)
        if prepared.exists():
            prepared.rename(stage / "previous.app")
        app.rename(prepared)
        signing_info(prepared)
        if not sim:
            signing_kit(prepared)
    print(dest)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=["device", "simulator", "both"], nargs="?", default="both")
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    icons()
    for sim in [True, False]:
        if args.platform == ("device" if sim else "simulator"):
            continue
        triple = "aarch64-apple-ios-sim" if sim else "aarch64-apple-ios"
        run(["cargo", "build", "--locked", "--profile", "ios", "--target", triple,
             "--bin", "Cutaway"], check=True, env=dict(os.environ, IPHONEOS_DEPLOYMENT_TARGET=MIN_IOS))
        compile_icons(sim)
        package(sim)
