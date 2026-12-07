# AGENTS.md

Agent entry for Codex / Grok / other harnesses. Same contract as [`CLAUDE.md`](./CLAUDE.md).

## Repo map

- **macOS app:** `crates/nervi-macos-surface/` → `Nervi.app` (Rust + GPUI, the only UI framework; display surface) + `crates/nervi-awake-helper/` (root helper for a closed lid)
- **Windows tray app:** `crates/nervi-windows-surface/` (shared GPUI panel, Settings and ribbon)
- **Surfaces:** `surfaces/cordis/`, `surfaces/tmux/` — named for their host app
- **Cordis tests:** `testing/cordis/` — model tests
- **Plugin tests:** `testing/plugin/`
- **VS Code surface:** `vsc-ext/` (rslib/rspack; `cd vsc-ext && npm test`)
- **Plugin:** `plugins/nervi/hooks/` — Claude `nervi.js` (Node exec), Codex `nervi.py` (python3), Grok `grok-post.js` (command POST; Grok `type: http` cannot reach loopback)
- **Hook tests:** `python3 testing/plugin/test_nervi_hook.py` · `node --test plugins/nervi/hooks/nervi.test.js`
- **Public docs:** each part's README (`plugins/nervi/`, `surfaces/*/`, `vsc-ext/`), indexed in the root README
- **See the UI without a window:** `./scripts/nervi.sh --snapshot <dir>` (panel, ribbon, Settings → PNGs + `tokens.json`)
- **Agent notes:** `.claude/notes/`

No `docs/` directory.

## Commands

See [`CLAUDE.md`](./CLAUDE.md#commands): one list, kept in one place.

## Hard rules

- Hub is the only task authority on each machine. Plugins forward raw events; surfaces replace protocol-v2 snapshots and keep UI state only.
- SSH, lifecycle, status, ordering, summaries and notification policy belong exclusively to the hub. `nervi-hub ensure` starts a resident singleton; surfaces never stop it.
- One job per conversation; fail-open hooks; fixed loopback ingest; no free-text status inference.
- User-facing behaviour is documented in the README of the part that has it.
