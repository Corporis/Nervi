"""Contract tests for the MolQ producer, independent of scheduler availability."""
from contextlib import redirect_stderr
import io
import json
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import report

REF = {"registry_id": "registry", "cluster_id": "cluster", "native_id": "42", "incarnation": "first"}


def snapshot(state="running", *, terminal=False, freshness="live", source="queue"):
    return {
        "ref": REF.copy(), "state": state, "terminal": terminal,
        "freshness": {"status": freshness, "age_seconds": 0}, "source": source,
        "name": "simulation", "observed_at": "2026-01-02T03:04:05Z",
        "comment": "private", "native_diagnostic": {"project_root": "/private"},
    }


class ReportTests(unittest.TestCase):
    def test_wire_lifecycle_and_outcomes(self):
        for state, lifecycle, outcome in [
            ("queued", "pending", None), ("running", "active", None),
            ("succeeded", "ended", "success"), ("failed", "ended", "failure"),
            ("timed_out", "ended", "failure"), ("cancelled", "ended", "cancelled"),
        ]:
            with self.subTest(state=state):
                job = report.to_job(snapshot(state, terminal=outcome is not None), 1234567)
                self.assertEqual((job["lifecycle"], job.get("outcome")), (lifecycle, outcome))
                self.assertEqual(job["version"], 1234567)
                self.assertEqual(job["producer"]["id"], "molq")
                self.assertNotIn("private", json.dumps(job))
                self.assertEqual("endedAt" in job, outcome is not None)

    def test_absence_and_staleness_never_finish_a_job(self):
        for item in [
            snapshot("unknown", source="absent"),
            snapshot("failed", terminal=True, freshness="cached"),
            snapshot("succeeded", terminal=True, source="unavailable"),
            snapshot("succeeded", terminal=False),
        ]:
            self.assertIsNone(report.to_job(item, 1234567))

    def test_stable_and_scoped_identity(self):
        first = report.to_job(snapshot(), 1234567)
        changed = snapshot("succeeded", terminal=True)
        self.assertEqual(first["id"], report.to_job(changed, 1234568)["id"])
        for key in REF:
            changed["ref"] = REF | {key: "different"}
            self.assertNotEqual(first["id"], report.to_job(changed, 1234568)["id"])

    def test_real_cli_shape_and_cursor_arguments(self):
        payload = {"jsonrpc": "2.0", "id": 1, "result": {"snapshots": [], "cursor": "token"}}
        args = SimpleNamespace(molq="/bin/molq", cluster="hpc", project_root="/project", config="/molq.json")
        with patch.object(report.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(payload), returncode=9)) as run:
            self.assertEqual(report.read_observation(args, "previous"), payload["result"])
            self.assertEqual(run.call_args.args[0],
                             ["/bin/molq", "job", "observe", "hpc", "--json",
                              "--config", "/molq.json", "--project-root", "/project", "--cursor", "previous"])

    def test_retry_replays_same_version_without_advancing_cursor(self):
        with patch.object(report, "read_observation", return_value={"snapshots": [snapshot()], "cursor": "next"}) as read, \
             patch.object(report, "report", side_effect=[OSError("hub restarting"), None]) as output, \
             patch.object(report.time, "sleep", side_effect=[None, KeyboardInterrupt]), redirect_stderr(io.StringIO()):
            self.assertEqual(report.main(["hpc"]), 0)
        self.assertEqual(read.call_count, 1)
        self.assertEqual(output.call_args_list[0].args[2], output.call_args_list[1].args[2])

    def test_second_identical_observation_does_not_send_new_version(self):
        sample = {"snapshots": [snapshot()], "cursor": "next"}
        with patch.object(report, "read_observation", return_value=sample) as read, \
             patch.object(report, "now_ms", side_effect=[1000, 2000]), \
             patch.object(report, "report") as output, \
             patch.object(report.time, "sleep", side_effect=[None, KeyboardInterrupt]):
            self.assertEqual(report.main(["hpc"]), 0)
        self.assertEqual(read.call_args_list[1].args[1], "next")
        self.assertEqual(len(output.call_args_list[0].args[2]), 1)
        self.assertEqual(output.call_args_list[1].args[2], [])

    def test_baseline_does_not_replay_terminal_history(self):
        sample = {"snapshots": [snapshot("succeeded", terminal=True)], "cursor": "next"}
        with patch.object(report, "read_observation", return_value=sample), \
             patch.object(report, "report") as output:
            self.assertEqual(report.main(["hpc", "--once"]), 0)
        self.assertEqual(output.call_args.args[2], [])


if __name__ == "__main__":
    unittest.main()
