# CLAUDE.md

<!-- nervi:harness:managed begin -->
<!-- Thin agent router. Public product docs are each part's README, not a docs/ tree. -->

## What this repo is

**Nervi** — agent/job status for your machines. Hooks push jobs over loopback HTTP to the **`nervi-hub` daemon** (`127.0.0.1:17890`, state authority); peer **surfaces** render it: the macOS menu-bar app **Nervi.app**, the tmux plugin, the VS Code extension and the Cordis plugin. Nervi does **not** run agents.

Stack: Rust only for native code — `nervi-hub`, the macOS and Windows GPUI apps, the macOS closed-lid helper, and the tmux helper (`crates/`); tmux plugin entry (`surfaces/tmux/`), marketplace hooks (`plugins/nervi/` — Claude Node, Codex Python, Grok HTTP).

## Where things live

| Zone | Path |
|------|------|
| State hub daemon | `crates/nervi-hub/` (ingest contract, SSE frames, resident lifecycle) |
| macOS app (surface) | `crates/nervi-macos-surface/` → `Nervi.app`, bundle id `app.nervi.Nervi` (ribbon, panel, notifications, keep awake, Settings; icons in `assets/Assets.xcassets`) |
| Windows tray | `crates/nervi-windows-surface/` (shared GPUI panel, Settings and ribbon; Windows installation and activation) |
| Closed-lid helper | `crates/nervi-awake-helper/` → root LaunchDaemon in `Nervi.app` (`LaunchDaemons/app.nervi.Nervi.awake.plist`); sets `pmset disablesleep` only while the app's lease (`nervi-platform` `awake`) is fresh |
| Cordis surface | `surfaces/cordis/` (web plugin: `manifest.json` + `web/`) |
| Cordis tests | `testing/cordis/` (model tests) |
| Plugin tests | `testing/plugin/` (Codex adapter, hook slot registration) |
| tmux surface | `surfaces/tmux/` (entry; the repo-root `nervi.tmux` hands TPM over to it) + `crates/nervi-tmux-surface/` (helper) |
| Shared surface logic | `crates/nervi-surface-core/` (protocol decoding, display helpers, hub client) |
| OS primitives | `crates/nervi-platform/` (wire paths, process liveness, the closed-lid lease) |
| VS Code surface | `vsc-ext/` (Activity Bar + status bar; rslib/rspack) |
| Marketplace plugin | `plugins/nervi/` — Claude `hooks/nervi.js`, Codex `hooks/nervi.py`, Grok `hooks/grok-post.js` (command POST to `/v1/hook`) |
| All-producer event mapper | `crates/nervi-hub/src/hook/` — `POST /v1/hook` |
| **Public docs** | each part's README (`plugins/nervi/`, `surfaces/*/`, `vsc-ext/`), indexed in the root `README.md` |
| Demo / scripts | `fixtures/`, `scripts/` |
| Passive agent notes | `.claude/notes/` |
| Active specs (if any) | `.claude/specs/` |

**There is no `docs/` tree and no website.** Settings → Handbook and the empty
panel link to the root README's Documentation section.

## Commands

```bash
python3 scripts/check.py                            # what a commit runs: the CI job for this host
./scripts/nervi.sh --help                           # dev launcher (explicit flags only)
./scripts/nervi.sh --run                            # build + open the macOS app (quits a running one)
./scripts/nervi.sh --build-app                      # build its bundle only (target/Nervi.app, with nervi-hub and nervi-awake-helper)
./scripts/nervi.sh --package                        # release DMG + Homebrew cask in target/package (--sign/--notarize)
./scripts/nervi.sh --build --tmux --tmux-reload     # install tmux surface + reload
./scripts/nervi.sh --cordis                         # install/update surfaces/cordis in Cordis
./scripts/nervi.sh --demo                           # POST demo fixture (hub must be up)
cargo test --workspace                              # hub (incl. hook mapper), surfaces, closed-lid helper
./scripts/nervi.sh --verify-loop                    # ingest contract E2E (needs hub)
./scripts/nervi.sh --verify-tmux                    # tmux surface E2E (isolated tmux)
./scripts/nervi.sh --verify-remote                  # a dropped machine's jobs stay, marked offline (fake ssh; needs :17890 free)
./scripts/nervi.sh --verify-vscode                  # VS Code surface unit tests
cd vsc-ext && npm test                              # extension host unit tests
./scripts/nervi.sh --snapshot target/snapshot      # panel, ribbon, Settings → PNGs + tokens.json; no window, no hub
./scripts/nervi.sh --snapshot-tmux target/snapshot # tmux window with the sidebar → tmux-window.ansi (+ cols/rows); isolated tmux, no hub
./scripts/nervi.sh --snapshot-vscode target/snapshot # VS Code Jobs view → PNGs; portable VS Code (window shows), no hub
```

To see the macOS UI without a window — an agent checking a change, or a design
file checked against the code — use `--snapshot` (`crates/nervi-macos-surface/src/snapshot.rs`,
feature `snapshot`). It draws sample jobs and hosts, never talks to the hub and
never writes the settings blob, and writes `tokens.json`: the colours and
metrics as the code has them. A design copies those, not a screenshot.
`--snapshot-tmux` and `--snapshot-vscode` draw the same sample jobs
(`nervi_surface_core::testkit::sample_jobs`) in the tmux sidebar (feature
`snapshot`, `NERVI_SNAPSHOT_SAMPLE`) and the extension's own views
(`vsc-ext/src/extension/snapshot.ts`, its own bundle, never packaged).

## Invariants (do not break casually)

1. **One job per conversation** — id `{producer}:{session_id}`. Subagents refine main `current` only; no child session rows. Batch/chain producers may use `role=group|member` with tree panel (display).
2. **Fail-open hooks** — exit 0 always; never block the agent. No `NERVI_*` env; ingest fixed `http://127.0.0.1:17890`, served by `nervi-hub` (the port bind is its single-instance lock). Producers never spawn the hub.
3. **Status from structured fields only** — never free-text message classification (`notification_type`, `background_tasks`, event name).
4. **Memory-only runtime jobs** — jobs and timelines live in hub RAM. `nervi-hub ensure` owns discovery, detached startup and readiness, and asks a hub of an older `release` to stop (`POST /v1/shutdown`) before starting its own; the fixed loopback bind is the singleton lock. Closing surfaces never stops the daemon. Machine identity and machine configuration are persistent, tasks are not.
5. **One authority per machine** — hooks POST raw events to `/v1/hook?producer=…` on their own machine. The local hub alone manages SSH configuration, LocalForward tunnels and origin-scoped remote full snapshots. Replicate `/v1/stream?localOnly=true` only; never relay aggregated tasks. Remote disconnect retains its last snapshot with an offline machine state; only its origin hub reaps its PIDs. Clear deletes local jobs only.
6. **Display only** — Nervi never runs, approves, cancels or submits input to agents. The hub publishes Open/Focus, Copy and log actions. Surfaces execute navigation, OS notifications and keeping the Mac awake, not task control.
7. **Surfaces consume protocol v2** — `/v1/frame` and SSE publish `protocolVersion`, hub identity, monotonic revision, jobs, departed, authoritative display/order/summary, `awake` (this machine's working count and latest Ask), machine states, and connection-targeted notifications and open requests (`openRequests`). `/v1/jobs` uses the same projection. No surface lifecycle, classification, business deduplication, notification election or SSH execution. UI search/filter/selection/layout may only change presentation. Hub notification routing uses instance + connection identity, Ask escalation and 120-second deduplication, tells only of a state that has stood for 10 seconds (`notification::SETTLE`; an ended job at once; an ask that may go by without the person, `attention.deferrable`, after five minutes — `hook::approval` says which), and broadcasts: every registered executor whose own preferences accept the event gets it, at most once per instance; never replay on reconnect. An instance whose preferences say `deliverWhen: away` (the Cordis plugin's iPhone relay, `relayInstanceId` on its stream) hears only while the person is away — the hub decides that from the desktop surface's `PUT /v1/activity` (locked, idle seconds), or while no surface reports from its own look (`nervi_platform::presence`); knowing neither is away — and is owed, once, what still waits when they leave. Old protocols require an upgrade.
8. **Public docs** — the README of the part that has the behaviour; never a repo `docs/` folder.
9. **No legacy shims** — no route or wire-name aliases, old-key migrations, old-install cleanup or comments that cite a deleted implementation. A producer, install or setting on an old contract upgrades; the code describes only what it does now.

## macOS app

`crates/nervi-macos-surface/` is the macOS app, `Nervi.app` (bundle id `app.nervi.Nervi`, executable `Nervi`). Never give it another name or bundle id. It follows every surface rule above. Its settings are one JSON blob, `nervi.settings.v5` in the `app.nervi.Nervi` defaults domain (the app's standard defaults; an unbundled `cargo run` opens it as a suite), written only through `settings_blob::merge`, which keeps fields it does not set. Settings (`src/settings/`) writes it and applies the change at once (`app::settings_changed`); the panel writes its own size, grouping, fit, finished welcome and whether it has ever shown a job there too (`Preferences::save_changes`). Open at Login is macOS's own state (`login_item`, `SMAppService`), never the blob. The optional ⌃⌥N panel shortcut (`shortcut`) is off by default. Row actions run off the main thread; the Terminal/iTerm2 tab is focused through `osascript` with a time limit, and any other app that owns the agent's tty is brought forward (`terminal_tab`). Open on an agent in a terminal never reveals its folder. The one-time permission explanation is the blob's `hasExplainedNotificationPermission`. Settings asks the hub — never SSH itself — for machines (`/v1/machines`); its notification switches go to the hub as this instance's preferences (`PUT /v1/clients/{instance}`). The first-run coach is drawn in the panel. It reports the screen lock and idle time to the hub every 15 s and on lock or unlock (`activity`); the hub alone turns them into away. It delivers OS notifications (`Notifications::Deliver` when a `UNUserNotificationCenter` exists, i.e. inside the bundle) and performs only Open/Focus, Copy and Log (`nervi_surface_core::action`; declared control kinds are never performed). It attaches with the `macos` label and opens for others (`opens=true`): a surface that cannot reach a job — the sandboxed Cordis reaches only its own tabs — asks the hub (`POST /v1/focus`), the hub hands the job to each such connection in its next frame (`openRequests`, connection-targeted like notifications), and the app runs the row's own Open and answers `POST /v1/focus/result`; the first that got there settles it, within four seconds. A release build runs the hub bundled beside it first; a debug bundle's hub is only the fallback. Panel order comes from `panel::list::sections`.

It keeps the Mac awake while this machine's agents work (`keep_awake`): `keep_awake::decide` applies `keepAwake` (on by default), `keepAwakeAskMinutes`, a pause (`keepAwakePausedUntil`, also from the menu's Keep Awake), ≤20% on battery and a serious thermal state to the frame's `awake`, and holds one `PreventUserIdleSystemSleep` assertion. A closed lid needs `pmset disablesleep`, so `keepAwakeLidClosed` (asked once on first run, `hasAskedLidClosed`) registers the root LaunchDaemon `nervi-awake-helper` through `SMAppService` and hands it a short lease file (`nervi_platform::awake`); the helper never reads jobs, the hub or settings. Agents are never detected by process: only hook-reported work counts (invariant 3).

## Default workflow

1. Product copy / handbook → the part's README (root `README.md` indexes them)
2. Hook lifecycle → `plugins/nervi/hooks/nervi.js` (Claude) · `nervi.py` (Codex) · hub `/v1/hook` for every producer
3. State semantics / ingest contract → `crates/nervi-hub/` (hub contract and lifecycle tests guard it)
4. macOS app → `crates/nervi-macos-surface/` (+ `crates/nervi-awake-helper/` for a closed lid); tmux surface → `surfaces/tmux/` + `crates/nervi-tmux-surface/`; VS Code surface → `vsc-ext/`
5. Capture decisions → `.claude/notes/notes.md`

<!-- nervi:harness:managed end -->
