#!/usr/bin/env python3
"""Draws the pictures in README.md again, from the app itself.

    python3 scripts/readme_media.py            # needs Pillow (pip install pillow)

Runs `./scripts/nervi.sh --snapshot` into a temporary folder: sample jobs on
sample machines, no window, nothing of yours. Then copies the panels into
docs/media/ and makes jobs.gif from the panel with one, four and six jobs.
The tmux and VS Code pictures are real captures kept by the website
(Corporis/Web: sites/nervi/src/assets/app); copy them by hand when they change.
"""

import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
MEDIA = ROOT / "docs" / "media"
COPIES = {
    "panel-dark.png": "panel.png",
    "panel-expanded-dark.png": "panel-expanded.png",
    "settings-appearance-dark.png": "appearance.png",
    "tray-menu-dark.png": "tray-menu.png",
}
FRAMES = ["panel-paired-1-dark.png", "panel-paired-4-dark.png", "panel-paired-6-dark.png"]


def gif(frames: list[Path], out: Path, ms: int) -> None:
    """Frames padded to the tallest, on the panel's own background, looping."""
    images = [Image.open(f).convert("RGB") for f in frames]
    width = max(i.width for i in images)
    height = max(i.height for i in images)
    ground = images[0].getpixel((2, images[0].height - 2))
    padded = []
    for image in images:
        canvas = Image.new("RGB", (width, height), ground)
        canvas.paste(image, (0, 0))
        padded.append(canvas.resize((width // 2, height // 2), Image.LANCZOS))
    padded[0].save(out, save_all=True, append_images=padded[1:], duration=ms, loop=0, optimize=True)


def main() -> int:
    MEDIA.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([str(ROOT / "scripts" / "nervi.sh"), "--snapshot", tmp], check=True)
        drawn = Path(tmp)
        for name, to in COPIES.items():
            image = Image.open(drawn / name)
            image.save(MEDIA / to, optimize=True)
        gif([drawn / f for f in FRAMES], MEDIA / "jobs.gif", 1400)
    print(f"README pictures in {MEDIA.relative_to(ROOT)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
