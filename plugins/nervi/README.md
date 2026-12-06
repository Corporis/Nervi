# nervi

Marketplace plugin: push Claude Code / Codex / Grok **session lifecycle** into nervi-hub (`http://127.0.0.1:17890`).

Each host uses **its official native hook type and language**:

| Host | Official type | Native script |
|------|---------------|---------------|
| Claude Code | `command` exec form (`node` + `args`) | `hooks/nervi.js` |
| Codex | `command` (`python3 ${PLUGIN_ROOT}/…`) | `hooks/nervi.py` |
| Grok | `command` | `hooks/grok-post.js` POSTs stdin to `/v1/hook`. Grok `type: http` blocks loopback (SSRF). |

All three entry points only collect source metadata and forward raw events to `/v1/hook?producer=…`. Event mapping and task state live in the main hub crate. Multiple hook registrations correspond to different host lifecycle events, not independent task implementations.

Fail-open: bounded network time, always exit 0. Start the local authority with `nervi-hub ensure` before using a surface.

## Install

```text
# Claude Code
/plugin marketplace add Corporis/Nervi
/plugin install nervi@nervi
```

```bash
codex plugin marketplace add Corporis/Nervi
codex plugin add nervi@nervi
```

## Develop

```bash
python3 testing/plugin/test_nervi_hook.py
node --test plugins/nervi/hooks/nervi.test.js
cargo test -p nervi-hub hook   # all producer mappings in the hub
python3 -B scripts/check-plugin.py
```

Local Codex desktop import: select this `plugins/nervi` folder (the entry manifest is `.codex-plugin/plugin.json`, pointing to `hooks/codex.json`). Enable the plugin and trust its hooks in Codex. Do not import the repository root. Run the package check before importing: Python bytecode and cache directories are forbidden.
