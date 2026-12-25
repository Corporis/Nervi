# Changelog

Nervi's release number is the Cargo workspace's `version`; see
[CONTRIBUTING.md](./CONTRIBUTING.md#releasing). The marketplace plugin
(`plugins/nervi`) is versioned on its own.

## Unreleased

### macOS app

- Nervi needs macOS 26 or later, as Cordis does.
- The menu-bar ribbon is as wide as its strip, with no empty slot beside it.
- The welcome coach opens under the menu-bar icon on a fresh launch (it
  opened off the bottom-left of the screen), and its last page shows whole,
  with Done in reach, whatever the saved panel height.
- Notification permission is asked after the coach, never over it.
- The panel filters as you type, Escape clears the filter, and rows show
  "Opening…" while a terminal tab is brought forward off the main thread.
- Terminal, iTerm2 and Ghostty (1.3+) tabs come forward when a row opens.
- An optional ⌃⌥N shortcut opens the panel.
- Text on a light accent (yellow, orange, green) is dark; white falls below
  3:1 there. Light-mode timestamps reach 3:1.
- Settings → About shows the hub, opens the logs folder and copies
  diagnostics. Logs are kept for 14 days.
- A release `Nervi.app` uses the hub it ships with.
- Nervi keeps the Mac awake while this machine's agents work, and for a few
  minutes after one asks you something; it sleeps as usual at 20% battery or
  less, when the Mac runs hot, or while paused (Settings → General → Sleep, or
  the menu's Keep Awake).
- With the bundled helper allowed once in Login Items, a closed lid stays
  awake too, on battery as well, with a sound when it closes. First run asks.
- The demo build job is `cargo build Nervi`.
- Built on the GPUI of Zed v1.33.0, as Cordis and Oculi are.

### Hub

- Requests must name a loopback host, and web pages must be loopback pages
  (403 otherwise); no response allows cross-origin reads.
- `/v1/health` reports `release`; `nervi-hub ensure` asks an older running hub
  to stop (`POST /v1/shutdown`) and starts its own.
- SIGTERM stops the hub cleanly and closes every SSH tunnel.
- Frames carry `awake`: this machine's working count and its latest Ask.
- A state is notified once it has stood for 10 seconds, so one an agent only
  passes through tells nobody. A single failed tool call is running work, not
  a failure; a failed turn still is.
- Permission prompts that need nobody are not notified: a command you already
  allowed, and, with permissions bypassed, Claude Code's check on dangerous
  commands, which refuses by itself. The row still shows them.
- Without Nervi.app running, the hub sees for itself whether you are at the
  Mac, so the iPhone stays quiet while you are.
- At most 500 open jobs from this machine; past that, the least recently
  updated one ends.

### Plugin 0.3.1

- On Windows the Claude and Codex hooks report the agent's process, not the
  Git Bash or `py` launcher that runs the hook and exits with it.

### VS Code

- The Activity Bar icon is the outline of the current logo.
- The extension needs VS Code 1.146 or later.

### tmux

- Hooks sit at index 87 of each hook array and leave yours alone; `prefix+q`
  closes only the Nervi sidebar; TPM installs with one `@plugin` line.

### Distribution

- `./scripts/nervi.sh --package` builds a release DMG, signed with a
  Developer ID and the hardened runtime when given one, notarized on request,
  with its Homebrew cask.
