# Contributing

## Set up

You need macOS 26 or later, Xcode's command line tools, Rust (the version in
`Cargo.toml`), Node, Python 3 and [prek](https://prek.j178.dev).

```bash
prek install                    # the commit gate, once per clone
python3 scripts/check.py        # everything a commit and CI run on this host
./scripts/nervi.sh --run        # build and open Nervi.app
./scripts/nervi.sh --help       # every other launcher and verify step
```

Read [`CLAUDE.md`](./CLAUDE.md) before changing behaviour. Its invariants are
the product: one job per conversation, hooks never block an agent, status
comes only from structured fields, the hub is the only authority, surfaces
only display, and no compatibility shims.

## Changes

- Write the test first, then the change. `scripts/check.py` must pass.
- User-facing behaviour is documented in the README of the part that has it
  (`plugins/nervi/`, `surfaces/*/`, `vsc-ext/`).
- Commit messages: `<type>: <description>`, where the type is one of `feat`,
  `fix`, `refactor`, `docs`, `test`, `chore`, `perf` or `ci`.
- Add a line to [`CHANGELOG.md`](./CHANGELOG.md) under **Unreleased**.

## Releasing

The release number is the Cargo workspace's `version`;
`scripts/check-versions.py` holds the VS Code extension and the Cordis
plugin to it. The marketplace plugin (`plugins/nervi`) has its own
number, which agents compare to decide whether to update it.

1. Set the version, move **Unreleased** in `CHANGELOG.md` under it, and
   commit.
2. Build, sign and notarize the macOS app:

   ```bash
   xcrun notarytool store-credentials nervi   # once
   ./scripts/nervi.sh --package --sign "Developer ID Application: …" --notarize nervi
   ```

   This leaves `target/package/Nervi-<version>.dmg` and the Homebrew cask
   `target/package/nervi.rb`.
3. Tag `v<version>`, publish a GitHub release with the DMG, and copy
   `nervi.rb` into the tap's `Casks/`.
4. Publish the VS Code extension from `vsc-ext/`: `npx vsce publish` to the
   Visual Studio Marketplace and `npx ovsx publish` to Open VSX.

Nervi.app does not update itself: Homebrew does (`brew upgrade --cask
nervi`). A newer `nervi-hub` replaces an older running one when it starts.

## macOS TestFlight builds

Open `apple/Nervi.xcodeproj` and archive the shared Nervi scheme. The Xcode target packages the menu-bar app and the hub together. The sandboxed build supports idle-sleep prevention while the lid is open. The standalone DMG also includes the privileged helper for closed-lid operation.

Edit `apple/project.yml` to change the project, then run `xcodegen generate --spec apple/project.yml` and commit the generated project. The Xcode Cloud workflow archives pushes to `master`. TestFlight distribution is manual.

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

## Pictures

The README's pictures are drawn by the app, off screen, over sample jobs:
`python3 scripts/readme_media.py` (needs Pillow). It runs
`./scripts/nervi.sh --snapshot`, which an agent can also use on its own to see
the panel, the ribbon and Settings without opening a window.
