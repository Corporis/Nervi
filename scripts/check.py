"""Nervi's checks: one function per CI job, and the commit runs its host's.

prek runs this file as a hook (`.pre-commit-config.yaml`), on a commit and in
CI alike; a CI job (`.github/workflows/ci.yml`) is setup, then prek, and
nothing else; `scripts/test_check.py` holds it to that. With no `--job` it runs
the job this host can (`macos` on a Mac).
"""
import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
# The crates the VS Code surface relies on outside a Mac: the hub and what it
# is built from.
PORTABLE = ["-p", "nervi-platform", "-p", "nervi-hub", "-p", "nervi-surface-core"]


def run(*command: str, cwd: Path = ROOT) -> None:
    print("+ " + " ".join(command), flush=True)
    subprocess.run(command, cwd=cwd, check=True)


def macos() -> None:
    run(sys.executable, "scripts/test_check.py")
    run("cargo", "fmt", "--check")
    run("cargo", "clippy", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings")
    run("cargo", "test", "--workspace")
    # A green `cargo test` here says nothing about a `cfg(windows)` arm this
    # target never compiles; checking it costs no Windows machine.
    run("cargo", "check", *PORTABLE, "--all-targets", "--all-features", "--target", "x86_64-pc-windows-msvc")
    run(sys.executable, "testing/plugin/test_nervi_hook.py")
    run(sys.executable, "plugins/molq/test_report.py")
    run(sys.executable, "testing/plugin/test_hook_slots.py")
    run("node", "--test", "plugins/nervi/hooks/nervi.test.js")
    run(sys.executable, "scripts/check-plugin.py")
    run(sys.executable, "scripts/check-versions.py")
    run("npm", "ci", cwd=ROOT / "vsc-ext")
    run("npm", "run", "typecheck", cwd=ROOT / "vsc-ext")
    run("npm", "test", cwd=ROOT / "vsc-ext")
    run("node", "--test", "testing/cordis/model.test.cjs")


def windows() -> None:
    run(sys.executable, "scripts/test_check.py")
    run(sys.executable, "-m", "unittest", "discover", "-s", "testing/plugin")
    run("node", "--test", "plugins/nervi/hooks/nervi.test.js")
    run("powershell", "-NoProfile", "-File", "scripts/nervi.ps1", "-Test", "-Build", "-VerifyLoop")


JOBS = {"macos": macos, "windows": windows}
HOST_JOBS = {"darwin": ("macos",), "win32": ("windows",)}


def one_at_a_time():
    """Two checks in one checkout share its build directories and the window
    server; the second would only wait on the first."""
    path = ROOT / "target" / "check.lock"
    path.parent.mkdir(exist_ok=True)
    lock = open(path, "a+")
    try:
        if sys.platform == "win32":
            import msvcrt
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        lock.close()
        return None
    return lock


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--job", choices=sorted(JOBS), action="append",
                        help="the CI job to run; repeatable. Default: every job this host can run")
    args = parser.parse_args()
    held = one_at_a_time()  # released when the process ends
    if held is None:
        print("Another check is already running in this checkout.", file=sys.stderr)
        return 1
    jobs = args.job or HOST_JOBS.get(sys.platform, ())
    if not jobs:
        print(f"No CI job runs on {sys.platform}; nothing to check.", file=sys.stderr)
        return 1
    for job in jobs:
        print(f"== job {job}", flush=True)
        JOBS[job]()
    others = sorted(set(JOBS) - set(jobs))
    print("PASS: " + ", ".join(jobs) + (". Left to CI: " + ", ".join(others) if others else "") + ".")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as error:
        print(f"BLOCKED: {error}", file=sys.stderr)
        sys.exit(1)
