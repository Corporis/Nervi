#!/bin/bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
if ! command -v rustup >/dev/null; then
  brew install rustup
  export PATH="$(brew --prefix rustup)/bin:$PATH"
fi
rustup default stable
if ! xcrun --sdk macosx metal --version >/dev/null 2>&1; then
  xcodebuild -downloadComponent MetalToolchain
fi
