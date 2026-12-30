"""Build the mobile web game and the online server that serves it at /web."""
from pathlib import Path
import os
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
os.chdir(ROOT)


def run(*cmd):
    subprocess.run(cmd, check=True)


def main():
    run(sys.executable, "packaging/web.py")
    run("cargo", "build", "--release", "--locked", "-p", "cutaway-server")
    print("Pipeline finished: web/ is ready and cutaway-server serves it at /web/")


if __name__ == "__main__":
    try:
        main()
    except subprocess.CalledProcessError as e:
        sys.exit(e.returncode)
