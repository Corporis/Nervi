"""The workflow runs what the commit runs: setup, then one gate job."""
import importlib.util
from pathlib import Path
import re
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parent.parent


def load(name: str):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


check = load("check")
PREK = re.compile(r"uses: j178/prek-action@[0-9a-f]{40} ")
RUNNERS = {"macos": "darwin", "windows": "win32"}


def workflow_jobs(text: str) -> dict[str, str]:
    """Each job's lines: no YAML library is needed for a file this plain, and
    none is installed on every host."""
    jobs = text.split("\njobs:\n")[1] + "\n"
    return dict(re.findall(r"^  ([\w-]+):\n((?:(?:    .*)?\n)+)", jobs, re.M))


class ParityTests(unittest.TestCase):
    def test_every_ci_job_is_setup_and_the_commit_hooks(self):
        seen = set()
        for path in sorted((ROOT / ".github/workflows").glob("*.yml")):
            for name, body in workflow_jobs(path.read_text(encoding="utf-8")).items():
                self.assertEqual(len(PREK.findall(body)), 1, f"{path.name} {name} runs prek once")
                self.assertNotRegex(body, r"(?m)^\s+(?:- )?run:", f"{path.name} {name} runs outside the hooks")
                self.assertNotIn("extra-args", body, f"{path.name} {name} runs every hook")
                # The hook takes the host's default, so the runner decides the job.
                runner = re.search(r"runs-on: (\w+)", body).group(1)
                self.assertEqual(check.HOST_JOBS[RUNNERS[runner]], (name,), f"{path.name} {name}")
                seen.add(name)
        self.assertEqual(seen, set(check.JOBS), "every gate job runs in CI, and only those")

    def test_a_job_name_and_its_lines_are_read(self):
        text = "on:\n  push:\n\njobs:\n  macos:\n    steps:\n      - run: a\n\n  linux:\n    steps: []\n"
        self.assertEqual(workflow_jobs(text), {"macos": "    steps:\n      - run: a\n\n",
                                               "linux": "    steps: []\n\n"})


if __name__ == "__main__":
    unittest.main()
