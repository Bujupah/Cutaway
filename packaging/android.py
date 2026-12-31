"""Build a debug-signed ARM64 APK using Rust, the Android SDK/NDK, JDK 17 and ffmpeg."""
from pathlib import Path
import os
import platform
import subprocess
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
SDK = Path(os.getenv("ANDROID_HOME") or os.getenv("ANDROID_SDK_ROOT") or Path.home() / "Library/Android/sdk")
NDK = Path(os.getenv("ANDROID_NDK_HOME") or SDK / "ndk/28.2.13676358")
HOST = {"Darwin": "darwin-x86_64", "Linux": "linux-x86_64"}[platform.system()]
LLVM = NDK / "toolchains/llvm/prebuilt" / HOST / "bin"
TOOLS = SDK / "build-tools/36.0.0"
JAR = SDK / "platforms/android-36/android.jar"
TARGET = "aarch64-linux-android"
MIN_API = 28
VERSION = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
# Android only installs an update over a lower or equal number: 0.2.0 is 200.
VERSION_CODE = sum(int(n) * w for n, w in zip(VERSION.split("."), (10000, 100, 1)))
APP = ROOT / "packaging/android"
APK = ROOT / f"releases/Cutaway-{VERSION}-Android-arm64-debug.apk"


def run(*cmd, **kwargs):
    subprocess.run(cmd, check=True, **kwargs)


def compile_game():
    env = os.environ.copy()
    compiler = f"{TARGET}{MIN_API}-clang"
    env.update(
        ANDROID_NDK_HOME=str(NDK),
        PATH=os.pathsep.join([str(LLVM), str(SDK / "cmake/3.22.1/bin"), env["PATH"]]),
        CC_aarch64_linux_android=compiler,
        CXX_aarch64_linux_android=compiler + "++",
        AR_aarch64_linux_android="llvm-ar",
        CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=compiler,
    )
    run("cargo", "build", "--locked", "--lib", "--target", TARGET, "--profile", "android",
        "-j", "4", env=env)
    return ROOT / "target" / TARGET / "android/libcutaway_android.so"


def package_resources(work):
    icon = work / "res/drawable-nodpi/icon.png"
    icon.parent.mkdir(parents=True)
    run("ffmpeg", "-v", "error", "-y", "-i", "packaging/Cutaway.png",
        "-vf", "scale=192:192", "-frames:v", "1", icon)
    run(TOOLS / "aapt2", "compile", "--dir", work / "res", "-o", work / "res.zip")
    run(TOOLS / "aapt2", "link", "-I", JAR, "--manifest", APP / "AndroidManifest.xml",
        "--min-sdk-version", str(MIN_API), "--target-sdk-version", "36",
        "--version-code", str(VERSION_CODE), "--version-name", VERSION, "-A", ROOT / "assets",
        "-o", work / "base.apk", work / "res.zip")
    classes = work / "classes"
    classes.mkdir()
    run("javac", "--release", "8", "-classpath", JAR,
        "-d", classes, APP / "CutawayActivity.java")
    run(TOOLS / "d8", "--min-api", str(MIN_API), "--lib", JAR,
        "--output", work, *classes.rglob("*.class"))


def sign(work):
    # Use the SDK's local debug identity for repeat installs, never a distribution key.
    key = Path.home() / ".android/debug.keystore"
    if not key.exists():
        key.parent.mkdir(parents=True, exist_ok=True)
        run("keytool", "-genkeypair", "-keystore", key, "-alias", "androiddebugkey",
            "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000",
            "-storepass", "android", "-keypass", "android", "-dname", "CN=Android Debug,O=Android,C=US")
    run(TOOLS / "zipalign", "-P", "16", "4", work / "base.apk", work / "aligned.apk")
    signed = work / APK.name
    run(TOOLS / "apksigner", "sign", "--ks", key, "--ks-key-alias", "androiddebugkey",
        "--ks-pass", "pass:android", "--key-pass", "pass:android", "--out", signed, work / "aligned.apk")
    run(TOOLS / "apksigner", "verify", "--verbose", signed)
    run(TOOLS / "zipalign", "-c", "-P", "16", "4", signed)
    APK.parent.mkdir(exist_ok=True)
    signed.replace(APK)
    print(APK)


def main():
    lib = compile_game()
    with tempfile.TemporaryDirectory(dir=ROOT / "target") as folder:
        work = Path(folder)
        package_resources(work)
        stripped = work / lib.name
        run(LLVM / "llvm-strip", "-o", stripped, lib)
        deps = subprocess.check_output([LLVM / "llvm-readelf", "-d", stripped], text=True)
        with zipfile.ZipFile(work / "base.apk", "a") as apk:
            apk.write(work / "classes.dex", "classes.dex")
            apk.write(stripped, "lib/arm64-v8a/" + lib.name, zipfile.ZIP_DEFLATED)
            if "libc++_shared.so" in deps:
                runtime = LLVM.parent / "sysroot/usr/lib" / TARGET / "libc++_shared.so"
                apk.write(runtime, "lib/arm64-v8a/" + runtime.name, zipfile.ZIP_DEFLATED)
        sign(work)


if __name__ == "__main__":
    main()
