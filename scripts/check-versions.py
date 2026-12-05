"""One release number: the Cargo workspace's, carried by every part that ships
with it. The marketplace plugin is versioned on its own, because Claude Code,
Codex and Grok compare that number to decide whether to update it."""
import json
from pathlib import Path
import sys
import tomllib

ROOT = Path(__file__).resolve().parent.parent
SHIPPED = ["vsc-ext/package.json", "surfaces/tether/manifest.json", "index/package.json"]


def main() -> int:
    release = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]["package"]["version"]
    wrong = [
        f"{path}: {version}"
        for path in SHIPPED
        if (version := json.loads((ROOT / path).read_text())["version"]) != release
    ]
    if wrong:
        print(f"Release is {release} (Cargo.toml); these differ:", *wrong, sep="\n  ", file=sys.stderr)
        return 1
    print(f"release {release}: {', '.join(SHIPPED)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
