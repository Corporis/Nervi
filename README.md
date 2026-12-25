<p align="center">
  <img src="assets/logo.png" alt="" width="128" />
</p>

<h1 align="center">Nervi</h1>

<p align="center">
  <strong>A nervous system for your work.</strong><br />
  Know what every agent, build and long job is doing, on every machine, without looking.
</p>

<p align="center">
  <a href="#get-nervi">Get Nervi</a> ·
  <a href="#where-you-see-it">Surfaces</a> ·
  <a href="#one-open-protocol">Protocol</a> ·
  <a href="./LICENSE">MIT</a>
</p>

<p align="center">
  <img src="docs/media/panel.png" alt="The Nervi panel: six jobs from agents and builds, each with its state and how long it has run" width="460" />
</p>

---

## Stop checking. Get told.

You start an agent, kick off a build, leave a training run going on another
machine, and then you keep going back to look. Nervi turns all of it into one
thin strip of colour in your menu bar. Blue is working, amber wants you, red
failed, green is done. You look only when the colour tells you to.
Click the ribbon to toggle the jobs panel. Right-click to open the task menu, including Settings.

<p align="center">
  <img src="docs/media/jobs.gif" alt="Jobs arrive in the panel one after another" width="460" />
</p>

- **Claude Code, Codex and Grok** report the moment they need an answer.
- **Builds, tests and batch jobs** report through one HTTP call.
- **Machines you SSH into** report to their own hub, and you subscribe to the ones you choose.

## The detail when you want it

Click the ribbon for the panel: every job, what it is doing, its state and
how long it has run. Open a job to read the prompt it is waiting on, where it
runs, and what it did last. A click takes you to the terminal or editor it
lives in.

<p align="center">
  <img src="docs/media/panel-expanded.png" alt="A job opened in the panel: the prompt waiting for you, the project, the machine and recent steps" width="460" />
</p>

## Where you see it

One stream from the hub, the same jobs everywhere you work.

| The macOS menu bar | tmux | VS Code and Cursor |
|---|---|---|
| <img src="docs/media/tray-menu.png" alt="The menu bar ribbon's menu" width="260" /> | <img src="docs/media/tmux.png" alt="The tmux sidebar: jobs grouped by machine, with the selected job's prompt" width="260" /> | <img src="docs/media/vscode.png" alt="Nervi in VS Code: jobs in the side bar and a status item" width="260" /> |

It also lives in [Cordis](https://github.com/Corporis/Cordis), the SSH terminal
from the same hands, so your jobs sit beside your sessions.

## Make it yours

Choose which columns the panel shows, how long and thick the ribbon is, how
much it moves, and the colour of each state. Keep Awake holds off sleep while
agents are still working, and lets go when they finish.

<p align="center">
  <img src="docs/media/appearance.png" alt="Settings, Appearance: the ribbon's size and motion and the colour of each state" width="620" />
</p>

## Quiet by design

- **No control.** Nervi never runs, approves or types into an agent. It only shows what they report.
- **No cloud.** Jobs travel over loopback and SSH. Nothing leaves your machines.
- **No history.** State lives in memory and is gone when the hub stops.
- **Never in the way.** Hooks are fail-open: if Nervi is not running, your agents never wait for it.

## One open protocol

Anything that can make an HTTP request can report in:

```bash
curl -X POST http://127.0.0.1:17890/v1/snapshot \
  -H 'content-type: application/json' \
  -d @- <<'JSON'
{
  "alias": "gpu-box",
  "machineKind": "linux",
  "jobs": [{
    "id": "claude-code:sess_1",
    "kind": "session",
    "name": "nervi",
    "producer": { "id": "claude-code", "kind": "agent.claude" },
    "lifecycle": "active",
    "current": { "type": "thinking" },
    "attention": { "level": "none" },
    "health": "ok",
    "version": 1
  }]
}
JSON
```

That one `POST` is the whole integration contract, documented and versioned.
The menu bar, the tmux sidebar and the VS Code extension are ordinary clients of
the same stream, so nothing stops you writing your own.

## Get Nervi

Nervi 0.1 is built from source on a Mac:

```bash
git clone https://github.com/Corporis/Nervi && cd Nervi
./scripts/nervi.sh --run      # builds and opens Nervi.app in the menu bar
./scripts/nervi.sh --demo     # fills it with sample jobs to look at
```

Then connect what you use:

| To see | Install |
|---|---|
| Claude Code, Codex, Grok | [the Nervi hooks](./plugins/nervi/README.md) |
| tmux | [the sidebar](./surfaces/tmux/README.md) |
| VS Code or Cursor | [the extension](./vsc-ext/README.md) |
| Cordis | [the plugin](./surfaces/cordis/README.md) |
| MolQ jobs | [the MolQ reporter](./plugins/molq/) |
| Windows | [the Windows panel and tray](./crates/nervi-windows-surface/README.md) |

## For developers and agents

Every picture above is drawn by the app itself, off screen, over sample jobs:
`./scripts/nervi.sh --snapshot <dir>` writes the panel, the ribbon and Settings
as PNGs, so an agent can see the interface without opening a window, and
`python3 scripts/readme_media.py` redraws this page. How to build, check and
release is in [CONTRIBUTING](./CONTRIBUTING.md); agents start at
[`CLAUDE.md`](./CLAUDE.md) and [`AGENTS.md`](./AGENTS.md).

[Changelog](./CHANGELOG.md) · [Security](./SECURITY.md) · [MIT License](./LICENSE)
