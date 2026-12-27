"""Build Cutaway desktop releases. See README.md for platform prerequisites."""
import argparse
import hashlib
import os
from pathlib import Path
import plistlib
import shutil
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
VERSION = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
OUT = ROOT / "releases"
WORK = ROOT / "target/package"
WIN = "x86_64-pc-windows-gnu"
MAC = ["aarch64-apple-darwin", "x86_64-apple-darwin"]


def run(*cmd, **kwargs):
    subprocess.run(cmd, check=True, **kwargs)


def macos_icon():
    iconset = WORK / "Cutaway.iconset"
    iconset.mkdir(parents=True, exist_ok=True)
    for size in (16, 32, 128, 256, 512):
        for scale, suffix in [(1, ""), (2, "@2x")]:
            run("sips", "-Z", str(size * scale), "packaging/Cutaway.png",
                "--out", iconset / f"icon_{size}x{size}{suffix}.png", stdout=subprocess.DEVNULL)
    run("iconutil", "-c", "icns", "-o", WORK / "Cutaway.icns", iconset)


def windows_icon():
    # ICO supports PNG payloads. Keep the alpha channel at every resolution.
    sizes = (16, 24, 32, 48, 64, 128, 256)
    offset = 6 + 16 * len(sizes)
    directory = struct.pack("<HHH", 0, 1, len(sizes))
    images = []
    for size in sizes:
        path = WORK / f"win-{size}.png"
        run("sips", "-Z", str(size), "packaging/Cutaway.png", "--out", path,
            stdout=subprocess.DEVNULL)
        png = path.read_bytes()
        directory += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32,
                                 len(png), offset)
        offset += len(png)
        images.append(png)
    (WORK / "Cutaway.ico").write_bytes(directory + b"".join(images))


def windows_resources():
    windows_icon()
    version = VERSION.replace(".", ",") + ",0"
    template = Path("packaging/Cutaway.rc").read_text()
    rc = WORK / "Cutaway.rc"
    rc.write_text(template.replace("CUTAWAY_VERSION_STRING", f'"{VERSION}"')
                          .replace("CUTAWAY_VERSION", version))
    # Cargo only sees the link argument, so change it when the resources change.
    digest = hashlib.sha256(rc.read_bytes() + (WORK / "Cutaway.ico").read_bytes()).hexdigest()
    obj = WORK / f"Cutaway-{digest[:16]}.o"
    run("x86_64-w64-mingw32-windres", "-I", WORK, "-O", "coff", rc, obj)
    return obj


def windows():
    obj = windows_resources()
    # Rust's GNU target requests GCC runtime library names. Use LLVM-MinGW's
    # static compiler-rt and unwind implementations for those two libraries.
    runtime = WORK / "runtime"
    runtime.mkdir(exist_ok=True)
    cc = "x86_64-w64-mingw32-gcc"
    for alias, flag in [("gcc", "--print-libgcc-file-name"),
                        ("gcc_eh", "-print-file-name=libunwind.a")]:
        lib = Path(subprocess.check_output([cc, flag], text=True).strip()).resolve(strict=True)
        link = runtime / f"lib{alias}.a"
        link.unlink(missing_ok=True)
        link.symlink_to(lib)
    env = dict(os.environ, AWS_LC_SYS_PREBUILT_NASM="1",
               CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=cc,
               CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C link-self-contained=no")
    run("cargo", "rustc", "--locked", "--release", "--target", WIN, "--bin", "Cutaway",
        "--", "-L", f"native={runtime}", "-C", f"link-arg={obj}",
        "-C", "strip=symbols", env=env)
    package_windows()


def package_windows():
    with zipfile.ZipFile(OUT / f"Cutaway-{VERSION}-Windows-x64.zip", "w", zipfile.ZIP_DEFLATED) as z:
        z.write(Path("target") / WIN / "release/Cutaway.exe", "Cutaway/Cutaway.exe")
        for path in sorted(Path("assets").rglob("*")):
            if path.is_file() and not path.name.startswith("."):
                z.write(path, "Cutaway/" + str(path))
        z.write("credits.txt", "Cutaway/credits.txt")


def linux():
    triple = "x86_64-unknown-linux-gnu"
    run("cargo", "build", "--locked", "--release", "--target", triple, "--bin", "Cutaway")
    with tempfile.TemporaryDirectory(dir=WORK) as tmp:
        stage = Path(tmp) / "Cutaway"
        stage.mkdir()
        run(os.environ.get("STRIP", "strip"), "--strip-unneeded", "-o", stage / "Cutaway",
            Path("target") / triple / "release/Cutaway")
        (stage / "Cutaway").chmod(0o755)
        shutil.copytree("assets", stage / "assets", ignore=shutil.ignore_patterns(".*"))
        shutil.copyfile("packaging/Cutaway.png", stage / "Cutaway.png")
        shutil.copyfile("credits.txt", stage / "credits.txt")
        (stage / "README.txt").write_text(
            "Extract the whole folder. Run ./Cutaway from this folder.\n"
            "Keep assets beside the executable. Cutaway.png is the launcher icon.\n"
            "Use the keyboard and mouse or connect a gamepad.\n\n"
            + Path("README.md").read_text().split("## Controls\n", 1)[1].split("## Development", 1)[0])
        def clean(member):
            member.uid = member.gid = 0
            member.uname = member.gname = "root"
            return member
        archive = OUT / f"Cutaway-{VERSION}-Linux-x86_64.tar.gz"
        with tarfile.open(archive, "w:gz", compresslevel=6) as tar:
            tar.add(stage, arcname="Cutaway", filter=clean)


def macos_app(app):
    contents = app / "Contents"
    resources = contents / "Resources"
    executables = contents / "MacOS"
    executables.mkdir(parents=True)
    resources.mkdir()
    binary = executables / "Cutaway"
    run("lipo", "-create", *(Path("target") / t / "release/Cutaway" for t in MAC),
        "-output", binary)
    run("strip", "-x", binary)
    shutil.copyfile(WORK / "Cutaway.icns", resources / "Cutaway.icns")
    shutil.copyfile("credits.txt", resources / "credits.txt")
    shutil.copytree("assets", resources / "assets", ignore=shutil.ignore_patterns(".*"),
                    copy_function=shutil.copyfile)
    # Bevy normally looks for assets beside the executable.
    (executables / "assets").symlink_to("../Resources/assets")
    info = dict(CFBundleName="Cutaway", CFBundleDisplayName="Cutaway",
                CFBundleIdentifier="com.cutaway.game", CFBundleExecutable="Cutaway",
                CFBundlePackageType="APPL", CFBundleIconFile="Cutaway.icns",
                CFBundleShortVersionString=VERSION, CFBundleVersion=VERSION,
                CFBundleInfoDictionaryVersion="6.0", NSHighResolutionCapable=True,
                LSApplicationCategoryType="public.app-category.puzzle-games",
                NSLocalNetworkUsageDescription="Connect to another Cutaway player on your local network.")
    (contents / "Info.plist").write_bytes(plistlib.dumps(info))
    run("codesign", "--force", "--sign", "-", app)
    run("codesign", "--verify", "--strict", "--all-architectures", app)


def macos():
    run("cargo", "build", "--locked", "--release", "--target", MAC[0],
        "--target", MAC[1], "--bin", "Cutaway")
    with tempfile.TemporaryDirectory(dir=WORK) as stage:
        app = Path(stage) / "Cutaway.app"
        macos_app(app)
        archive = OUT / f"Cutaway-{VERSION}-macOS-universal.zip"
        run("ditto", "-c", "-k", "--norsrc", "--keepParent", app, archive)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("platform", choices=["macos", "windows", "linux", "both"], nargs="?", default="both")
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True)
    WORK.mkdir(parents=True, exist_ok=True)
    if args.platform == "linux":
        linux()
    if args.platform in ("macos", "both"):
        macos_icon()
        macos()
    if args.platform in ("windows", "both"):
        os.environ["PATH"] = str(ROOT / "target/llvm-mingw/bin") + os.pathsep + os.environ["PATH"]
        windows()
