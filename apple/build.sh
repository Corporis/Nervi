#!/bin/bash
set -euo pipefail
cd "$SRCROOT/.."
export PATH="$HOME/.cargo/bin:/opt/homebrew/opt/rustup/bin:/opt/homebrew/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
profile=debug
args=()
if [[ "$CONFIGURATION" == Release ]]; then
  profile=release
  args+=(--release)
  export CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
  export CARGO_PROFILE_RELEASE_STRIP=none
  export CARGO_PROFILE_RELEASE_SPLIT_DEBUGINFO=packed
fi
cargo build --locked ${args[@]+"${args[@]}"} -p nervi-macos-surface -p nervi-hub
out="$CARGO_TARGET_DIR/$profile"
bin="$TARGET_BUILD_DIR/$EXECUTABLE_FOLDER_PATH"
mkdir -p "$bin"
install -m 755 "$out/nervi-macos-surface" "$TARGET_BUILD_DIR/$EXECUTABLE_PATH"
install -m 755 "$out/nervi-hub" "$bin/nervi-hub"
codesign --force --sign "${EXPANDED_CODE_SIGN_IDENTITY:--}" --entitlements "$SRCROOT/Hub.entitlements" "$bin/nervi-hub"
if [[ "$profile" == release ]]; then
  mkdir -p "$DWARF_DSYM_FOLDER_PATH"
  rsync -aL "$out/nervi-macos-surface.dSYM/" "$DWARF_DSYM_FOLDER_PATH/$DWARF_DSYM_FILE_NAME/"
  rsync -aL "$out/nervi-hub.dSYM/" "$DWARF_DSYM_FOLDER_PATH/nervi-hub.dSYM/"
fi
