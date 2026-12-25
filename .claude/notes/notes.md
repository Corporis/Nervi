# Notes

<!-- mol:note:topic:open-terminal -->
## 2026-12-13 — Open on a terminal job never reveals its folder

An agent with a local tty is reached in its terminal or not at all
(`action::open`). Revealing its workspace in Finder looked like success and was
the long-standing "click opens Finder" bug. Nervi.app finds the app that owns
the tty: the nearest running app among the ancestors of the tty's processes
(`terminal_tab::owner`). It asks only that app for the tab. When the tab cannot
be selected (no Automation permission, or an app with no script here, such as
an editor's terminal), it brings that app forward. Only when no owner is found
are the running terminals asked in turn.

A Codex conversation with no terminal belongs to the Codex app (in
`ChatGPT.app`, bundle `com.openai.codex`). Its app-server daemon runs detached
with no tty, and the rollout's `originator`/`source` don't say which app
started it. So the hub's hook mapper sets its `openURL` to
`codex://threads/<session id>` (`hook/build.rs::codex_thread`); the session id
is the app's thread id.

<!-- mol:note:topic:away-routing -->
## 2026-12-13 — Notifications for when the person is away from the Mac

Nervi.app reports two OS facts to its hub, `PUT /v1/activity
{locked, idleSeconds}` (`activity.rs`): every 15 s, and at once on
`com.apple.screenIsLocked`/`Unlocked`. The hub keeps the last report
(`lifecycle::activity`). An instance whose preferences say
`deliverWhen: "away"` is a target only while the person is away: the screen is
locked, or there has been no input for `awayAfterSeconds` (default 180), with
idle time counted on from the report. No report, or one older than 90 s, counts
as away. Every other instance is `always`, which is the default, and is
unchanged. `/v1/health` shows the last report as `activity`. A notification
held because no surface delivers notifications is logged once
("notification held").

Why here: deciding who hears is notification election, which belongs to the
hub (invariant 7). Reading the lock and idle state is an OS fact, so the
surface reports it, the same way it reports notification authorization.
Consumer: the Cordis plugin's relay instance `cordis-phone`. A Cordis page may
hold only one stream, so a stream can carry a second executor instance
(`relayInstanceId`, `RosterGuard::add_relay`). That instance has its own
preferences, its notifications arrive on the same connection, and it leaves
with that connection. The page sends the relay's preferences before opening
the stream: an instance without preferences gets the hub's notify-always
defaults. The page hands each relay notification to Cordis's
`host.notifyDevices`. Cordis saves it as a `CordisNotice` record in the private
iCloud database, and each iPhone's `CKQuerySubscription` shows it as a
notification. Every hub notification is now logged as "notification routed"
with its target.

Pitfall: a debug `Nervi.app` prefers a `nervi-hub` on PATH to the one bundled
with it. A stale `~/.cargo/bin/nervi-hub` therefore wins, and `ensure` keeps a
running hub of the same `release`. Reinstall it with
`cargo install --path crates/nervi-hub --locked` after changing the hub.

<!-- mol:note:topic:keep-awake -->
## 2026-12-06 — Nervi.app keeps the Mac awake while its agents work

The hub publishes `awake` in every frame (`projection::awake`): `working`
counts this machine's own jobs in running, waiting or monitor, and `askedAt` is
the latest `updatedAt` of its own jobs with `display.ask`. Only jobs whose
`machineId` is the hub's count: a remote agent runs however this Mac sleeps.
Nervi.app applies its setting to it (`keep_awake::hold`) and holds one IOKit
`PreventUserIdleSystemSleep` assertion (as `caffeinate -i`) while agents work,
or for `keepAwakeAskMinutes` (default 5) after an Ask; `keepAwake` (default on)
turns it off. An offline hub, a pause (`keepAwakePausedUntil`, from Settings
or the menu's Keep Awake), 20% battery or less on battery, or a serious
thermal state releases it (`keep_awake::decide`). The display still sleeps.

A closed lid needs `pmset disablesleep` (the `PreventSystemSleep` assertion
is unsupported since 10.9), so `keepAwakeLidClosed` registers the root
LaunchDaemon `nervi-awake-helper` through `SMAppService` (user approval in
Login Items). The app writes a lease (`/Users/Shared/Nervi/awake-lease`, Unix
seconds, ≤120 s ahead) while it holds; the helper honours only a plain file
owned by the console user, marks its hold in `/var/run` for crash recovery,
releases on SIGTERM, and on release runs `pmset sleepnow` if the lid is shut
and shutting it sleeps the Mac. The app plays `keepAwakeLidSound` when the lid
shuts while the lease is out. First run asks once (`hasAskedLidClosed`),
after the notification permission step. Agents without hooks are not
detected by process: status stays structured (invariant 3).

Why here: deciding what is at work is business projection, so the hub owns it;
holding an OS power assertion is an OS action, like notifications, so the
surface performs it.

<!-- mol:note:topic:no-legacy -->
## 2026-11-16 — No legacy code paths

Nervi has no compatibility layer and no other app: the hub serves only protocol v2 routes (`/v1/health`, `/v1/stream`,
`/v1/frame`, `/v1/jobs`, `/v1/hook`, …) and reads only current wire names;
machine state lives in `~/.nervi` with no migration from elsewhere; jobs are one
per conversation with no child-row filter; the settings blob is
`nervi.settings.v5` only; `JobStore::reap` is the one maintenance pass (local
PIDs). `/v1/snapshot` and `/v1/events` take one envelope
(`{alias, machineKind?, jobs?, events?}`, unknown keys are a 400) and its alias
names every job and event that has none. Declared action kinds are exact
constants: `open`, `focus`, `copy_summary`, `open_logs`. Muted producers are
`mutedProducerIds` in the blob and `mutedProducers` on the hub's client
preferences. Hook tests live in `testing/plugin/`. The hub and `nervi-surface-core`
still build for Windows on purpose: the VS Code extension and the producers run
there.

**Rule**: no compatibility shims. An old protocol, producer, route, wire alias,
settings key or file location is not accepted, translated or migrated — it
upgrades. Notes and comments describe the code as it is, not what it replaced.

<!-- mol:note:topic:macos-app-identity -->
## 2026-11-16 — The macOS app is Nervi.app, all GPUI

`crates/nervi-macos-surface` is the macOS app. Bundle `target/Nervi.app`,
`CFBundleIdentifier` `app.nervi.Nervi`, executable `Contents/MacOS/Nervi`,
panel title "Nervi", log `nervi-macos.log`, `CFBundleShortVersionString` from
the crate version. Build and open with `scripts/nervi.sh --run`; bundle only
with `--build-app`. GPUI is the only UI framework: there is no Swift/AppKit
app, no preview bundle and no build switch between UIs; GPUI appears only as
the UI library's name in code. AppKit is called only for what GPUI has no API
for — the menu bar item and its menu (`tray-icon`), modal alerts with no
window to host them, keeping the panel's top edge pinned while it resizes,
notifications, login items and power. `dev` is the development branch.

Settings (`src/settings/`) is a GPUI window with five pages. The app owns
`nervi.settings.v5`: every write goes through `settings_blob::merge`, a
read-modify-write that keeps fields it does not set. Inside the bundle the blob
is the standard defaults (`settings_blob::suite`) — AppKit will not open a suite
named after the app's own bundle id — and only an unbundled run opens it by
name. The one-time notification permission explanation is the blob field
`hasExplainedNotificationPermission`. The Cordis plugin's
`nervi://settings` opens this Settings window (`app::opens_settings`).

The first-run coach is a panel view (`panel::coach`); Try Demo is
`POST /v1/demo`. Elapsed times come from the frame's `startedAt`/`endedAt` via
`display::elapsed_since`/`elapsed_label`. The menu bar tooltip is
`nervi_surface_core::tooltip` ("N active jobs"); the app says offline only after
the 8 s grace (`panel::connection::GRACE`), and an offline hub does not still
the ribbon.

<!-- mol:note:topic:macos-delivery -->
## 2026-11-12 — The macOS app delivers notifications and performs row actions

The app registers with `Notifications::Deliver` only inside its bundle, where
`UNUserNotificationCenter` exists (otherwise `DrawOnly`). It PUTs eligibility
built from the blob (`enabled = authorized && !paused && any kind on`,
`notifications/eligibility.rs`), raises every drained notification once with
the hub id as the request identifier, and reports each id exactly once (a
dropped completion reports undelivered). Open, Copy and Log plans live in
`nervi_surface_core::open` / `action`; a Mac adds the Terminal tab by tty
(`extensions.terminal`) and `ssh://Host`. A banner click performs the row's
Open (`app::open_from_notification`).

Settings changes from other processes arrive by polling the blob's bytes every
2 s (`settings_watch`): KVO cannot observe `nervi.settings.v5` (dots are a key
path) and `NSUserDefaultsDidChangeNotification` is in-process only.

<!-- mol:note:topic:notification-roles -->
## 2026-11-11 — Every reader names its notification role

**Rule**: every reader names its notification role explicitly
(`spawn_reader(locator, path, Notifications::…, on_update)`). Draw-only
surfaces (the tmux sidebar) carry a Rust test over `reader_path` that fails if
they ever ask for notifications. Only executors receive notifications and
appear in `/v1/health` `notifying`; `watchers` counts every connection.

<!-- mol:note:topic:terminal-host -->
## 2026-11-03 — A terminal's machine has one name, and the hub gives it

`extensions.terminal.host` is stamped by the hub, never taken from the hook:
`local_jobs_json` writes this machine's `MachineName` (macOS
`<LocalHostName>.local`, else the whole `hostname`, lowercased), and
`apply_remote` writes the `~/.ssh/config` Host that reached a remote machine.
`~/.ssh/config` is the single source: the stanza decides where `ssh` lands, so
the hub and a Cordis tab opened with the same stanza name the same machine.

Why: a Mac's kernel hostname follows its network, and a remote hub's own name
for itself is not the Host a tab was opened with.

"Is this job remote" is `extensions.sshHost` — set only by federation — in
every surface (`nervi_surface_core::machine::ssh_host`, `sshHost` in
`vsc-ext`). A tmux ssh pane reaches a job's machine when its destination is
that Host, by name alone. Machine identity and the machine list live in
`~/.nervi` (`machine-id`, `machines.json`).

Known gaps: a Host that load-balances login nodes can land the hub on another
node than the tab, unless the config shares a ControlMaster; and on a shared
`$HOME` every node reads the same `machine-id`.

## 2026-09-24 — One hook mapper, held by a fixture corpus

**Rule**: hooks forward raw events to `/v1/hook?producer=…`; the hub's
`hook::map::map_event` is the only mapper. `fixtures/hook-events/` is the
contract: each case is `{name}.json` plus `{name}.facets.json` of normalized
facets (every key present, absent → `null`, `ended` → `false`,
`current.startedAt` stripped). `crates/nervi-hub/tests/hook_mapping.rs` diffs
the mapper against every fixture.

**Rule**: contested semantics have one answer. `permissiondenied` ≡
`permissionrequest` (approval). `stopcancelled` ≡ `elicitation` ≡ your turn.
`postcompact` → `"Context compacted — continuing"`. `posttoolusefailure` →
running, `"Failed: {tool}"` (2026-12-23); `stopfailure` → `"Turn failed"`. Supersede ghost →
`"Session ended (superseded)"`. `cwdchanged`, `elicitationresult`,
`taskcreated`/`taskcompleted`, `teammateidle` map to info. `SILENT_NOOP` is an
explicit list of registered events that never paint a facet.

**Rule**: manifests register what the mapper handles; `testing/plugin/test_hook_slots.py`
pins each host's set (and that every Codex command hook carries
`commandWindows`). Job bodies are uniform: actions are location-aware (Open
with `openURL`, Focus with only `focusHint`, always Copy, `open_logs` when
`location.logPath` is set); `current.startedAt` is present on every non-ended
job; extensions drop `""` and `null`; the hub publishes `extensions.slot` and
`extensions.pid`. `JobExtensions` decodes `model`, `agent_type`, `slot`.

## 2026-09-22 — Turn completion is not human attention

A normal Stop with no structured background tasks reports
`current.type=completed`, `attention.level=none`, lifecycle active, no session
outcome: surfaces paint green ("Turn complete"); only SessionEnd removes the
row. Explicit input/approval/review requests attention. An `idle_prompt`
without structured background work is ignored. System waits derive Waiting
(neutral gray), not Attention (orange). Resumed execution suppresses stale
attention paint; terminal success outranks old attention. The macOS panel's
default grouping is Priority (Needs you / Active / Turn complete).

<!-- mol:note:topic:hub-refresh -->
## 2026-09-18 — Panel Refresh is `POST /v1/refresh`

Refresh asks the hub to reap dead local PIDs (`JobStore::reap`) and republish a
frame. It returns the same bare job array as `GET /v1/jobs`. SSE is not torn
down.

<!-- mol:note:topic:debug-logs -->
## 2026-09-18 — Debug logs: tracing + VS Code channel

The hub and every Rust surface, the macOS app included, use `tracing` (stderr +
daily file under the OS log dir: `nervi-hub.log`, `nervi-macos.log`,
`nervi-tmux.log`; `RUST_LOG` / `nervi-hub serve --verbose`). VS Code uses a log
OutputChannel named Nervi. No prompt bodies. Spawners discard hub stdio — the
hub writes its own file.

<!-- mol:note:topic:grok-loopback-ssrf -->
## 2026-09-18 — Grok `type: http` cannot reach the hub

Grok's HTTP hook runner refuses loopback and non-HTTPS URLs (SSRF), so
`http://127.0.0.1:17890/v1/hook` would be dropped fail-open. Grok hooks are
`command` → `hooks/grok-post.js`, which forwards the raw event like `nervi.js`.

<!-- mol:note:topic:notify-lease -->
## 2026-09-18 — One hub; notifications broadcast (2026-11-16)

`nervi-hub ensure` probes `/v1/health` (service `nervi`, protocol 2) and starts
the hub detached when nothing serves; 17890 is the lock. A second
`nervi-hub serve` that loses the bind exits `AlreadyRunning`.

The hub never talks to an OS notification API. It names SSE connections
(`?surface=`) and sends each notification to every executor instance
(`notifications=true`) whose own preferences accept it — no owner election, no
policy, no `/v1/notify`. A one-owner rule silenced Cordis whenever Nervi.app
ran; each surface already has its own switches, so double banners are the
user's choice to turn off there. `/v1/health` lists `watchers` and the
`notifying` labels.

<!-- mol:note:topic:shared-crates -->
## 2026-09-17 — Shared crates and cross-platform rules

**Crate split.** `nervi-platform` (leaf: wire paths, pid liveness) →
`nervi-surface-core` (frames, status, grouping, hub client, ribbon weights) →
the surfaces. `nervi-hub` depends on `nervi-platform` only, never on surface
code, yet shares the `openURL` encoder with every decoder.
`nervi-tmux-surface` keeps only tmux (panes, ps, ssh, ratatui, `summary.rs`).

**The `unsafe` exceptions.** `unsafe_code = "forbid"` cannot be relaxed by an
inner `#[allow]`, so `nervi-platform` (process probes in `src/pid/`) and
`nervi-macos-surface` (AppKit/UserNotifications FFI) opt out of
`[lints] workspace = true` and restate the lints with `deny`. The root
manifest lists both; there are no others.

**Paths are classified by shape, never by host.** A Mac renders a Windows
producer's jobs through a tunnel, so `Path::is_absolute` and `MAIN_SEPARATOR`
are wrong. `nervi_platform::path` decides `Posix | Windows` from the string.
The POSIX output of `to_file_uri` is frozen by golden test.

**Windows PID: no climb.** `hooks.json` uses exec form, so on Windows
`process.ppid` already is the agent host (`nervi.js` `agentPid`); the POSIX
climb exists only to see past a shell wrapper.

**Codex on Windows** uses `commandWindows` (`py -3 …`), because `python3` there
is a Store alias stub.

**Transport** is `reqwest` (async, current-thread runtime private to a `Hub`)
+ `eventsource-stream`, with a per-read idle timeout (`STREAM_IDLE_TIMEOUT`) —
an endless stream needs an idle timeout, not a total budget. Every `Hub` method
stays blocking to its caller.

**Ribbon length carries the count** (`ribbon::length_factor`): one job and
forty must not look the same.

<!-- mol:note:topic:ask-graded-notify -->
## 2026-08-30 — Graded notifications: Ask gate, gentle copy

**Rule**: the default interrupt channel is **Ask reasons** (`input`,
`approval`, `auth`, `permission`, `decision`, `elicitation`, `review`) at
`attention.level ≥ suggested`, on upgrade or first sight. Wait reasons paint
but do not interrupt by default. Intensity: suggested soft + silent; required
may sound; urgent is a separate toggle with calm copy. Failures / unresponsive
/ long success stay independent.

**Aesthetics**: calm verbs ("Your turn", "Ready when you are", "A review is
waiting"); red only for real problems; no CRITICAL / stacked bangs; respect
Pause / quiet hours / mutes.

**Surfaces**: the hub routes; surfaces raise. macOS: OS banners. VS Code:
optional Ask toast (`notify/askToast.ts`) + badge. tmux: `{ask}?` in the default
status format.

<!-- mol:note:topic:vscode-surface -->
## 2026-08-24 — VS Code is a peer surface

Why: macOS and tmux Focus often end in `vscode://` / `cursor://`; once the human
is in the editor, the agent is already a terminal or sidebar in this window.

**Rule**: `vsc-ext/` consumes `GET /v1/stream?surface=vscode`. Native chrome
only (status bar + Activity Bar tree). No reverse control. It may start the hub
through `nervi-hub ensure` (`nervi.hub.spawn`) and never stops it. Focus ranks
pid → this window's terminal, then cwd → here, then folder; a foreign pid or
`file://` is never compared locally. Default filter is All. Status comes from
the hub's `display`. Build is rslib/rspack, extension-host bundle only.

<!-- mol:note:topic:status-palette -->
## 2026-08-24 — Status colors: five rainbow + gray

**Rule**: job status is five rainbow hues (red problem, orange attention, blue
running, violet monitor, green success) plus gray idle; Waiting is neutral
gray. Seven is the ceiling. The hub derives status (`projection.rs`); a
background shell/subagent still executing is **Running**; a monitor-only queue
(`current.type=monitor`, `outcome=partial`) is **Monitor**. Chrome stays
gray/slate.

**Surfaces**: `nervi_surface_core::palette` is the one source (tmux `colors.rs`
maps it to xterm-256, macOS `preferences`).

<!-- mol:note:topic:arch-hub-topology -->
## 2026-08-23 — State hub topology

**Rule**: state authority is the standalone `nervi-hub` daemon
(`crates/nervi-hub`, fixed `127.0.0.1:17890`, port bind = single-instance
lock). Surfaces hold a `GET /v1/stream` SSE connection; connection counts are
for routing only and never stop the daemon. Surfaces are frame-fed read-only
views. Producers never spawn the hub.

## 2026-08-23 — tmux sidebar: selection, preview, remote jobs

**Rule**: one cursor, in the job list, anchored to a **job id**
(`restore_selection`), so a re-sort never slides another job under it. The
bottom panel is a view of the selection: `Ctrl-d`/`Ctrl-u`/`PgDn`/`PgUp`/wheel
scroll it, `Space` folds it, `Shift-Tab` switches Prompt ⇄ Git. `j`/`k` clamp;
`h`/`l`/`Tab` cycle the filter.

**Rule**: the Prompt panel is what the human last asked — `extensions.lastPrompt`
(+ `lastPromptAt`, `PROMPT_MAX` 400), set by the hub mapper on
`UserPromptSubmit` and kept across snapshots by `STICKY_EXTENSIONS`. Never falls
back to the activity summary. The macOS row details read the same field.

**Rule**: job → pane matching is identity first: `extensions.pid` → tty → the
pane on that tty (`PaneRank` compares tty before path/session/window); a row
that matches nothing is skipped, never fatal. The highlight moves and the pane
follows; walk into a pane and the highlight follows you
(`panes::pids_on_tty` + `state::job_running_as`). A pane already in the
sidebar's window is never swapped. Swaps are coalesced (`sync_preview` once per
tick); the memo is keyed on `(job id, pid)`; a pane carries
`@nervi_preview_owner` while a sidebar shows it; a swap is recorded in
`@nervi_preview_swap` so `prefix+q` or the next start undoes a stranded one.
`Enter` settles (`PanePreview::settle`) instead of forgetting what it showed.

**Rule**: a job on another machine matches the pane running ssh to its Host
(`crate::ssh`, clients `ssh`/`autossh`/`mosh`; `-N` tunnels refused). The
preview never mirrors that pane — it is a route to the machine, not the job.
Steering the far side is the hub's (`POST /v1/focus/remote`,
`remote_focus.rs`: one `ssh <host> sh -s`, `BatchMode=yes`, script on stdin,
`switch-client` only when exactly one client is attached); the sidebar's
`RemoteSelector` only submits, fire-and-forget. Not `tmux -CC`: control mode
mirrors a window tree for an emulator; this needs one "select that window".

**Rule**: `prefix + e` on a window without a sidebar opens it focused;
auto-create stays unfocused. `prefix + q` closes and selects the pane the
sidebar interrupted (`@nervi_sidebar_return`). `auto-close` kills a window only
when the sidebar is the last pane (`only_sidebar_remains`). Unit tests build
`AppState` with `PanePreview::detached()` so `cargo test` inside tmux cannot
move real panes.

## 2026-08-23 — Hub and tmux performance rules

- Hub, tmux helper and wiring are Rust; `surfaces/tmux/nervi.tmux` is a
  fail-open trampoline that `exec`s `nervi-tmux-surface install`.
- Hub runtime is `#[tokio::main(flavor = "current_thread")]`; frames are
  coalesced in a 150 ms window (`broadcaster::WINDOW`).
- A frame serialises `JobsSeq` straight from the store — no intermediate
  `Vec<JobView>`; `jobs_json()` serves `GET /v1/jobs` and tests.
- The tmux sidebar rebuilds only when a new snapshot arrives (`Arc::ptr_eq`);
  ratatui draws on input, a new snapshot, or once a second.
- tmux: one `ps -ax` snapshot answers pid→tty, tty→pids and ssh destinations;
  the Git panel is one `status --porcelain=v1 -b`.
- `nervi_platform::path::percent_decode` decodes into bytes, then UTF-8 —
  never byte-as-char.
- `scripts/nervi.sh` keeps EXIT-trap state at script scope.

## 2026-07-23 — Focus, never reverse control

- Nervi does not approve, submit input or chat. It makes attention clear and
  Focus first-class.
- `location.openURL`: IDE deep link when the host is an IDE, else a `file://`
  workspace URI; `focusHint` = producer · project · host · path.
- Row actions: **Open / Focus** first, then Copy. A notification click opens
  the job.
- Honest copy: "Your turn in agent" / "Approval needed in agent" — return to the
  agent UI, never "Type here".

## 2026-07-22 — Ribbon motion

The menu bar ribbon always eases length and segment changes. Ambient styles
(`RibbonMotion`: transitionsOnly | breathe | shimmer | statusPulse | full) are
chosen in Settings → General, gated by `animationsEnabled` and Reduce Motion.

## 2026-07-22 — SessionStart is starting/Ready, not Running

- SessionStart → `lifecycle=active`, `current.type=starting`, summary "Ready",
  no attention.
- `starting` / `idle` / `booting` → Inactive; the first UserPromptSubmit flips
  to thinking → Running.

## 2026-07-22 — Session leave paths

- SessionEnd (`endReason` + outcome) → evict.
- Same UI `slot` + new SessionStart → the previous session ends `superseded`.
- Local PID reaping: `extensions.pid` + the hub's 5 s maintenance tick; a dead
  local process ends `process_gone`.
- No manual Dismiss — only the paths above.

## 2026-07-22 — Public docs (website removed 2026-12-06)

- Each part's README is its handbook, indexed in the root README; there is no
  repo `docs/` and no website.
- One job per conversation; subagents only refine the main `current`; tool
  noise with `agent_id` set is ignored (except permission / lifecycle brackets).

## Cordis list is drawn by Cordis (2026-11-16)

The Cordis plugin has no HTML view. Its background page sends the job list with
`panel.set` (`model.panel`); Cordis draws it as a menu over the ribbon, left
edge on the ribbon, with the component its own host picker is built from
(`cordis_ui::menu` / `MenuView`, fed by `Plugin::status_panel`). Presses come back as `panel` events with ids from `model.panel`'s
`presses` map. An HTML panel drifted from Cordis's look on every Cordis change,
so a list-and-status plugin uses the host's vocabulary (dot, text, header,
divider, button); a plugin that truly needs its own drawing is the exception.
No `host.menu`: grouping is a toolbar button that steps through the modes.

## 2026-12-05 — macOS polish decisions

- **Why the hub is not reachable is the reader's to say.** `JobsSnapshot.problem`
  (`HubProblem`: Missing, Failed, Incompatible) comes from `ensure` and the
  frame decoder; the panel's empty state and the tooltip only word it. Retry
  wakes the reader's backoff (`JobsStore::retry_now`); it never POSTs to a hub
  that is not there.
- **Permission after the coach.** On first run the notification prompt waits
  until the coach finishes (`PermissionStep`); a panel that closes on blur
  would otherwise lose the coach to the system alert.
- **Row actions run off the main thread.** `RowActions::perform` is
  `Send + Sync` and runs on the background executor; the terminal tab is
  focused by `osascript` (Terminal or iTerm2, only if running) with a 60 s
  limit, so an Automation prompt never stalls the panel. No `unsafe` there.
- **Open at Login is macOS's state** (`SMAppService.mainApp`), not a blob key.
- **⌃⌥N is opt-in** (`panelShortcutEnabled`): a system-wide key belongs to
  the user; a failed registration is shown in Settings.
- **Typing filters the panel** (name, alias, id, project; a group stays when
  a member matches). Presentation only; hub order is untouched. A leading
  Space still expands the focused row.
- **The panel's tick follows its labels.** It wakes when the soonest age label
  changes (`display::seconds_until_label_changes`), every second only while a
  message, "Copied", an armed Clear or the offline grace is counting.
- **Theme inputs are read per change, not per render**
  (`panel::theme::environment_changed`, woken by appearance, accent and
  accessibility observers). Settings' parsed blob is cached the same way
  (`settings::reload`), and hub frames redraw Settings only on Notifications.
- **Diagnostics never carry a job's words**: versions, connection states and
  counts only.
- **Logs keep 14 daily files** per component (hub and surfaces).

## 2026-12-05 — Hub hardening

- **Web pages are refused** (`guard::same_machine_only`): no CORS header;
  `Host` must be a loopback name (any port: federation reaches a remote hub
  through a forward on a random one); a non-loopback `Origin` gets 403. No
  client of the hub is a browser — Cordis's network goes through its host.
- **SIGTERM stops the hub like Ctrl-C**, and `serve` stops every machine
  connection before returning so no `ssh -N` outlives it.
- **Anonymous sessions** are `anon-<FNV-1a of the cwd>`; stable across builds.
- **Poisoned locks are recovered** everywhere in the hub, federation included.
- **Per-instance notification preferences** are trimmed to connected
  instances past 64 entries (each surface launch is a new instance).
- **tmux install** keeps the user's hooks (Nervi's sit at index 87) and
  `prefix+q` stays `display-panes` outside a focused sidebar. The repo-root
  `nervi.tmux` is TPM's entry.
- **Terminal tab**: Terminal and iTerm2 by tty, then Ghostty 1.3+ by folder
  (only when exactly one Ghostty terminal has it). Values go to `osascript`
  as argv.

## 2026-12-05 — Hub upgrade, caps and contrast

- **Upgrade handshake.** `/v1/health` carries `release` (the crate version;
  `version` stays the pinned contract literal). `nervi-hub ensure` asks a hub
  of a strictly older release to stop (`POST /v1/shutdown`) and starts its
  own; equal or newer is reused, so two installs never take turns. While the
  old hub exits only a refused connection ends the wait.
- **No admin token.** With the Host/Origin guard, only this user's own
  processes reach the hub, and they could read any token a surface could.
- **Local open jobs are capped at 500**; past it the stalest ends `evicted`.
  Quiet rows otherwise stay (a session may wait days).
- **Text on an accent is white unless white falls below 3:1**, then dark
  (orange, green, yellow, dark graphite). Theme contrast floors are tests.
- **Animated ribbon CPU is AppKit's** (`setImage` relayout + replicant
  snapshots). Drawing into the button's layer would skip the replicant path
  that other displays' menu bars copy from, so it stays.

## 2026-12-05 — First launch on a real Mac, release packaging

- **Fresh-launch walkthrough** (settings exported, cleared, restored) found two
  bugs no unit test saw: the coach anchored to the status item's empty rect
  before AppKit placed it (opened off the bottom-left), and the last coach
  page was taller than the default panel (Done unreachable). Both fixed.
- **Per-app appearance for screenshots** without touching the user's system:
  `open Nervi.app --args -NSRequiresAquaSystemAppearance YES` (light),
  `-AppleInterfaceStyle Dark`, `-AppleAccentColor <n>`. Drive the panel with
  System Events `AXPress` on its labelled buttons.
- **Release bundle** (`--package`): release profile, hub signed before the
  app, hardened runtime + `Nervi.entitlements` with a Developer ID, DMG and a
  generated cask. A release app ranks its bundled hub first.
- **No in-app updater**: Homebrew updates the app; `ensure` updates the hub.

## Opening for a sandboxed surface (2026-12-16)

Cordis is sandboxed and can bring forward only its own tabs; Nervi.app is not
sandboxed and reaches Terminal/iTerm2 through `osascript`. So the Cordis
plugin tries `host.focus` first and, on a miss, asks the hub
(`POST /v1/focus {jobId}`). The hub never opens anything itself: it hands the
job to every stream that said `opens=true` (Nervi.app) in its next frame
(`openRequests`, filtered per connection like notifications), and that surface
runs its own row Open and answers `POST /v1/focus/result {id, opened}`. The
asker waits at most 4 s, because Cordis's own writes give up at 5 s and see
only the status: 200 opened, 409 nobody could, 503 no opener attached, 404 no
such job.

## Notifications tell what stands (2026-12-23)

The hub log held 60 iPhone notices from days of use, 20 of them "failure": a
single tool call that failed counted as one while the agent went on. It is now
ordinary running work; only `StopFailure` is a failure. Any other state is told once it has stood for 10 s
(`notification::SETTLE`); the broadcaster wakes itself for that, since no
change brings a frame. A job that ended is told at once: it is in one frame's
`departed` only, and does not change its mind.

"Away" no longer needs Nervi.app: the hub reads the lock and idle time itself
(`nervi_platform::presence`) once no surface has reported for 30 s. Before
that, a Mac with only the hub and Cordis running counted as away for good.

## Permission prompts that need nobody (2026-12-24)

Matched against the sessions' own transcripts, 206 notices of eleven days were:
88 single failed commands (82 went on by themselves within 30 s), 97 turn
ends (the person's next prompt followed nearly every one: real) and 19 asks. Of
the asks, the command prompts came from sessions with permissions bypassed,
where only Claude Code's check on dangerous removals still prompts. Left alone
it refuses after 120 s and the agent goes on; seen in the transcripts, not in
its documentation. `hook::approval` marks those `attention.deferrable`, and a
prompt nobody has yet confirmed (`permission_prompt`, six seconds later) as
well: no hook says that a prompt was answered, so a long command allowed at
once looked like one still waiting. Both still paint the row orange.
