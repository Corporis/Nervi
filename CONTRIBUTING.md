# Contributing

## Set up

You need macOS 14 or later, Xcode's command line tools, Rust (the version in
`Cargo.toml`), Node and Python 3.

```bash
python3 scripts/check.py        # everything a commit and CI run on this host
./scripts/nerve.sh --run        # build and open Nerve.app
./scripts/nerve.sh --help       # every other launcher and verify step
```

Read [`CLAUDE.md`](./CLAUDE.md) before changing behaviour. Its invariants are
the product: one job per conversation, hooks never block an agent, status
comes only from structured fields, the hub is the only authority, surfaces
only display, and no compatibility shims.

## Changes

- Write the test first, then the change. `scripts/check.py` must pass.
- User-facing behaviour is documented in the handbook,
  `index/src/docs/content.ts`, in English and Chinese.
- Commit messages: `<type>: <description>`, where the type is one of `feat`,
  `fix`, `refactor`, `docs`, `test`, `chore`, `perf` or `ci`.
- Add a line to [`CHANGELOG.md`](./CHANGELOG.md) under **Unreleased**.

## Releasing

The release number is the Cargo workspace's `version`;
`scripts/check-versions.py` holds the VS Code extension, the Tether plugin
and the site to it. The marketplace plugin (`plugins/nerve`) has its own
number, which agents compare to decide whether to update it.

1. Set the version, move **Unreleased** in `CHANGELOG.md` under it, and
   commit.
2. Build, sign and notarize the macOS app:

   ```bash
   xcrun notarytool store-credentials nerve   # once
   ./scripts/nerve.sh --package --sign "Developer ID Application: …" --notarize nerve
   ```

   This leaves `target/package/Nerve-<version>.dmg` and the Homebrew cask
   `target/package/nerve.rb`.
3. Tag `v<version>`, publish a GitHub release with the DMG, and copy
   `nerve.rb` into the tap's `Casks/`.
4. Publish the VS Code extension from `vsc-ext/`: `npx vsce publish` to the
   Visual Studio Marketplace and `npx ovsx publish` to Open VSX.

Nerve.app does not update itself: Homebrew does (`brew upgrade --cask
nerve`). A newer `nerve-hub` replaces an older running one when it starts.
