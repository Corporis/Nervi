<p align="center">
  <img src="assets/logo.png" alt="Nervi" width="160" />
</p>

# Nervi

**An open nerve for everything your machines run.**

Every agent, build, and long job reports through one open protocol into a single strip of color in your menu bar or tmux, and every line of it is open source.

- **Open protocol** — one `POST http://127.0.0.1:17890/v1/snapshot` is the entire integration contract, documented and versioned.
- **Open surfaces** — the macOS menu bar, the tmux sidebar, and the VS Code extension are plain clients of the same open stream, so nothing stops you writing another.
- **Open by proof** — runtime state lives only in memory on loopback, and the MIT-licensed source that proves it is public.

On macOS, opening Nervi again shows the existing menu-bar panel. Opening `nervi://settings` brings up Settings in the same instance.

Click the menu-bar ribbon to see each job’s name, activity, status and elapsed time. The footer shows the grouping and the running and attention counts. Click a row to open the job or its arrow to show details. Choose visible fields in **Settings → General → Panel Columns**.

**Settings → Appearance** previews the current ribbon colors and size without animation. Adjust length and thickness under **Ribbon Size** and animation under **Motion**. The preview follows the latest snapshot, including the last known jobs when the hub is offline.

Open **Settings → Appearance → Status Colors** and click a status to open the system color picker. Choose a custom color or one of the preset swatches. **Default** restores that status, and **Restore Defaults** restores the whole palette.

## Documentation

Each part's README is its handbook:

| Part | Read |
|------|------|
| Hooks for Claude, Codex, Grok | [`plugins/nervi`](./plugins/nervi/README.md) |
| Windows GPUI panel and tray | [Windows surface](./crates/nervi-windows-surface/README.md) |
| MolQ job status | [`plugins/molq`](plugins/molq/) |
| tmux sidebar | [`surfaces/tmux`](./surfaces/tmux/README.md) |
| VS Code / Cursor | [`vsc-ext`](./vsc-ext/README.md) |
| Cordis plugin | [`surfaces/cordis`](./surfaces/cordis/README.md) |

Agent-facing layout: [`CLAUDE.md`](./CLAUDE.md) · [`AGENTS.md`](./AGENTS.md).

## Quick commands

```bash
python3 scripts/check.py                         # every check a commit and CI run on this host
./scripts/nervi.sh --help                        # dev launcher (explicit flags)
./scripts/nervi.sh --run                         # build + open Nervi.app (macOS menu bar)
./scripts/nervi.sh --demo                        # sample jobs (hub must be up)
```

## Layout

```
CLAUDE.md / AGENTS.md   Agent harness (router)
.claude/notes/          Passive agent notes
plugins/nervi/          Marketplace hooks (Claude Node, Codex Python, Grok HTTP)
crates/                 Rust: nervi-hub (daemon, POST /v1/hook mapper), nervi-surface-core,
                        nervi-platform, nervi-tmux-surface,
                        nervi-macos-surface (Nervi.app, the macOS menu-bar app),
                        nervi-awake-helper (closed-lid helper)
surfaces/cordis/        Cordis web plugin
surfaces/tmux/          tmux plugin surface (TPM entry)
testing/                Cordis model tests, plugin hook tests
vsc-ext/                VS Code / Cursor surface (status bar + Activity Bar)
fixtures/ · scripts/ · assets/
```

## Project

[CHANGELOG](./CHANGELOG.md) · [CONTRIBUTING](./CONTRIBUTING.md) (including how to release) · [SECURITY](./SECURITY.md)

## License

[MIT](./LICENSE) — use it, fork it, ship your own surface against the protocol.

## macOS TestFlight builds

Open `apple/Nervi.xcodeproj` and archive the shared Nervi scheme. The Xcode target packages the menu-bar app and the hub together. The sandboxed build supports idle-sleep prevention while the lid is open. The standalone DMG also includes the privileged helper for closed-lid operation.

Edit `apple/project.yml` to change the project, then run `xcodegen generate --spec apple/project.yml` and commit the generated project. The Xcode Cloud workflow archives pushes to `master`. TestFlight distribution is manual.
