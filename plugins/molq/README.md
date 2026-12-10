# MolQ → Nervi

This opt-in bridge reports a [MolCrafts MolQ](https://github.com/MolCrafts/molq)
queue to the Nervi hub on the same machine. It uses MolQ's public
`job observe` command and works with the MolQ 0.9 source checkout. It
does not submit, cancel, or modify jobs or start either service.

1. Open a Nervi surface so its hub is running on `127.0.0.1:17890`.
2. Make sure a MolQ 0.9 CLI and your registered cluster work on this machine.
   Configure a [shared MolQ service](https://github.com/MolCrafts/molq/blob/master/docs/configuration.md#shared-service).
   It keeps the observation cursor between samples so the bridge can confirm
   what happened to jobs that leave the queue.
3. From the Nervi checkout, run:

   ```sh
   python3 plugins/molq/report.py hpc --config ./molq-config.json
   # For a Shell cluster, scope observation to the project:
   python3 plugins/molq/report.py local --project-root /path/to/project
   ```

Omit `--config` if the default MolQ config points to that service. Do not
point MolQ’s raw `watch.nerve_endpoint` webhook at Nervi’s snapshot API; they
use different payloads.

Add `--once` to check the current queue once, or `--interval 10` to poll less
often. `--molq /path/to/molq` selects a CLI outside PATH. `--alias` overrides the
local machine name if needed. Stop with Ctrl+C; stopping leaves every MolQ
job alone.

Queued jobs appear as pending; running jobs are active. Confirmed successes,
failures, cancellations and timeouts of observed jobs carry their outcomes.
Old completions are not replayed on startup. An absent,
unknown or stale job does not become a failure. The hub receives only job
identity, name, state and timestamps, not command lines, logs, project paths
or scheduler diagnostics. No credentials or remote Nervi endpoint are used.
