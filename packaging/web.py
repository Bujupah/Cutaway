"""Build the mobile-friendly browser version of Cutaway into web/."""
from pathlib import Path
import os
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)
OUT = ROOT / "web"
WASM = ROOT / "target/wasm32-unknown-unknown/wasm-release/Cutaway.wasm"
BINDGEN_VERSION = "0.2.131"


def run(*cmd, **kwargs):
    subprocess.run(cmd, check=True, **kwargs)


def ensure_target():
    installed = subprocess.check_output(["rustup", "target", "list", "--installed"], text=True)
    if "wasm32-unknown-unknown" not in installed.split():
        run("rustup", "target", "add", "wasm32-unknown-unknown")


def ensure_bindgen():
    try:
        version = subprocess.check_output(["wasm-bindgen", "--version"], text=True).strip()
    except (FileNotFoundError, subprocess.CalledProcessError):
        version = ""
    if version.endswith(BINDGEN_VERSION):
        return
    run("cargo", "install", "wasm-bindgen-cli", "--version", BINDGEN_VERSION, "--locked")


def main():
    ensure_target()
    ensure_bindgen()
    env = os.environ.copy()
    flags = env.get("RUSTFLAGS", "").strip()
    extra = '--cfg getrandom_backend="wasm_js"'
    env["RUSTFLAGS"] = f"{flags} {extra}".strip()
    run(
        "cargo", "build", "--locked", "--profile", "wasm-release",
        "--target", "wasm32-unknown-unknown", "--bin", "Cutaway",
        env=env,
    )
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir()
    run(
        "wasm-bindgen", "--no-typescript", "--target", "web",
        "--out-dir", str(OUT), "--out-name", "cutaway", str(WASM),
    )
    shutil.copy2(ROOT / "packaging/web/index.html", OUT / "index.html")
    shutil.copytree(ROOT / "assets", OUT / "assets")
    print(f"Web build in {OUT}")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as e:
        sys.exit(e.returncode)
