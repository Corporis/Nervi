#!/usr/bin/env python3
"""Read one MolQ queue and report its observed states to the local Nervi hub."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import math
import socket
import subprocess
import sys
import time
from urllib.request import HTTPRedirectHandler, ProxyHandler, Request, build_opener

HUB = "http://127.0.0.1:17890/v1/snapshot"
LIMIT = 900_000  # The Nervi hub rejects bodies over 1 MiB.
REFRESH_MS = 60_000
REMEMBER_MS = 3_600_000
STATES = {
    "queued": ("pending", None, "Queued in MolQ"),
    "running": ("active", None, "Running in MolQ"),
    "succeeded": ("ended", "success", "Completed"),
    "failed": ("ended", "failure", "Failed"),
    "cancelled": ("ended", "cancelled", "Cancelled"),
    "timed_out": ("ended", "failure", "Timed out"),
}


def read_observation(args, cursor):
    command = [args.molq, "job", "observe", args.cluster, "--json"]
    if args.config:
        command.extend(["--config", args.config])
    if args.project_root:
        command.extend(["--project-root", args.project_root])
    if cursor:
        command.extend(["--cursor", cursor])
    process = subprocess.run(command, capture_output=True, timeout=30)
    # The MolQ CLI emits a valid result on partial coverage (8) and confirmed
    # job failure (9). Other errors describe the query, not a job outcome.
    if process.returncode not in {0, 8, 9}:
        raise ValueError(f"MolQ observation failed (exit {process.returncode})")
    result = json.loads(process.stdout)
    value = result.get("result") if isinstance(result, dict) else None
    if not isinstance(value, dict) or not isinstance(value.get("snapshots"), list):
        raise ValueError("MolQ did not return an observation")
    return value


def now_ms():
    return time.time_ns() // 1_000_000


def wire_time(value, fallback):
    if isinstance(value, str):
        try:
            dt = datetime.fromisoformat(value.replace("Z", "+00:00"))
            if dt.tzinfo is not None:
                return dt.astimezone(timezone.utc).isoformat()
        except ValueError:
            pass
    return fallback


def to_job(snapshot, version):
    """Project structured scheduler evidence; missing/stale jobs never become failures."""
    if not isinstance(snapshot, dict):
        return None
    freshness = snapshot.get("freshness")
    if not isinstance(freshness, dict) or freshness.get("status") != "live":
        return None
    if snapshot.get("source") in {"absent", "unavailable"}:
        return None
    state = snapshot.get("state")
    if state not in STATES:
        return None
    lifecycle, outcome, summary = STATES[state]
    if (snapshot.get("terminal") is True) != (outcome is not None):
        return None

    ref = snapshot.get("ref")
    if not isinstance(ref, dict):
        return None
    identity = [ref.get(key) for key in ("registry_id", "cluster_id", "native_id", "incarnation")]
    if not all(isinstance(item, str) and item for item in identity):
        return None
    key = hashlib.sha256(json.dumps(identity, separators=(",", ":")).encode()).hexdigest()
    now = datetime.fromtimestamp(version / 1000, timezone.utc).isoformat()
    observed = wire_time(snapshot.get("observed_at"), now)
    job = {
        "id": "molq:" + key,
        "kind": "job",
        "name": str(snapshot.get("name") or f"MolQ job {identity[2]}")[:200],
        "lifecycle": lifecycle,
        "current": {"type": "custom.molq", "summary": summary},
        "producer": {"id": "molq", "name": "MolQ"},
        "createdAt": wire_time(snapshot.get("submitted_at"), observed),
        "updatedAt": observed,
        "version": version,
    }
    if outcome is not None:
        job["outcome"] = outcome
        job["endedAt"] = wire_time(snapshot.get("ended_at"), observed)
    return job


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def report(opener, alias, jobs):
    prefix = b'{"alias":' + json.dumps(alias, ensure_ascii=False).encode() + b',"jobs":['
    batch = []
    size = len(prefix) + 2
    for job in jobs:
        piece = json.dumps(job, ensure_ascii=False, separators=(",", ":")).encode()
        if batch and size + len(piece) + 1 > LIMIT:
            submit(opener, prefix + b",".join(batch) + b"]}")
            batch, size = [], len(prefix) + 2
        batch.append(piece)
        size += len(piece) + 1
    if batch:
        submit(opener, prefix + b",".join(batch) + b"]}")


def submit(opener, body):
    request = Request(HUB, data=body, headers={"Content-Type": "application/json"}, method="POST")
    with opener.open(request, timeout=3) as response:
        if not isinstance(json.load(response).get("applied"), int):
            raise ValueError("unexpected Nervi snapshot response")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cluster", help="MolQ cluster name")
    parser.add_argument("--config", help="MolQ config with its shared service endpoint")
    parser.add_argument("--project-root", help="required for a Shell cluster")
    parser.add_argument("--interval", type=float, default=5, help="seconds between observations")
    parser.add_argument("--molq", default="molq", help="path to the MolQ CLI")
    parser.add_argument("--alias", default=socket.gethostname().split(".")[0], help="local Nervi machine name")
    parser.add_argument("--once", action="store_true", help="report one observation and exit")
    args = parser.parse_args(argv)
    if not math.isfinite(args.interval) or args.interval < 1:
        parser.error("--interval must be at least one second")
    if not args.alias or len(args.alias) > 200:
        parser.error("--alias must be between 1 and 200 characters")
    if not args.cluster or args.cluster.startswith("-"):
        parser.error("cluster must be a MolQ cluster name")

    opener = build_opener(ProxyHandler({}), NoRedirect())
    cursor = None
    previous_version = 0
    sent = {}
    pending = []
    next_sent = {}
    try:
        while True:
            try:
                if not pending:
                    sample = read_observation(args, cursor)
                    token = sample.get("cursor")
                    if isinstance(token, str) and token:
                        cursor = token
                    version = max(now_ms(), previous_version + 1)
                    previous_version = version
                    next_sent = {key: value for key, value in sent.items()
                                 if version - value[1] < REMEMBER_MS}
                    for snap in sample["snapshots"]:
                        job = to_job(snap, version)
                        if job is None:
                            continue
                        # Do not publish a changed row just because it was re-observed.
                        sig = (job["name"], job["lifecycle"], job.get("outcome"))
                        old_sig, last_sent = sent.get(job["id"], (None, 0))
                        ended = job["lifecycle"] == "ended"
                        # Don't replay old history at startup or re-emit an end on refresh.
                        if ended and old_sig is None:
                            continue
                        if old_sig != sig or (not ended and version - last_sent >= REFRESH_MS):
                            pending.append(job)
                            last_sent = version
                        next_sent[job["id"]] = (sig, last_sent)
                report(opener, args.alias, pending)
                sent, pending = next_sent, []
                if args.once:
                    return 0
            except (OSError, ValueError, TypeError, subprocess.SubprocessError) as err:
                # Replay a failed batch with the same versions. Never fabricate a terminal job.
                print(f"molq → nervi: {err}", file=sys.stderr)
                if args.once:
                    return 1
            time.sleep(args.interval)
    except KeyboardInterrupt:
        return 0


if __name__ == "__main__":
    sys.exit(main())
