# Nervi for VS Code

A peer surface of the macOS menu-bar app and the tmux sidebar. It does not
run agents and does not own state. It holds one `GET /v1/stream?surface=vscode`
against `nervi-hub` on `127.0.0.1:17890` and paints jobs in the status bar
and the Activity Bar.

## Develop

```bash
cd vsc-ext
npm install
npm test
npm run watch
```

Then Run and Debug → **Run Nervi Extension** (F5), or:

```bash
./scripts/nervi.sh --vscode
```

## Invariants

Display only: Focus and Copy. No approve / cancel / submit. System
banners stay on the macOS surface; this extension may show a gentle Ask
toast (default on). The hub port is not configurable.
