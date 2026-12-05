<p align="center">
  <img src="assets/logo.png" alt="Nerve" width="160" />
</p>

# Nerve

**An open nerve for everything your machines run.**

Every agent, build, and long job reports through one open protocol into a single strip of color in your menu bar or tmux, and every line of it is open source.

- **Open protocol** — one `POST http://127.0.0.1:17890/v1/snapshot` is the entire integration contract, documented and versioned.
- **Open surfaces** — the macOS menu bar, the tmux sidebar, and the VS Code extension are plain clients of the same open stream, so nothing stops you writing another.
- **Open by proof** — runtime state lives only in memory on loopback, and the MIT-licensed source that proves it is public.

## Documentation (website)

Product docs are **not** in a `docs/` folder. They live on the site handbook:

| Topic | Local path |
|-------|------------|
| Home hub | http://localhost:3000/ |
| macOS / tmux / VS Code | …/#macos · …/#tmux · …/#vscode |
| Docs hub | …/docs |

```bash
cd index && npm install && npm run dev
```

Source of truth for handbook copy: [`index/src/docs/content.ts`](./index/src/docs/content.ts).

Agent-facing layout: [`CLAUDE.md`](./CLAUDE.md) · [`AGENTS.md`](./AGENTS.md).

## Quick commands

```bash
python3 scripts/check.py                         # every check a commit and CI run on this host
./scripts/nerve.sh --help                        # dev launcher (explicit flags)
./scripts/nerve.sh --run                         # build + open Nerve.app (macOS menu bar)
./scripts/nerve.sh --demo                        # sample jobs (hub must be up)
```

## Layout

```
CLAUDE.md / AGENTS.md   Agent harness (router)
.claude/notes/          Passive agent notes
plugins/nerve/          Marketplace hooks (Claude Node, Codex Python, Grok HTTP)
crates/                 Rust: nerve-hub (daemon, POST /v1/hook mapper), nerve-surface-core,
                        nerve-platform, nerve-tmux-surface,
                        nerve-macos-surface (Nerve.app, the macOS menu-bar app)
surfaces/tether/        Tether web plugin
surfaces/tmux/          tmux plugin surface (TPM entry)
testing/tether/         Tether model tests
vsc-ext/                VS Code / Cursor surface (status bar + Activity Bar)
index/                  Marketing site + /docs SPA
fixtures/ · scripts/ · assets/
```

## Project

[CHANGELOG](./CHANGELOG.md) · [CONTRIBUTING](./CONTRIBUTING.md) (including how to release) · [SECURITY](./SECURITY.md)

## License

[MIT](./LICENSE) — use it, fork it, ship your own surface against the protocol.
