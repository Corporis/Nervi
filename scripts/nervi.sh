#!/usr/bin/env bash
# Nervi — single dev + verify launcher (explicit flags only; no surprise demo data).
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# The hub port is fixed — it doubles as the single-instance lock
# (crates/nervi-hub/src/cli.rs), so there is nothing here to parameterise.
readonly NERVI_BASE="http://127.0.0.1:17890"
readonly NERVI_FIXTURE="$ROOT/fixtures/demo_snapshot.json"
readonly NERVI_APP="$ROOT/target/Nervi.app"
# The oldest macOS the app's icon is compiled for.
readonly NERVI_MIN_MACOS="26.0"

# What the EXIT traps below clean up. Script scope on purpose: a trap fires
# after the function that armed it has returned, and `set -u` turns a local
# that went out of scope into a failure on the way out ("nervi_hub_pid: unbound
# variable") — after the checks themselves have already passed.
nervi_hub_pid=""
nervi_hub_log=""
nervi_tmux_label=""
nervi_tmux_helper=""
nervi_remote_dir=""
nervi_snapshot_home=""
# The two isolated tmux servers of --snapshot-tmux: the window drawn, and the
# one whose pane shows it whole.
readonly NERVI_SNAPSHOT_TMUX="nervi-snapshot"
readonly NERVI_SNAPSHOT_TMUX_VIEW="nervi-snapshot-view"
# The VS Code --snapshot-vscode launches, and its scratch folder.
readonly NERVI_VSCODE_BIN="/Applications/Visual Studio Code.app/Contents/MacOS/Code"
nervi_snapshot_scratch=""

nervi_fail() {
  echo "FAIL: $*" >&2
  exit 1
}

# Poll /v1/health until the hub answers, giving up if it dies or the ticks run
# out. Echoes nothing; returns non-zero so the caller can dump its own log.
nervi_wait_health() {
  local pid="$1" ticks="$2"
  for _ in $(seq 1 "$ticks"); do
    if curl -sf "$NERVI_BASE/v1/health" >/dev/null 2>&1; then
      return 0
    fi
    kill -0 "$pid" 2>/dev/null || return 1
    sleep 0.1
  done
  return 1
}

nervi_port_free() {
  ! curl -sf "$NERVI_BASE/v1/health" >/dev/null 2>&1
}

nervi_usage() {
  cat <<'EOF'
Usage: ./scripts/nervi.sh [options]

Dev launcher and verify harness. Nothing runs unless you pass a flag.

Dev options (combine as needed):
  --build              cargo build --workspace --release
  --run                build + open the macOS app (quits a running one)
  --package            release Nervi.app in target/package/Nervi-<version>.dmg
                       (ad hoc; add --sign <Developer ID> [--notarize <profile>])
  --build-app          build the macOS app bundle (target/Nervi.app); its
                       debug nervi-hub starts only when no installed hub is found
  --tmux               cargo install nervi-hub + nervi-tmux-surface; wire ~/.tmux.conf
  --tmux-reload        tmux source-file ~/.tmux.conf
  --cordis             install or update surfaces/cordis in Cordis (then Settings →
                       Extensions → Nervi → Reload)
  --demo               POST fixtures/demo_snapshot.json (hub must already be up)

Verify / test (each is standalone):
  --verify-loop        ingest contract E2E (needs hub on :17890)
  --snapshot <dir>     draw the panel, ribbon and Settings off screen to PNGs in
                       <dir>, with tokens.json (sample jobs; no window, no hub)
  --snapshot-tmux <dir>
                       the tmux sidebar over the same sample jobs, beside a shell
                       in a fixed-size window of an isolated tmux server:
                       <dir>/tmux-window.ansi (capture-pane -e of the whole window)
                       and tmux-window.json (its cols and rows); no hub
  --snapshot-vscode <dir>
                       the VS Code extension's own views over the same sample
                       jobs, in a VS Code of its own (portable: none of your
                       settings or extensions), captured over DevTools:
                       <dir>/vscode-dark.png and vscode-jobs-dark.png; no hub.
                       Its window shows on screen while it draws
  --verify-tmux        tmux surface E2E (isolated tmux server)
  --verify-remote      a machine that drops off shows its jobs offline (fake ssh)
  --verify-vscode      VS Code surface unit tests
  --vscode             watch the VS Code extension (F5 in a vsc-ext window)
  --check-plugin       reject forbidden plugin package files

  -h, --help           show this help

Examples:
  ./scripts/nervi.sh --run
  ./scripts/nervi.sh --build --tmux --tmux-reload
  ./scripts/nervi.sh --demo
  ./scripts/nervi.sh --snapshot target/snapshot
  ./scripts/nervi.sh --snapshot-tmux target/snapshot
  ./scripts/nervi.sh --snapshot-vscode target/snapshot
  ./scripts/nervi.sh --verify-loop
EOF
}

nervi_ensure_tmux_conf() {
  local conf="${HOME}/.tmux.conf"
  local entry="run-shell ${ROOT}/surfaces/tmux/nervi.tmux"
  local marker="# nervi tmux surface"

  if [[ ! -f "$conf" ]]; then
    cat >"$conf" <<EOF
${marker}
${entry}
EOF
    echo "created $conf"
    return 0
  fi

  if grep -qF 'surfaces/tmux/nervi.tmux' "$conf" 2>/dev/null; then
    echo "ok: ~/.tmux.conf already wires nervi.tmux"
    return 0
  fi

  printf '\n%s\n%s\n' "$marker" "$entry" >>"$conf"
  echo "appended nervi.tmux to $conf"
}

nervi_build_rust() {
  python3 -B "$ROOT/scripts/check-plugin.py"
  cd "$ROOT"
  cargo build --workspace --release
  echo "Built: $ROOT/target/release/nervi-hub"
}

# A subshell, not a `{ }` body: the EXIT trap below fires when this subshell
# exits and cleans up its own `staging`, while it is still in scope. That is
# the one exception to the script-scope trap convention at the top, and it
# leaves the script's own EXIT trap untouched.
#
# $1 is the cargo profile (dev or release), $2 where the bundle goes, $3 the
# signing identity: `-` signs ad hoc, anything else is a Developer ID that
# gets the hardened runtime and a secure timestamp, as notarization requires.
nervi_bundle() (
  local profile="$1" dest="$2" identity="$3"
  [[ "$(uname -s)" == Darwin ]] || nervi_fail "the macOS app requires macOS"
  cd "$ROOT"
  cargo build --locked --target-dir "$ROOT/target" --profile "$profile" -p nervi-hub -p nervi-macos-surface -p nervi-awake-helper

  local out staging bundle version plist
  [[ "$profile" == dev ]] && out="$ROOT/target/debug" || out="$ROOT/target/$profile"
  version=$(cargo pkgid -p nervi-macos-surface | sed 's/.*[@#]//')
  staging=$(mktemp -d "$ROOT/target/nervi-app.XXXXXX")
  trap 'rm -rf -- "$staging"' EXIT
  bundle="$staging/Nervi.app"
  plist="$bundle/Contents/Info.plist"
  mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources" "$bundle/Contents/Library/LaunchDaemons"
  cp "$ROOT/crates/nervi-macos-surface/Info.plist" "$plist"
  cp "$out/nervi-hub" "$out/nervi-awake-helper" "$bundle/Contents/MacOS/"
  cp "$ROOT/crates/nervi-macos-surface/LaunchDaemons/"*.plist "$bundle/Contents/Library/LaunchDaemons/"
  cp "$out/nervi-macos-surface" "$bundle/Contents/MacOS/Nervi"
  xcrun actool --compile "$bundle/Contents/Resources" --platform macosx \
    --minimum-deployment-target "$NERVI_MIN_MACOS" --app-icon AppIcon \
    --output-partial-info-plist "$staging/assets.plist" \
    "$ROOT/crates/nervi-macos-surface/assets/Assets.xcassets" \
    "$ROOT/crates/nervi-macos-surface/assets/AppIcon.icon"
  /usr/libexec/PlistBuddy -c "Merge '$staging/assets.plist'" \
    -c "Add :CFBundleShortVersionString string $version" \
    -c "Add :CFBundleVersion string $version" \
    -c "Add :LSMinimumSystemVersion string $NERVI_MIN_MACOS" "$plist"
  # Notification permission and the settings domain are keyed to
  # CFBundleIdentifier (app.nervi.Nervi), which the signature carries. The
  # hub and the closed-lid helper inside are signed first: a bundle's
  # signature seals what it holds.
  if [[ "$identity" == - ]]; then
    codesign --force --sign - "$bundle/Contents/MacOS/nervi-hub"
    codesign --force --sign - "$bundle/Contents/MacOS/nervi-awake-helper"
    codesign --force --sign - "$bundle"
  else
    local entitlements="$ROOT/crates/nervi-macos-surface/Nervi.entitlements"
    codesign --force --timestamp --options runtime --sign "$identity" "$bundle/Contents/MacOS/nervi-hub"
    codesign --force --timestamp --options runtime --sign "$identity" "$bundle/Contents/MacOS/nervi-awake-helper"
    codesign --force --timestamp --options runtime --entitlements "$entitlements" \
      --sign "$identity" "$bundle"
  fi
  codesign --verify --strict --deep "$bundle"
  rm -rf -- "$dest"
  mkdir -p "$(dirname "$dest")"
  mv "$bundle" "$dest"
  echo "Built: $dest"
)

nervi_build_app() {
  nervi_bundle dev "$NERVI_APP" -
}

# A release Nervi.app in a disk image: target/package/Nervi-<version>.dmg.
# Ad hoc unless --sign names a Developer ID; --notarize then submits it with
# that `xcrun notarytool store-credentials` profile and staples the ticket.
nervi_package() {
  local identity="$NERVI_SIGN_IDENTITY" profile="$NERVI_NOTARY_PROFILE"
  local dir="$ROOT/target/package" version dmg volume
  [[ -n "$profile" && "$identity" == - ]] && nervi_fail "--notarize needs --sign <Developer ID Application identity>"
  version=$(cargo pkgid -p nervi-macos-surface | sed 's/.*[@#]//')
  dmg="$dir/Nervi-$version.dmg"
  nervi_bundle release "$dir/Nervi.app" "$identity"

  volume=$(mktemp -d "$ROOT/target/nervi-dmg.XXXXXX")
  cp -R "$dir/Nervi.app" "$volume/"
  ln -s /Applications "$volume/Applications"
  rm -f -- "$dmg"
  hdiutil create -quiet -volname "Nervi $version" -srcfolder "$volume" -fs HFS+ -format UDZO "$dmg"
  rm -rf -- "$volume"
  if [[ "$identity" != - ]]; then
    codesign --force --timestamp --sign "$identity" "$dmg"
  fi
  if [[ -n "$profile" ]]; then
    xcrun notarytool submit "$dmg" --keychain-profile "$profile" --wait
    xcrun stapler staple "$dmg"
    spctl --assess --type open --context context:primary-signature --verbose "$dmg"
  fi
  hdiutil verify -quiet "$dmg"
  nervi_cask "$version" "$(shasum -a 256 "$dmg" | cut -d' ' -f1)" >"$dir/nervi.rb"
  echo "Packaged: $dmg"
  echo "Cask:     $dir/nervi.rb (for the tap, once the DMG is a release asset)"
}

# The Homebrew cask for a DMG published as the GitHub release asset
# v<version>/Nervi-<version>.dmg. Only a notarized DMG opens without a
# Gatekeeper warning.
nervi_cask() {
  local version="$1" sha="$2"
  cat <<CASK
cask "nervi" do
  version "$version"
  sha256 "$sha"

  url "https://github.com/Corporis/Nervi/releases/download/v#{version}/Nervi-#{version}.dmg"
  name "Nervi"
  desc "Menu-bar status for your agents and long jobs"
  homepage "https://github.com/Corporis/Nervi"

  depends_on macos: ">= :tahoe"

  app "Nervi.app"

  uninstall quit: "app.nervi.Nervi"

  zap trash: [
    "~/Library/Logs/Nervi",
    "~/Library/Preferences/app.nervi.Nervi.plist",
  ]
end
CASK
}

# The Cordis app whose plugin library this machine uses: an installed copy
# first, then a sibling checkout's build.
nervi_cordis_bin() {
  local app
  for app in /Applications/Cordis.app "$HOME/Applications/Cordis.app" "$ROOT/../Cordis/build/Cordis.app"; do
    if [[ -x "$app/Contents/MacOS/cordis-desktop" ]]; then
      echo "$app/Contents/MacOS/cordis-desktop"
      return 0
    fi
  done
  return 1
}

# Through Cordis's own package path, so the copy it runs is the one in this
# checkout: update when installed, install otherwise.
nervi_cordis_install() {
  local bin id package out
  bin=$(nervi_cordis_bin) || nervi_fail "no Cordis.app in /Applications, ~/Applications or ../Cordis/build"
  package="$ROOT/surfaces/cordis"
  id=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "$package/manifest.json")
  if out=$("$bin" --update-plugin "$id" "$package" 2>&1); then
    echo "ok: updated $id in Cordis"
  elif [[ "$out" == *"not installed"* ]]; then
    "$bin" --install-plugin "$package" || nervi_fail "Cordis refused the package"
    echo "ok: installed $id in Cordis"
  else
    nervi_fail "Cordis refused the update: $out (a sandboxed Cordis reads only folders it was given: choose this one once in Settings → Extensions → Nervi → Update…)"
  fi
  echo "A running Cordis reloads it by itself; installing Cordis brings this copy too."
}

nervi_inject_demo() {
  local base="$NERVI_BASE"
  local fixture="$NERVI_FIXTURE"

  echo "Health:"
  curl -sS "$base/v1/health"
  echo

  echo "Posting $fixture ..."
  curl -sS -X POST "$base/v1/snapshot" \
    -H 'Content-Type: application/json' \
    --data @"$fixture"
  echo

  echo "Jobs:"
  curl -sS "$base/v1/jobs" | python3 -m json.tool | head -80
}

nervi_verify_loop() {
  local base="$NERVI_BASE"

  local alias
  alias=$(python3 - <<'PY'
import socket
h = socket.gethostname() or "local"
print((h.split(".")[0] or h).strip() or "local")
PY
)

  echo "== health =="
  curl -sf "$base/v1/health" | grep -q '"ok":true'

  echo "== clear =="
  curl -sf -X POST "$base/v1/clear" >/dev/null

  echo "== inject multi-state jobs =="
  curl -sf -X POST "$base/v1/snapshot" -H 'Content-Type: application/json' -d "{
  \"alias\": \"$alias\",
  \"machineKind\": \"darwin\",
  \"jobs\": [
    {\"id\":\"a1\",\"kind\":\"session\",\"name\":\"A1\",\"alias\":\"$alias\",\"lifecycle\":\"active\",\"attention\":{\"level\":\"none\"},\"health\":\"ok\",\"progress\":{\"kind\":\"none\"},\"producer\":{\"id\":\"t\"},\"capabilities\":[],\"actions\":[],\"createdAt\":\"2026-07-19T00:00:00Z\",\"updatedAt\":\"2026-07-19T00:00:00Z\",\"version\":1,\"extensions\":{\"x\":1}},
    {\"id\":\"a2\",\"kind\":\"custom.foo\",\"name\":\"A2\",\"alias\":\"$alias\",\"lifecycle\":\"active\",\"attention\":{\"level\":\"required\",\"reason\":\"approval\"},\"health\":\"ok\",\"progress\":{\"kind\":\"none\"},\"producer\":{\"id\":\"t\"},\"capabilities\":[],\"actions\":[],\"createdAt\":\"2026-07-19T00:00:00Z\",\"updatedAt\":\"2026-07-19T00:00:00Z\",\"version\":1,\"extensions\":{}},
    {\"id\":\"a3\",\"kind\":\"build\",\"name\":\"A3\",\"alias\":\"$alias\",\"lifecycle\":\"active\",\"attention\":{\"level\":\"none\"},\"health\":\"unresponsive\",\"progress\":{\"kind\":\"none\"},\"producer\":{\"id\":\"t\"},\"capabilities\":[],\"actions\":[],\"createdAt\":\"2026-07-19T00:00:00Z\",\"updatedAt\":\"2026-07-19T00:00:00Z\",\"version\":1,\"extensions\":{}},
    {\"id\":\"a4\",\"kind\":\"test\",\"name\":\"A4\",\"alias\":\"$alias\",\"lifecycle\":\"active\",\"attention\":{\"level\":\"none\"},\"health\":\"ok\",\"progress\":{\"kind\":\"none\"},\"producer\":{\"id\":\"t\"},\"capabilities\":[],\"actions\":[],\"createdAt\":\"2026-07-19T00:00:00Z\",\"updatedAt\":\"2026-07-19T00:00:00Z\",\"version\":1,\"extensions\":{}},
    {\"id\":\"a5\",\"kind\":\"workflow\",\"name\":\"A5\",\"alias\":\"$alias\",\"lifecycle\":\"ended\",\"outcome\":\"failure\",\"attention\":{\"level\":\"informational\"},\"health\":\"ok\",\"progress\":{\"kind\":\"none\"},\"producer\":{\"id\":\"t\"},\"capabilities\":[],\"actions\":[],\"createdAt\":\"2026-07-19T00:00:00Z\",\"endedAt\":\"2026-07-19T00:01:00Z\",\"updatedAt\":\"2026-07-19T00:01:00Z\",\"version\":1,\"extensions\":{}}
  ]
}" | grep -q '"applied":5'

  echo "== event patch =="
  curl -sf -X POST "$base/v1/events" -H 'Content-Type: application/json' -d "{
  \"alias\": \"$alias\",
  \"events\":[{\"id\":\"ev1\",\"jobId\":\"a1\",\"kind\":\"attention.changed\",\"timestamp\":\"2026-07-19T00:02:00Z\",\"producerId\":\"t\",\"version\":2,\"attention\":{\"level\":\"urgent\",\"reason\":\"input\",\"title\":\"Need input\"}}]
}" | grep -q '"applied":1'

  echo "== idempotent event =="
  curl -sf -X POST "$base/v1/events" -H 'Content-Type: application/json' -d "{
  \"alias\": \"$alias\",
  \"events\":[{\"id\":\"ev1\",\"jobId\":\"a1\",\"kind\":\"attention.changed\",\"timestamp\":\"2026-07-19T00:02:00Z\",\"producerId\":\"t\",\"version\":2,\"attention\":{\"level\":\"urgent\",\"reason\":\"input\",\"title\":\"Need input\"}}]
}" | grep -q '"applied":0'

  echo "== stale version ignored =="
  curl -sf -X POST "$base/v1/events" -H 'Content-Type: application/json' -d "{
  \"alias\": \"$alias\",
  \"events\":[{\"id\":\"ev2\",\"jobId\":\"a1\",\"kind\":\"attention.changed\",\"timestamp\":\"2026-07-19T00:02:00Z\",\"producerId\":\"t\",\"version\":1,\"attention\":{\"level\":\"none\"}}]
}" | grep -q '"applied":0'

  local count
  count=$(curl -sf "$base/v1/jobs" | python3 -c "import sys,json; print(len(json.load(sys.stdin)))")
  test "$count" = "4"

  python3 - "$base" <<'PY'
import json, sys, urllib.request
data = json.load(urllib.request.urlopen(f"{sys.argv[1]}/v1/jobs"))
by_id = {s["id"]: s for s in data}
assert by_id["a1"]["attention"]["level"] == "urgent"
assert by_id["a2"]["kind"] == "custom.foo"
assert by_id["a1"]["alias"]
active = [s for s in data if s["lifecycle"] != "ended"]
assert len(active) == 4
print("active", len(active), "OK model checks")
PY

  local code
  echo "== open alias accepted =="
  code=$(curl -s -o /tmp/nervi_unknown_alias.json -w "%{http_code}" -X POST "$base/v1/snapshot" \
    -H 'Content-Type: application/json' -d '{"alias":"__not_configured__","jobs":[]}')
  test "$code" = "200"

  echo "ALL OK"
}

# Acceptance 5 of goal.md: a machine that drops off keeps its last jobs,
# marked offline, and they come back online with it. testing/remote/ssh plays
# the remote machine; the hub runs with a temporary HOME, so neither a real
# machine nor ~/.nervi is touched. Needs :17890 free.
nervi_verify_remote() {
  local hub="$ROOT/target/debug/nervi-hub" base="$NERVI_BASE"
  nervi_port_free || nervi_fail ":17890 is already serving — stop it and retry"
  cargo build --locked -p nervi-hub
  nervi_remote_dir="$(mktemp -d "${TMPDIR:-/tmp}/nervi-verify-remote.XXXXXX")"
  local dir="$nervi_remote_dir"
  cleanup_remote() {
    [[ -n "$nervi_hub_pid" ]] && { kill "$nervi_hub_pid" 2>/dev/null || true; wait "$nervi_hub_pid" 2>/dev/null || true; }
    pkill -f "$ROOT/testing/remote/ssh" 2>/dev/null || true
    [[ -n "$nervi_remote_dir" ]] && rm -rf -- "$nervi_remote_dir"
    return 0
  }
  trap cleanup_remote EXIT
  mkdir -p "$dir/home"

  echo "== isolated hub, fake ssh on PATH =="
  HOME="$dir/home" PATH="$ROOT/testing/remote:$PATH" \
    FAKE_REMOTE_FRAME="$dir/frame.json" FAKE_REMOTE_DOWN="$dir/down" \
    "$hub" serve >"$dir/hub.log" 2>&1 &
  nervi_hub_pid=$!
  nervi_wait_health "$nervi_hub_pid" 100 || { cat "$dir/hub.log" >&2; nervi_fail "hub never answered"; }

  echo "== the remote's frame: this hub's own, under another machine id =="
  curl -sf -X POST "$base/v1/snapshot" -H 'Content-Type: application/json' \
    --data @"$NERVI_FIXTURE" >/dev/null || nervi_fail "POST /v1/snapshot failed"
  curl -sN --max-time 2 "$base/v1/stream?localOnly=true" | grep -m1 '^data:' | sed 's/^data: *//' >"$dir/local.json" || true
  python3 - "$dir/local.json" "$dir/frame.json" <<'PY' || nervi_fail "no local-only frame to stand in for the remote"
import json, sys
frame = json.load(open(sys.argv[1]))
assert frame["jobs"], "the local-only frame has no jobs"
frame["machineId"] = "m-verify-remote"
for index, job in enumerate(frame["jobs"]):
    job["machineId"] = "m-verify-remote"
    job.setdefault("extensions", {})["terminal"] = {
        "host": "verify-remote", "terminal": f"/dev/pts/{index}",
    }
json.dump(frame, open(sys.argv[2], "w"))
PY
  curl -sf -X POST "$base/v1/clear" >/dev/null || nervi_fail "POST /v1/clear failed"

  echo "== connect =="
  curl -sf -X PUT "$base/v1/machines" -H 'Content-Type: application/json' \
    --data '{"id":"verify-remote","host":"verify-remote","enabled":true}' >/dev/null || nervi_fail "PUT /v1/machines failed"
  curl -sf -X POST "$base/v1/machines/verify-remote/connect" >/dev/null || nervi_fail "connect failed"
  nervi_remote_expect connected
  echo "ok: the remote's jobs are shown, online"

  echo "== the machine drops off =="
  touch "$dir/down"
  pkill -f "$ROOT/testing/remote/ssh -n -N" || nervi_fail "no tunnel to cut"
  nervi_remote_expect offline
  echo "ok: its last jobs stay, marked Offline"

  echo "== it comes back =="
  rm -f "$dir/down"
  nervi_remote_expect connected
  echo "ok: online again"
  echo "ALL OK"
}

# Wait (up to 20 s) until the remote's jobs read `connected` (online) or
# `offline` (kept, labelled Offline), and the machine is in that state.
nervi_remote_expect() {
  python3 - "$NERVI_BASE" "$1" "$nervi_remote_dir/frame.json" <<'PY' || nervi_fail "the remote never became $1"
import json, sys, time, urllib.request
base, want, snapshot = sys.argv[1:]
with open(snapshot) as source:
    frame = json.load(source)
origin = frame["machineId"]
# Match every original job, its terminal and its status in all three phases.
def identity(job):
    terminal = job["extensions"]["terminal"]
    return (job["originJobId"], job["display"]["status"], terminal["host"], terminal["terminal"])
expected = sorted(identity(job) for job in frame["jobs"])
def get(path):
    return json.load(urllib.request.urlopen(base + path))
deadline = time.time() + 20
seen = None
while time.time() < deadline:
    machine = next((m for m in get("/v1/machines") if m["id"] == "verify-remote"), {})
    remote = [j for j in get("/v1/jobs") if j.get("machineId") == origin]
    online = [j["display"].get("sourceOnline") for j in remote]
    labels = [j["display"].get("statusLabel", "") for j in remote]
    actual = sorted(identity(job) for job in remote)
    seen = (machine.get("state"), online, labels, actual)
    if actual != expected or any(job["id"] != f"{origin}/{job['originJobId']}" for job in remote):
        time.sleep(0.25)
        continue
    if remote and want == "connected" and machine.get("state") == "connected" and all(online):
        sys.exit(0)
    if remote and want == "offline" and machine.get("state") != "connected" \
            and not any(online) and all(label.endswith("· Offline") for label in labels):
        sys.exit(0)
    time.sleep(0.25)
print(f"last seen: {seen}", file=sys.stderr)
sys.exit(1)
PY
}

nervi_verify_tmux() {
  local plugin="$ROOT/surfaces/tmux/nervi.tmux"
  local fixture="$NERVI_FIXTURE"
  local base="$NERVI_BASE"
  nervi_tmux_label="nervisurf"
  local label="$nervi_tmux_label"
  local tick=0.1
  local ticks_health=100
  local ticks_sidebar=50

  cleanup() {
    tmux -L "$nervi_tmux_label" kill-server 2>/dev/null || true
    pkill -f "${nervi_tmux_helper:-nervi-tmux-surface}" 2>/dev/null || true
    if [[ -n "$nervi_hub_pid" ]]; then
      kill "$nervi_hub_pid" 2>/dev/null || true
      wait "$nervi_hub_pid" 2>/dev/null || true
    fi
    [[ -n "$nervi_hub_log" ]] && rm -f "$nervi_hub_log" || true
    return 0
  }
  trap cleanup EXIT

  echo "== preflight =="
  command -v tmux >/dev/null 2>&1 || nervi_fail "tmux is not installed"
  command -v curl >/dev/null 2>&1 || nervi_fail "curl is not installed"
  [[ -f "$plugin" ]] || nervi_fail "no plugin entry at $plugin"
  [[ -x "$plugin" ]] || nervi_fail "$plugin is not executable"
  [[ -f "$fixture" ]] || nervi_fail "no fixture at $fixture"

  local bin_dir=""
  for candidate in "$ROOT/target/release" "$ROOT/target/debug"; do
    if [[ -x "$candidate/nervi-hub" && -x "$candidate/nervi-tmux-surface" ]]; then
      bin_dir="$candidate"
      break
    fi
  done
  [[ -n "$bin_dir" ]] || nervi_fail "no nervi-hub + nervi-tmux-surface pair in target/{release,debug} — run --build"

  local hub="$bin_dir/nervi-hub"
  nervi_tmux_helper="$bin_dir/nervi-tmux-surface"
  local helper="$nervi_tmux_helper"
  echo "ok: $bin_dir"
  export PATH="$bin_dir:$PATH"

  nervi_port_free || nervi_fail ":17890 is already serving — stop it and retry"
  tmux -L "$label" kill-server 2>/dev/null || true

  echo "== hub on :17890 =="
  nervi_hub_log="$(mktemp "${TMPDIR:-/tmp}/nervi-verify-tmux.XXXXXX")"
  "$hub" serve >"$nervi_hub_log" 2>&1 &
  nervi_hub_pid=$!

  if ! nervi_wait_health "$nervi_hub_pid" "$ticks_health"; then
    cat "$nervi_hub_log" >&2 || true
    nervi_fail "hub never answered /v1/health"
  fi
  echo "ok: hub serving (pid $nervi_hub_pid)"

  echo "== isolated tmux server =="
  tmux -L "$label" new-session -d -s verify || nervi_fail "could not start tmux -L $label"
  local socket
  socket="$(tmux -L "$label" display-message -p '#{socket_path}')"
  [[ -n "$socket" ]] || nervi_fail "tmux -L $label did not report a socket path"
  export TMUX="${socket},0,0"
  echo "ok: $socket"

  echo "== nervi.tmux wires the surface =="
  # A hook of the user's own, which installing must not replace.
  tmux -L "$label" set-hook -g after-new-window 'set -g @nervi_verify_user_hook on'
  "$plugin" || nervi_fail "nervi.tmux exited $?"

  local hooks
  hooks="$(tmux -L "$label" show-hooks -g after-new-window 2>/dev/null)"
  grep -qF '@nervi_verify_user_hook' <<<"$hooks" || nervi_fail "install replaced the user's after-new-window hook"
  grep -qF 'after-new-window[87]' <<<"$hooks" || nervi_fail "Nervi's after-new-window hook is not in its own slot"
  echo "ok: the user's hook kept; Nervi's in after-new-window[87]"

  local bind_q
  bind_q="$(tmux -L "$label" list-keys -T prefix 2>/dev/null | grep -E '^bind-key +-T prefix +q ' || true)"
  grep -qF 'display-panes' <<<"$bind_q" || nervi_fail "prefix + q lost display-panes"
  echo "ok: prefix + q -> close in the sidebar, display-panes elsewhere"

  local bind_e
  bind_e="$(tmux -L "$label" list-keys -T prefix 2>/dev/null | grep -F 'nervi-tmux-surface' | grep -F 'toggle ' || true)"
  [[ -n "$bind_e" ]] || nervi_fail "prefix + e does not run nervi-tmux-surface toggle"
  echo "ok: prefix + e -> $(tr -s ' ' <<<"$bind_e")"

  local bind_e_all
  bind_e_all="$(tmux -L "$label" list-keys -T prefix 2>/dev/null | grep -F 'toggle-all' || true)"
  [[ -z "$bind_e_all" ]] || nervi_fail "prefix + E still bound to toggle-all"

  echo "== sidebar pane opens =="
  local window_id
  window_id="$(tmux -L "$label" display-message -p '#{window_id}')"
  "$helper" toggle "$window_id" "$(pwd)" || nervi_fail "$helper toggle exited non-zero"

  local sidebar_pane=""
  for _ in $(seq 1 "$ticks_sidebar"); do
    sidebar_pane="$(tmux -L "$label" list-panes -t "$window_id" -F '#{pane_id}|#{@nervi_pane_role}' 2>/dev/null | awk -F'|' '$2=="nervi-sidebar"{print $1; exit}')"
    [[ -n "$sidebar_pane" ]] && break
    sleep "$tick"
  done
  [[ -n "$sidebar_pane" ]] || nervi_fail "toggle did not create a nervi-sidebar pane"
  echo "ok: sidebar pane $sidebar_pane"

  "$plugin" || nervi_fail "the second nervi.tmux run exited $?"
  local sidebar_again
  sidebar_again="$(tmux -L "$label" list-panes -t "$window_id" -F '#{pane_id}|#{@nervi_pane_role}' 2>/dev/null | awk -F'|' '$2=="nervi-sidebar"{print $1}' | wc -l | tr -d ' ')"
  [[ "$sidebar_again" == "1" ]] || nervi_fail "expected one sidebar pane after re-source, got $sidebar_again"
  echo "ok: one sidebar after re-source"

  echo "== injected fixture reaches the hub =="
  local inject_log
  inject_log="$(mktemp "${TMPDIR:-/tmp}/nervi-verify-tmux-inject.XXXXXX")"
  if ! nervi_inject_demo >"$inject_log" 2>&1; then
    cat "$inject_log" >&2 || true
    rm -f "$inject_log"
    nervi_fail "demo inject failed"
  fi
  rm -f "$inject_log"

  local jobs
  jobs="$(curl -sf "$base/v1/jobs")" || nervi_fail "GET /v1/jobs failed after inject"
  grep -qF 'demo-agent-1' <<<"$jobs" || nervi_fail "injected jobs missing demo-agent-1"
  grep -qF 'cargo build Nervi' <<<"$jobs" || nervi_fail "injected jobs missing cargo build Nervi"
  echo "ok: hub has demo jobs"

  echo "== the hub outlives its surfaces: sidebar leaves, hub keeps serving =="
  tmux -L "$label" kill-pane -t "$sidebar_pane" 2>/dev/null || nervi_fail "could not kill sidebar pane $sidebar_pane"
  sleep 3
  kill -0 "$nervi_hub_pid" 2>/dev/null || nervi_fail "hub exited when the last surface left"
  curl -sf "$base/v1/jobs" >/dev/null || nervi_fail "hub stopped serving when the last surface left"
  echo "ok: hub still serving with no surface attached"

  kill "$nervi_hub_pid" 2>/dev/null || true
  wait "$nervi_hub_pid" 2>/dev/null || true
  nervi_hub_pid=""
  nervi_port_free || nervi_fail ":17890 still answers after the hub was stopped"
  echo "ok: hub stopped on request, port released"

  echo "== no notifications, no daemons, no disk state =="
  local scan_dirs=("$ROOT/surfaces" "$ROOT/crates/nervi-tmux-surface")
  local forbidden='osascript|terminal-notifier|UNUserNotification|NSUserNotification|afplay|say -v|launchctl|systemctl'
  if grep -rnE "$forbidden" "${scan_dirs[@]}"; then
    nervi_fail "a notification or daemon call reached the tmux surface"
  fi
  # A surface that registers as a notification executor must deliver; this
  # one only draws. The Rust test reads the path its reader really opens.
  local reader_test="app::tests::the_sidebar_reader_never_registers_as_a_notification_executor"
  local reader_guard
  if ! reader_guard="$(cd "$ROOT" && cargo test --locked -q -p nervi-tmux-surface --lib -- --exact "$reader_test" 2>&1)"; then
    echo "$reader_guard" >&2
    nervi_fail "the tmux surface asks the hub for notifications it never delivers"
  fi
  grep -q '1 passed' <<<"$reader_guard" || nervi_fail "the tmux draw-only reader test did not run: $reader_test"
  local units
  units="$(find "${scan_dirs[@]}" \( -name '*.plist' -o -name '*.service' \) -print)"
  [[ -z "$units" ]] || nervi_fail "launchd/systemd unit files under the tmux surface:
$units"
  echo "ok: segment highlighting only, no unit files"

  echo ""
  echo "ALL OK"
}

# The sidebar in a real tmux window, as text with its escapes. The sidebar
# is a `--features snapshot` build whose pane sees NERVI_SNAPSHOT_SAMPLE
# (crates/nervi-tmux-surface/src/snapshot.rs): the testkit sample jobs, no
# hub. tmux has no whole-window capture, so a second isolated server runs a
# client of the first in a pane of the same size and captures that pane:
# borders, both panes and the status line, as tmux itself draws them. Neither
# server reads a config, and the shell's prompt and the status line name no
# host.
nervi_snapshot_tmux() {
  local out="$1"
  local cols=104 rows=30
  local label="$NERVI_SNAPSHOT_TMUX" view="$NERVI_SNAPSHOT_TMUX_VIEW"
  local tick=0.1 ticks=100

  command -v tmux >/dev/null 2>&1 || nervi_fail "tmux is not installed"
  cleanup() {
    tmux -L "$NERVI_SNAPSHOT_TMUX_VIEW" kill-server 2>/dev/null || true
    tmux -L "$NERVI_SNAPSHOT_TMUX" kill-server 2>/dev/null || true
    [[ -n "$nervi_snapshot_home" ]] && rm -rf "$nervi_snapshot_home" || true
    return 0
  }
  trap cleanup EXIT

  (cd "$ROOT" && cargo build -q -p nervi-tmux-surface --features snapshot)
  local helper="$ROOT/target/debug/nervi-tmux-surface"
  nervi_snapshot_home="$(mktemp -d "${TMPDIR:-/tmp}/nervi-snapshot.XXXXXX")"
  local home="$nervi_snapshot_home"
  cat >"$home/.bashrc" <<'RC'
PS1='\[\e[38;5;109m\]~/nervi\[\e[0m\] \$ '
RC
  # What every process below sees: nothing of this shell's environment.
  local env=(env -i "HOME=$home" "PATH=$(dirname "$(command -v tmux)"):/usr/bin:/bin"
    LANG=en_US.UTF-8 TERM=xterm-256color SHELL=/bin/bash BASH_SILENCE_DEPRECATION_WARNING=1)
  tmux -L "$view" kill-server 2>/dev/null || true
  tmux -L "$label" kill-server 2>/dev/null || true

  "${env[@]}" NERVI_SNAPSHOT_SAMPLE=1 tmux -L "$label" -f /dev/null new-session -d \
    -s nervi -n nervi -x "$cols" -y "$rows" -c "$home" "bash --noprofile --rcfile '$home/.bashrc' -i" \
    || nervi_fail "could not start tmux -L $label"
  tmux -L "$label" set -g status-right "" \; set -g automatic-rename off \
    \; set -g @nervi_sidebar_width 34 \; set -g @nervi_sidebar_bottom_height 6
  local socket window
  socket="$(tmux -L "$label" display-message -p '#{socket_path}')"
  window="$(tmux -L "$label" display-message -p -t nervi '#{window_id}')"
  "${env[@]}" "TMUX=$socket,0,0" "$helper" install 2>/dev/null
  "${env[@]}" "TMUX=$socket,0,0" "$helper" toggle --create-only "$window" "$home" 2>/dev/null

  "${env[@]}" tmux -L "$view" -f /dev/null new-session -d -x "$cols" -y "$rows" \
    "env -u TMUX tmux -L '$label' attach -t nervi" || nervi_fail "could not start tmux -L $view"
  tmux -L "$view" set -g status off
  local drawn=""
  for _ in $(seq 1 "$ticks"); do
    drawn="$(tmux -L "$view" capture-pane -p 2>/dev/null || true)"
    grep -qF 'Tighten the' <<<"$drawn" && grep -qF '~/nervi' <<<"$drawn" && break
    drawn=""
    sleep "$tick"
  done
  [[ -n "$drawn" ]] || nervi_fail "the sidebar never drew the sample jobs"
  tmux -L "$view" capture-pane -e -N -p >"$out/tmux-window.ansi"
  printf '{"cols": %d, "rows": %d}\n' "$cols" "$rows" >"$out/tmux-window.json"
  echo "ok: $out/tmux-window.ansi (${cols}x${rows})"
  cleanup
  trap - EXIT
}

# The extension's own Jobs view, badge and status bar item in a real VS Code,
# over the testkit sample frame (vsc-ext/src/extension/snapshot.ts, its own
# bundle). VS Code runs portable from a scratch folder, so it reads and
# writes none of your settings, state or extensions (argv.json included);
# the snapshot bundle has no hub client. scripts/snapshot-vscode.mjs captures the page over DevTools:
# nothing is typed or clicked.
nervi_snapshot_vscode() {
  local out="$1"
  [[ -x "$NERVI_VSCODE_BIN" ]] || nervi_fail "no VS Code at $NERVI_VSCODE_BIN"
  command -v node >/dev/null 2>&1 || nervi_fail "node is not installed"
  cleanup() {
    if [[ -n "$nervi_snapshot_scratch" ]]; then
      pkill -f "$nervi_snapshot_scratch" 2>/dev/null || true
      sleep 1
      pkill -9 -f "$nervi_snapshot_scratch" 2>/dev/null || true
      rm -rf "$nervi_snapshot_scratch"
    fi
    return 0
  }
  trap cleanup EXIT

  # Short: VS Code puts a unix socket in it, and $TMPDIR is too deep for one.
  nervi_snapshot_scratch="$(mktemp -d /tmp/nervi-vscode.XXXXXX)"
  local scratch="$nervi_snapshot_scratch"
  # Installed as a user extension of this portable VS Code, not as one under
  # development, so the window is titled as anyone's would be.
  local portable="$scratch/portable" folder="$scratch/nervi"
  local ext="$portable/extensions/roykid.nervi-snapshot"
  mkdir -p "$portable/user-data/User" "$ext" "$folder"
  cat >"$portable/user-data/User/settings.json" <<'JSON'
{
  "workbench.colorTheme": "Default Dark Modern",
  "workbench.startupEditor": "none",
  "workbench.secondarySideBar.defaultVisibility": "hidden",
  "workbench.tips.enabled": false,
  "window.restoreWindows": "none",
  "security.workspace.trust.enabled": false,
  "telemetry.telemetryLevel": "off",
  "update.mode": "none",
  "extensions.autoCheckUpdates": false,
  "extensions.autoUpdate": false,
  "chat.disableAIFeatures": true
}
JSON

  (cd "$ROOT/vsc-ext" && { [[ -d node_modules ]] || npm install; } && npm run -s build:snapshot >/dev/null)
  (cd "$ROOT" && cargo run -q -p nervi-surface-core --features testkit --example sample_frame) \
    >"$ext/sample-frame.json" || nervi_fail "the sample frame did not build"
  # package.json has a second "engines" key (node) that JSON.parse keeps, so
  # the VS Code range is read from the text.
  node -e '
    const fs = require("node:fs");
    const [from, to] = process.argv.slice(1);
    const text = fs.readFileSync(from, "utf8");
    const vscode = /"engines"\s*:\s*\{\s*"vscode"\s*:\s*"([^"]+)"/.exec(text)?.[1];
    if (!vscode) throw new Error("no engines.vscode in " + from);
    const manifest = { ...JSON.parse(text), main: "./snapshot.js", engines: { vscode } };
    fs.writeFileSync(to, JSON.stringify(manifest));
  ' "$ROOT/vsc-ext/package.json" "$ext/package.json"
  cp "$ROOT/vsc-ext/out-snapshot/snapshot.js" "$ext/"
  cp -R "$ROOT/vsc-ext/image" "$ext/"

  local port
  port="$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
  VSCODE_PORTABLE="$portable" "$NERVI_VSCODE_BIN" --new-window \
    --disable-workspace-trust --skip-release-notes --skip-welcome \
    --remote-debugging-port="$port" "$folder" >"$scratch/code.log" 2>&1 &
  # cleanup ends it; the shell need not report that.
  disown
  if ! node "$ROOT/scripts/snapshot-vscode.mjs" "$port" "$out"; then
    tail -20 "$scratch/code.log" >&2 || true
    nervi_fail "VS Code did not draw the sample jobs"
  fi
  cleanup
  trap - EXIT
}

nervi_verify_vscode() {
  echo "== vscode surface unit tests =="
  [[ -f "$ROOT/vsc-ext/package.json" ]] || nervi_fail "no vsc-ext/package.json"
  if [[ ! -d "$ROOT/vsc-ext/node_modules" ]]; then
    echo "== npm install (vsc-ext) =="
    (cd "$ROOT/vsc-ext" && npm install)
  fi
  (cd "$ROOT/vsc-ext" && npm test) || nervi_fail "vsc-ext unit tests failed"
  echo "ALL OK"
}

nervi_vscode_watch() {
  echo "== vscode extension watch =="
  [[ -f "$ROOT/vsc-ext/package.json" ]] || nervi_fail "no vsc-ext/package.json"
  if [[ ! -d "$ROOT/vsc-ext/node_modules" ]]; then
    (cd "$ROOT/vsc-ext" && npm install)
  fi
  echo "Open vsc-ext in VS Code / Cursor and press F5 (Run Nervi Extension)."
  echo "Hub stays at $NERVI_BASE. This watch is the extension host bundle only."
  (cd "$ROOT/vsc-ext" && npm run watch)
}

# --- main dispatcher ---
DO_BUILD=0
DO_BUILD_APP=0
DO_RUN_APP=0
DO_TMUX=0
DO_TMUX_RELOAD=0
DO_CORDIS=0
DO_DEMO=0
DO_VERIFY_LOOP=0
SNAPSHOT_DIR=""
SNAPSHOT_TMUX_DIR=""
SNAPSHOT_VSCODE_DIR=""
DO_VERIFY_TMUX=0
DO_VERIFY_REMOTE=0
DO_VERIFY_VSCODE=0
DO_VSCODE=0
DO_PACKAGE=0
NERVI_SIGN_IDENTITY=-
NERVI_NOTARY_PROFILE=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --build) DO_BUILD=1 ;;
    --run) DO_BUILD_APP=1; DO_RUN_APP=1 ;;
    --build-app) DO_BUILD_APP=1 ;;
    --package) DO_PACKAGE=1 ;;
    --sign) shift; NERVI_SIGN_IDENTITY="${1:?--sign needs an identity}" ;;
    --notarize) shift; NERVI_NOTARY_PROFILE="${1:?--notarize needs a notarytool profile}" ;;
    --tmux) DO_TMUX=1 ;;
    --tmux-reload) DO_TMUX_RELOAD=1 ;;
    --cordis) DO_CORDIS=1 ;;
    --demo) DO_DEMO=1 ;;
    --verify-loop) DO_VERIFY_LOOP=1 ;;
    --snapshot) shift; SNAPSHOT_DIR="${1:?--snapshot needs a directory}" ;;
    --snapshot-tmux) shift; SNAPSHOT_TMUX_DIR="${1:?--snapshot-tmux needs a directory}" ;;
    --snapshot-vscode) shift; SNAPSHOT_VSCODE_DIR="${1:?--snapshot-vscode needs a directory}" ;;
    --verify-tmux) DO_VERIFY_TMUX=1 ;;
    --verify-remote) DO_VERIFY_REMOTE=1 ;;
    --verify-vscode) DO_VERIFY_VSCODE=1 ;;
    --vscode) DO_VSCODE=1 ;;
    --check-plugin) python3 -B "$ROOT/scripts/check-plugin.py"; exit $? ;;
    -h|--help) nervi_usage; exit 0 ;;
    *)
      echo "unknown option: $1" >&2
      nervi_usage >&2
      exit 2
      ;;
  esac
  shift
done

if [[ $DO_BUILD -eq 0 && $DO_BUILD_APP -eq 0 && $DO_PACKAGE -eq 0 && $DO_TMUX -eq 0 && $DO_TMUX_RELOAD -eq 0 && $DO_CORDIS -eq 0 && $DO_DEMO -eq 0 \
  && $DO_VERIFY_LOOP -eq 0 && -z "$SNAPSHOT_DIR" && -z "$SNAPSHOT_TMUX_DIR" && -z "$SNAPSHOT_VSCODE_DIR" && $DO_VERIFY_TMUX -eq 0 && $DO_VERIFY_REMOTE -eq 0 \
  && $DO_VERIFY_VSCODE -eq 0 && $DO_VSCODE -eq 0 ]]; then
  nervi_usage
  exit 2
fi

if [[ $DO_BUILD -eq 1 ]]; then
  echo "== build rust workspace =="
  nervi_build_rust
fi

if [[ $DO_BUILD_APP -eq 1 ]]; then
  nervi_build_app
fi

if [[ $DO_PACKAGE -eq 1 ]]; then
  nervi_package
fi

if [[ $DO_RUN_APP -eq 1 ]]; then
  # `open` of a running app only activates it — the just-built binary would
  # never replace it. The hub is not this name; it keeps running.
  if pgrep -x Nervi >/dev/null 2>&1; then
    killall Nervi 2>/dev/null || true
    sleep 0.4
  fi
  open "$NERVI_APP"
fi

if [[ $DO_TMUX -eq 1 ]]; then
  echo "== install tmux surface binaries =="
  CARGO_TARGET_DIR="$ROOT/target" cargo install --force --path "$ROOT/crates/nervi-hub"
  CARGO_TARGET_DIR="$ROOT/target" cargo install --force --path "$ROOT/crates/nervi-tmux-surface"
  nervi_ensure_tmux_conf
  echo "tmux: prefix + e toggles the sidebar"
fi

if [[ $DO_CORDIS -eq 1 ]]; then
  nervi_cordis_install
fi

if [[ $DO_TMUX_RELOAD -eq 1 ]]; then
  if ! command -v tmux >/dev/null 2>&1; then
    echo "tmux not installed — skip reload" >&2
  elif [[ -z "${TMUX:-}" ]] && ! tmux list-sessions >/dev/null 2>&1; then
    echo "no tmux server — start tmux, then: tmux source-file ~/.tmux.conf"
  else
    tmux source-file "${HOME}/.tmux.conf"
    echo "ok: tmux config reloaded"
  fi
fi

if [[ $DO_DEMO -eq 1 ]]; then
  echo "== inject demo fixture =="
  nervi_inject_demo
fi

if [[ $DO_VERIFY_LOOP -eq 1 ]]; then
  nervi_verify_loop
fi

if [[ -n "$SNAPSHOT_DIR" ]]; then
  echo "== snapshot to $SNAPSHOT_DIR =="
  mkdir -p "$SNAPSHOT_DIR"
  NERVI_SNAPSHOT_DIR="$(cd "$SNAPSHOT_DIR" && pwd)" cargo run -q -p nervi-macos-surface --features snapshot
fi

if [[ -n "$SNAPSHOT_TMUX_DIR" ]]; then
  echo "== tmux snapshot to $SNAPSHOT_TMUX_DIR =="
  mkdir -p "$SNAPSHOT_TMUX_DIR"
  nervi_snapshot_tmux "$(cd "$SNAPSHOT_TMUX_DIR" && pwd)"
fi

if [[ -n "$SNAPSHOT_VSCODE_DIR" ]]; then
  echo "== VS Code snapshot to $SNAPSHOT_VSCODE_DIR =="
  mkdir -p "$SNAPSHOT_VSCODE_DIR"
  nervi_snapshot_vscode "$(cd "$SNAPSHOT_VSCODE_DIR" && pwd)"
fi

if [[ $DO_VERIFY_TMUX -eq 1 ]]; then
  nervi_verify_tmux
fi

if [[ $DO_VERIFY_REMOTE -eq 1 ]]; then
  nervi_verify_remote
fi

if [[ $DO_VERIFY_VSCODE -eq 1 ]]; then
  nervi_verify_vscode
fi

if [[ $DO_VSCODE -eq 1 ]]; then
  nervi_vscode_watch
fi

echo "done"
