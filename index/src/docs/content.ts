import hubFixture from '../../../fixtures/hub-frame.json';
/** Structured docs content for website subpages (source of truth; repo READMEs point here). */

import type { Locale } from '../i18n/messages';

export type DocNavItem = {
  slug: string;
  title: string;
  summary: string;
};

export const docNav: DocNavItem[] = [
  {
    slug: 'get-started',
    title: 'Get started',
    summary: 'Run Nerve, use the ribbon, verify with demo jobs.',
  },
  {
    slug: 'plugin',
    title: 'Agent plugins',
    summary: 'Claude Code, Codex, Grok marketplace hooks → local ingest.',
  },
  {
    slug: 'machines',
    title: 'Machines & remotes',
    summary: 'SSH reverse tunnels so remote agents report to this Mac.',
  },
  {
    slug: 'tmux',
    title: 'tmux plugin',
    summary: 'Install, keys, options, remotes, and troubleshooting.',
  },
  {
    slug: 'vscode',
    title: 'VS Code extension',
    summary: 'Status bar and Activity Bar job list inside the editor.',
  },
  {
    slug: 'windows',
    title: 'Windows tray',
    summary: 'Notification-area icon, flyout panel, toasts, and install.',
  },
  {
    slug: 'status',
    title: 'Status & lifecycle',
    summary: 'One job per session, facets, ribbon colors, design scope.',
  },
  {
    slug: 'ingest',
    title: 'Ingest API',
    summary: 'Loopback HTTP for snapshots, events, live status updates, and actions.',
  },
  {
    slug: 'privacy',
    title: 'Privacy',
    summary: 'Memory-only runtime, loopback only, fail-open hooks.',
  },
];

const zhDocNav: DocNavItem[] = [
  {
    slug: 'get-started',
    title: '开始使用',
    summary: '运行 Nerve、使用状态条，并用演示任务验证。',
  },
  {
    slug: 'plugin',
    title: 'Agent 插件',
    summary: 'Claude Code、Codex、Grok 市场钩子 → 本地接入。',
  },
  {
    slug: 'machines',
    title: '机器与远程主机',
    summary: '通过 SSH 反向隧道，让远程 agent 向这台 Mac 报告。',
  },
  {
    slug: 'tmux',
    title: 'tmux 插件',
    summary: '安装、按键、选项、远程主机与故障排查。',
  },
  {
    slug: 'vscode',
    title: 'VS Code 扩展',
    summary: '编辑器里的状态栏和 Activity Bar 任务列表。',
  },
  {
    slug: 'windows',
    title: 'Windows 托盘',
    summary: '通知区图标、弹出面板、系统通知与安装。',
  },
  {
    slug: 'status',
    title: '状态与生命周期',
    summary: '每个会话一个任务、状态切面、状态条颜色与设计边界。',
  },
  {
    slug: 'ingest',
    title: '接入 API',
    summary: '用于快照、事件、实时状态更新与操作的本地回环 HTTP。',
  },
  {
    slug: 'privacy',
    title: '隐私',
    summary: '运行时仅存内存、只用本地回环、钩子失败开放。',
  },
];

export type DocBlock =
  | { type: 'p'; text: string }
  | { type: 'ul'; items: string[] }
  | { type: 'ol'; items: string[] }
  | { type: 'code'; lang?: string; code: string }
  | { type: 'table'; headers: string[]; rows: string[][] }
  | { type: 'callout'; title?: string; text: string }
  | { type: 'h2'; text: string }
  | { type: 'h3'; text: string };

export type DocPage = {
  slug: string;
  title: string;
  lede: string;
  blocks: DocBlock[];
};

export const docPages: DocPage[] = [
  {
    slug: 'get-started',
    title: 'Get started',
    lede: 'Nerve aggregates the status your agents already push, over an open loopback protocol you can implement yourself.',
    blocks: [
      { type: 'h2', text: 'Requirements' },
      {
        type: 'p',
        text: 'The hub and the hook plugins run anywhere. Which surface you get depends on the machine.',
      },
      {
        type: 'table',
        headers: ['Machine', 'Surface', 'Needs'],
        rows: [
          ['macOS 14+', 'Menu-bar ribbon', 'Xcode 15+ to build the app from source'],
          ['Windows 10/11', 'Tray icon + flyout', 'Nothing beyond the binary'],
          ['Linux, or any of them', 'tmux sidebar · VS Code extension', 'tmux 3.x · VS Code 1.90+'],
        ],
      },
      {
        type: 'ul',
        items: [
          'Rust 1.82+ (to build nerve-hub from source)',
          'Node 18+ (Claude hook plugin) or Python 3 (Codex hook plugin)',
          'OpenSSH client (for remote machines)',
        ],
      },
      { type: 'h2', text: 'Run from the repo' },
      {
        type: 'code',
        lang: 'bash',
        code: `./scripts/nerve.sh --run

# optional: demo jobs (hub must already be running)
./scripts/nerve.sh --demo

# optional smoke checks
./scripts/nerve.sh --verify-loop`,
      },
      {
        type: 'p',
        text: 'On macOS a continuous ribbon appears in the menu bar — no Dock icon, no floating window. On Windows the same state folds into a notification-area icon, and the ribbon itself moves into the flyout behind it.',
      },
      { type: 'h2', text: 'Tether on macOS' },
      {
        type: 'p',
        text: 'Tether can dynamically install Nerve as a web plugin: in Settings → Extensions → Install, select surfaces/tether from this checkout. It adds a jobs panel and a persistent bottom ribbon. Allow its network permission to read the local hub stream. Keep nerve-hub running separately; installing the web package does not install or launch native code. Disable or uninstall it from the same Extensions pane.',
      },
      {
        type: 'p',
        text: 'The panel uses the same circle in different colors for every status. Hover a circle for its meaning; click one to filter, and click it again to show all jobs. Use the search icon or ⌘/Ctrl F to search, arrow keys to browse, and click a task or press Enter to expand its activity and timeline. A lost connection keeps the last snapshot dimmed; hover the connection circle for recovery instructions and use the retry icon to reconnect.',
      },
      {
        type: 'p',
        text: 'With a Tether build supporting the tabIndicator plugin contribution, task state also appears as a colored circle before the matching tab name. Matching uses the machine and the controlling TTY, so renaming a tab has no effect. The hub names the machine: this Mac by its Bonjour name (LocalHostName.local, which does not change with the network), a remote one by the ~/.ssh/config Host that reached it — the same Host a Tether tab was opened with. A new tab picks the mark up on the next hub frame without being selected. Update the hub, hooks and installed web package together; the next hook event supplies the identity. The hub selects one state per terminal. A split tab shows its focused terminal; loss of the hub connection clears the marks.',
      },
      {
        type: 'p',
        text: 'The first launch of Nerve and of Tether asks for notification permission. If that was declined, each app offers to open System Settings → Notifications. Asks, failures, and long completions then notify through the elected surface. The menu bar app stays first while it is connected and notifications are allowed, so the two do not both interrupt. An Ask that nobody could show is tried again when a surface becomes eligible. A notification that was already sent is not replayed.',
      },
      { type: 'h2', text: 'Ribbon gestures' },
      {
        type: 'table',
        headers: ['Gesture', 'Action'],
        rows: [
          ['Left-click', 'Status panel (↑/↓, Enter expand; expanded rows show the last prompt, detail, timeline, actions)'],
          ['Right-click', 'Settings… or Quit Nerve'],
        ],
      },
      {
        type: 'p',
        text: 'Settings: General (menu bar, panel, endpoint) · Machines (SSH tunnels) · Appearance (ribbon size & colors) · Notifications · About.',
      },
      { type: 'h2', text: 'Website (this site)' },
      {
        type: 'code',
        lang: 'bash',
        code: `cd index
npm install
npm run dev      # local preview
npm run build    # static → index/dist/`,
      },
    ],
  },
  {
    slug: 'plugin',
    title: 'Agent plugins',
    lede: 'One marketplace plugin reports session lifecycle to Nerve as jobs. Each host uses its official hook type. Fail-open, no project environment variables.',
    blocks: [
      {
        type: 'callout',
        title: 'One job per conversation',
        text: 'Job id is {producer}:{session_id} (never append agent_id). Subagents are not separate panel rows — they only refine the main session’s current facet. Tool noise inside subagents (agent_id set) is ignored. The app also drops legacy child rows (parentJobId / role=subagent / multi-segment ids). Stop waits for input; SessionEnd removes the row. If the host skips SessionEnd on /new · /clear · fork, the next SessionStart for the same UI slot posts an ended snapshot for the previous session_id. Local snapshots carry pid so a closed terminal can be reaped automatically.',
      },
      { type: 'h2', text: 'Install' },
      {
        type: 'table',
        headers: ['Harness', 'Install', 'Producer id'],
        rows: [
          [
            'Claude Code',
            '/plugin marketplace add Roy-Kid/nerve → /plugin install nerve@nerve',
            'claude-code',
          ],
          [
            'Codex',
            'codex plugin marketplace add Roy-Kid/nerve → codex plugin add nerve@nerve',
            'codex',
          ],
          ['Grok', 'Same Claude-compatible marketplace / plugin', 'grok'],
        ],
      },
      { type: 'h3', text: 'Claude Code' },
      {
        type: 'code',
        lang: 'text',
        code: `/plugin marketplace add Roy-Kid/nerve
/plugin install nerve@nerve`,
      },
      { type: 'h3', text: 'Codex CLI' },
      {
        type: 'code',
        lang: 'bash',
        code: `codex plugin marketplace add Roy-Kid/nerve
codex plugin add nerve@nerve

# local development
codex plugin marketplace add /ABS/PATH/TO/nerve
codex plugin add nerve@nerve`,
      },
      {
        type: 'p',
        text: 'Interactive Codex: /plugins → nerve → install. Trust hooks with /hooks if prompted.',
      },
      { type: 'h2', text: 'Official hook types' },
      {
        type: 'table',
        headers: ['Host', 'Official type', 'What runs'],
        rows: [
          ['Claude Code', 'command (exec form)', 'Official: `"command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/hooks/nerve.js"]`. Native Node, no shell. `async: true` except SessionEnd.'],
          ['Grok', 'command', '`node grok-post.js` writes the event JSON to http://127.0.0.1:17890/v1/hook and returns without reading the response. Grok `type: http` refuses loopback (SSRF). A closed port does not stall the turn.'],
          ['Codex', 'command', 'Official docs: python3 ${PLUGIN_ROOT}/hooks/…. Codex has no HTTP hook type. Script: hooks/nerve.py, async except SessionEnd. The script waits for bounded acknowledgement.'],
        ],
      },
      {
        type: 'p',
        text: 'Codex, Claude and Grok hooks forward raw events to their own machine’s /v1/hook?producer=… endpoint. Scripts only collect session, host PID and stable terminal slot; the hub handles all mapping, lifecycle and deduplication. Hooks have bounded network time and always exit 0. Each event registration is a host lifecycle entry point, not a separate task manager.',
      },
      { type: 'h2', text: 'What hooks report' },
      {
        type: 'table',
        headers: ['Hook', 'Main session facets', 'Ribbon'],
        rows: [
          ['SessionStart', 'active + starting (“Ready”)', 'Inactive'],
          ['UserPromptSubmit', 'active + thinking', 'Running'],
          ['PreToolUse / PostToolUse (main thread)', 'active + tool / subagent', 'Running'],
          ['SubagentStart', 'active + current.type=subagent', 'Running'],
          ['SubagentStop (no other bg work)', 'active + thinking', 'Running'],
          ['Stop + shell/subagent bg tasks', 'current.type=subagent', 'Running'],
          ['Stop + monitor-only bg tasks', 'current.type=monitor + outcome=partial', 'Monitor'],
          ['Stop empty bg', 'active + current.type=completed; no Ask', 'Turn complete (green)'],
          ['idle_prompt without background_tasks', 'Preserve the last state; never classify the message text', 'Unchanged'],
          ['Explicit input / elicitation request', 'attention.reason=input', 'Attention'],
          ['PermissionRequest / permission_prompt', 'attention.reason=approval', 'Attention'],
          ['PreCompact', 'thinking (or remaining bg tasks)', 'Running / Monitor'],
          ['PostCompact + bg tasks', 'subagent · monitor', 'Running / Monitor'],
          ['PostCompact no bg', 'thinking · “Context compacted — continuing”', 'Running'],
          ['PermissionDenied', 'waiting · attention.reason=approval (same as PermissionRequest)', 'Attention'],
          ['StopCancelled / Elicitation', 'idle · attention.reason=input · “Your turn in agent”', 'Attention'],
          ['CwdChanged', 'info · “Workspace changed” (workspace/location refresh)', 'Running'],
          ['ElicitationResult', 'info (structured summary/title)', 'Running'],
          ['TaskCreated / TaskCompleted', 'info · current.name = task title', 'Running'],
          ['TeammateIdle', 'info · a teammate idling is not a human Ask', 'Running'],
          ['PostToolUseFailure', 'informational · reason=failure · title “{tool} failed” · health=degraded', 'Problem'],
          ['StopFailure', 'informational · reason=failure · title “Turn failed” · health=degraded', 'Problem'],
          ['SessionEnd', 'ended + endReason (+ success|cancelled)', 'Leaves panel'],
          ['SessionStart (new id, same UI slot)', 'previous id → ended (superseded)', 'Old row leaves'],
          ['Other Notification (no type)', 'active + info', 'Running'],
        ],
      },
      {
        type: 'ul',
        items: [
          'Fail-open: if Nerve is down, Claude/Grok command hooks are a non-blocking connection failure, and nerve-hub hook exits 0. Never block the agent.',
          'No environment variables. Ingest URL is fixed: http://127.0.0.1:17890/v1/hook.',
          'Slot memory lives in the hub (producer + workspace), not a temp file, so /new without SessionEnd still closes the previous session_id.',
          'UserPromptSubmit also sends extensions.lastPrompt (+ lastPromptAt), trimmed to 400 characters. Only that one hook run sees the prompt, so the hub carries it forward onto later snapshots — every surface shows it: the tmux sidebar’s Prompt panel, the Prompt block in an expanded macOS row, and the VS Code tree tooltip.',
          'Local actions: Open / Focus (location) first, then Copy, then Open logs (when location.logPath is present). Rows leave via SessionEnd, slot supersede, or PID reap — no Dismiss / Approve / submit_input.',
          'location.openURL + focusHint on every snapshot so the panel can jump back to the agent UI.',
          'extensions carries sessionId, slot, pid, model, agentType, hookEvent, endReason, and (on UserPromptSubmit) lastPrompt / lastPromptAt. Empty strings are dropped along with nulls.',
          'current.startedAt is present on every non-ended job; only an ended job omits it.',
          'Alias = free-form machine label (prefer Bonjour LocalHostName on macOS).',
          'Status is never inferred from free-text — only event name + structured fields.',
        ],
      },
      { type: 'h2', text: 'Development' },
      {
        type: 'code',
        lang: 'bash',
        code: `python3 sources/agents/tests/test_nerve_hook.py
node --test plugins/nerve/hooks/nerve.test.js
cargo test -p nerve-hub hook`,
      },
    ],
  },
  {
    slug: 'machines',
    title: 'Machines & remotes',
    lede: 'Settings → Machines manages SSH reverse tunnels so a remote’s loopback ingest reaches the Mac running Nerve.',
    blocks: [
      {
        type: 'p',
        text: 'Machines in Settings are for tunnels only. Any free-form alias in a snapshot is shown in the panel — there is no allow-list.',
      },
      { type: 'h2', text: 'On the Mac running Nerve' },
      {
        type: 'ol',
        items: [
          'Open Settings → Machines',
          'This Mac is always present (alias = hostname short name / Bonjour LocalHostName)',
          'Remote list is loaded from your ~/.ssh/config — use the refresh control to re-read Hosts',
          'Every machine runs its own resident singleton hub. The local hub uses SSH LocalForward to reach the remote hub, calls remote nerve-hub ensure, and subscribes to its local-only task stream. It never installs remote binaries. Disconnect retains the snapshot and marks the origin offline; reconnect replaces it. SSH configuration and connections belong to the hub.',
        ],
      },
      {
        type: 'callout',
        title: 'known_hosts & OTP / captcha clusters',
        text: 'Host keys come from local known_hosts. For MFA/captcha: run `ssh <alias>` in Terminal first so ControlMaster is up; Connect uses `ssh -O forward` on that master when available.',
      },
      {
        type: 'callout',
        title: 'Alias tip',
        text: 'Use the remote hostname short name as the alias so hooks match without extra setup. Campus DHCP hostnames often differ from Bonjour LocalHostName — mismatch can drop snapshots.',
      },
      { type: 'h2', text: 'On the remote' },
      {
        type: 'ol',
        items: [
          'Install the nerve marketplace plugin',
          'Run sessions as usual',
          'Hooks POST to http://127.0.0.1:17890 — the tunnel forwards that to the host Nerve',
        ],
      },
      { type: 'h2', text: 'A remote job in the panel' },
      {
        type: 'p',
        text: 'A job reported by another machine keeps that machine’s alias, and its workspace path belongs to that machine — so nothing here tries to open it locally. The panel’s primary action says where it goes (“Connect to Arrhenius”) and opens an ssh session to that machine instead, through whatever you have registered for ssh: URLs (Terminal by default). The Host is the ~/.ssh/config stanza the hub reached that machine through, so it is also the way back — nothing is guessed from the name the machine calls itself. IDE deep links (cursor://, vscode://) are still opened as they are — those route to their own remote. Inside Tether, a tab already open on that Host is chosen first.',
      },
      {
        type: 'p',
        text: 'The tmux sidebar answers the same question its own way: Enter on a remote job jumps to the pane you are already ssh’d into that machine from. Neither surface ever matches a remote pid or a remote path against something local.',
      },
    ],
  },
  {
    slug: 'tmux',
    title: 'tmux plugin',
    lede: 'The menu bar and tmux read the same live updates, so both stay current without depending on each other.',
    blocks: [
      {
        type: 'callout',
        title: 'Quick setup',
        text: 'From a repo checkout, one command builds the helper, wires the tmux entry point, and reloads tmux.',
      },
      {
        type: 'code',
        lang: 'bash',
        code: `./scripts/nerve.sh --build --tmux --tmux-reload`,
      },
      {
        type: 'p',
        text: 'nerve-tmux-surface opens a sidebar pane (aligned with tmux-agent-sidebar): a status filter bar, scrollable job list, and a foldable Prompt/Git panel — Prompt shows what you last asked that agent, which is the one thing a status row cannot tell you. prefix + e toggles it. Data comes from nerve-hub over SSE — the same frames the menu-bar app reads. No menu bar required, so this works on a headless Linux box too.',
      },
      { type: 'h2', text: 'Install the helper' },
      {
        type: 'code',
        lang: 'bash',
        code: `cargo install --path crates/nerve-tmux-surface`,
      },
      {
        type: 'p',
        text: 'That puts nerve-tmux-surface in ~/.cargo/bin. Working from a checkout you do not have to install at all — the plugin looks in the repo’s own target/release first, then /opt/homebrew/bin, /usr/local/bin, ~/.cargo/bin, and finally PATH. The helper is the whole plugin: install (keys, options, hooks), the sidebar TUI, and the toggle/close commands. nerve.tmux is a fail-open trampoline that finds that binary and runs install — there is no bash left in the wiring.',
      },
      { type: 'h2', text: 'Wire it into tmux' },
      {
        type: 'code',
        lang: 'bash',
        code: `# ~/.tmux.conf — from a checkout
run-shell ~/src/nerve/surfaces/tmux/nerve.tmux

# ~/.tmux.conf — with TPM handling the clone and updates
set -g @plugin 'Roy-Kid/nerve'
run-shell ~/.tmux/plugins/nerve/surfaces/tmux/nerve.tmux`,
      },
      {
        type: 'callout',
        title: 'Why TPM needs the second line',
        text: 'TPM auto-sources only the *.tmux files at the root of a plugin repo. Nerve is a monorepo and the entry point lives at surfaces/tmux/nerve.tmux, so @plugin does the cloning and updating while run-shell points at the entry point. The run-shell line alone is enough if you would rather clone it yourself.',
      },
      {
        type: 'p',
        text: 'Sourcing it more than once is safe: keybindings are rebound, and a second sidebar toggle is a no-op when one already exists in the window.',
      },
      { type: 'h2', text: 'Keys' },
      {
        type: 'table',
        headers: ['Key', 'Action'],
        rows: [
          ['prefix + e', 'Sidebar cycle: open (focused) → unfocus → focus. Auto-created sidebars open unfocused, so a new window leaves you typing where you were'],
          ['j / k', 'Move the selection — the pane beside the sidebar follows it, on this machine or another'],
          ['(walk into a pane)', 'The reverse also holds: focus a pane yourself and the highlight comes to the job running there'],
          ['Enter', 'Jump to that job’s real session/window/pane — or, for a job on another machine, the pane you are ssh’d into it from, with that machine’s tmux selecting the job’s own window'],
          ['h / l / Tab', 'Cycle status filter'],
          ['Shift+Tab', 'Prompt ⇄ Git bottom panel'],
          ['Ctrl-d / Ctrl-u, PgDn / PgUp', 'Scroll the bottom panel — the selection never leaves the job list'],
          ['Space', 'Fold the panel to its title line (click the title does the same)'],
        ],
      },
      { type: 'h2', text: 'Options' },
      {
        type: 'table',
        headers: ['Option', 'Default', 'What it sets'],
        rows: [
          ['@nerve_sidebar_width', '15%', 'Sidebar width (columns or %)'],
          ['@nerve_sidebar_position', 'left', 'left or right'],
          ['@nerve_sidebar_bottom_height', '20', 'Bottom panel height (0 hides)'],
          ['@nerve_sidebar_auto_create', 'on', 'Auto-create sidebar on new windows'],
          ['@nerve_sidebar_key', 'e', 'Toggle key after prefix'],
          ['@nerve_sidebar_close_key', 'q', 'Close key after prefix'],
        ],
      },
      {
        type: 'callout',
        title: 'Display only',
        text: 'Enter jumps to the matched tmux session/window/pane for that job. There is no approve, cancel, or submit — and tmux never opens a Finder folder.',
      },
      { type: 'h2', text: 'How it relates to the hub' },
      {
        type: 'ul',
        items: [
          'The helper is a consumer, not an authority. It looks for nerve-hub (/opt/homebrew/bin → /usr/local/bin → ~/.cargo/bin → PATH) and starts one if nothing answers 127.0.0.1:17890, at most once every 10s.',
          'The sidebar pane holds exactly one GET /v1/stream?surface=tmux. That open connection is this surface’s hub refcount.',
          'One sidebar per window (auto-created by default). Kill the pane and the hub loses a subscriber.',
          'Nothing is written to disk: no launchd job, no systemd unit, no state file. What state there is lives in tmux options, which die with the tmux server.',
        ],
      },
      { type: 'h2', text: 'Remote hosts get this for free' },
      {
        type: 'p',
        text: 'Every machine runs its own resident singleton hub. The local hub uses SSH LocalForward to reach the remote hub, calls remote nerve-hub ensure, and subscribes to its local-only task stream. It never installs remote binaries. Disconnect retains the snapshot and marks the origin offline; reconnect replaces it. SSH configuration and connections belong to the hub.',
      },
      {
        type: 'p',
        text: 'A job reported by another machine has no pane on this one, so it is matched by the session you are watching it through: the pane running ssh to that host. Enter jumps there — the honest local answer to “take me back to that agent”. The pane is the one whose ssh was pointed at the ~/.ssh/config Host the hub reached the job through (ssh Arrhenius for a job on Arrhenius), compared by that name alone: a login node typed by its own name (ssh arrhenius1) is another destination.',
      },
      {
        type: 'p',
        text: 'That pane is a route to the machine, not to the job: every job on that machine resolves to the same ssh session. So moving the highlight onto a remote job does two things at once — the ssh pane comes beside the sidebar, and that machine’s tmux is asked to turn to the job — which is what makes one shared session show the row under the cursor rather than whatever it was left on.',
      },
      {
        type: 'p',
        text: 'Enter does the same thing, and lands you there: it focuses the ssh pane, then runs one command on that machine — the same pid → tty → pane resolution, then select-window / select-pane — so the far side turns to the job you picked instead of whatever it was showing. Over a live ControlMaster that lands in a few hundred milliseconds; it never blocks the sidebar, never asks for a password (BatchMode), and does nothing when the agent is not in a tmux pane there. If more than one client is attached to that remote tmux, the window is selected but no one’s view is dragged along — yours cannot be told from theirs.',
      },
      {
        type: 'callout',
        title: 'A remote pid is never matched locally',
        text: 'The pid and workspace path on a remote job describe another machine’s process and another machine’s filesystem, so neither is compared against a local pane — the same rule the hub follows before it reaps a job whose process is gone.',
      },
      { type: 'h2', text: 'The sidebar does not notify' },
      {
        type: 'p',
        text: 'OS banners are a per-surface, per-machine, user-toggled capability — the menu-bar app and the Windows tray raise them, the sidebar does not. It uses colour and the status-line `{ask}?` tally (Ask reasons at suggested+) — a soft “ready for you”, not an OS alert. `{attention}` still counts every needs-a-look row including system waits; the default format prefers `{ask}`.',
      },
      { type: 'h2', text: 'When the sidebar is not what you expect' },
      {
        type: 'table',
        headers: ['You see', 'It means'],
        rows: [
          ['No sidebar', 'Run prefix + e, or check nerve-tmux-surface is installed'],
          ['nerve: offline', 'Hub not reachable — it retries automatically'],
          ['nerve: no jobs', 'Hub is up but nothing is reporting'],
          ['… is another machine — no ssh pane here', 'That job runs elsewhere and no pane here is ssh’d into it. Open an ssh session to it (or run the sidebar on that machine — the tunnel already carries the jobs both ways)'],
          ['no local pane for …', 'The job runs on this machine, but its agent is not in any tmux pane — an IDE terminal, say'],
        ],
      },
      {
        type: 'p',
        text: 'The trampoline always exits 0 and never blocks tmux, whatever it fails to find — a status instrument that breaks your terminal is worse than no instrument. ./scripts/nerve.sh --verify-tmux proves the whole path end to end against an isolated tmux server, so it never touches the one you are using.',
      },
    ],
  },
  {
    slug: 'vscode',
    title: 'VS Code extension',
    lede: 'A third peer surface: the same hub stream, painted in the editor you are already in. Focus lands on a terminal or folder in this window — not another vscode:// hop.',
    blocks: [
      {
        type: 'callout',
        title: 'Display only',
        text: 'The extension does not run agents and does not own state. It holds one GET /v1/stream?surface=vscode. Local actions are Focus and Copy. There is no approve, cancel, or submit. It raises no OS banner — those belong to the platform-native surfaces, and every surface decides for itself. VS Code uses a gentle in-editor toast for Ask upgrades, a soft status-bar label, and an Activity Bar badge.',
      },
      { type: 'h2', text: 'Install from this repo' },
      {
        type: 'code',
        lang: 'bash',
        code: `cd vsc-ext
npm install
npm test
npm run watch`,
      },
      {
        type: 'p',
        text: 'Then Run and Debug → Run Nerve Extension (F5), or ./scripts/nerve.sh --vscode. The hub port is fixed at 127.0.0.1:17890; the extension will start nerve-hub if nothing answers, the same way tmux does, and will never kill it.',
      },
      { type: 'h2', text: 'Dynamic Windows plugin (preview)' },
      { type: 'p', text: 'surfaces/tether-web/package is an independent manifest plus HTML/CSS/JavaScript package. In a Windows Tether build with the web host, use Settings → Extensions → Install web plugin and choose that package directory. No recompile or Swift package dependency is required.' },
      { type: 'p', text: 'Install the Windows Nerve companion first; opening the panel starts its hub automatically when needed. The web surface reads full frames through the host’s read-only network capability, restricted to http://127.0.0.1:17890. It has no terminal, filesystem or agent-control access. Search, machine filtering, status ribbon and expandable job details update live; reconnect uses backoff. Turning off the plugin releases its SSE subscriptions.' },
      { type: 'p', text: 'This preview is display-only: it asks the Windows host to start the installed hub when offline and does not send OS notifications. Its surface label is tether-web, so existing notifying surfaces retain priority. Windows hosts at most one event stream per opened panel. The macOS plugin is documented under Getting Started and lives in surfaces/tether.' },
      { type: 'h2', text: 'What you see' },
      {
        type: 'table',
        headers: ['Chrome', 'What it is'],
        rows: [
          ['Status bar', 'Ambient label: Nerve · your turn, Nerve · running, Nerve · offline. Click opens the job view. Warning background only for hard Ask (required/urgent) or problems — suggested Ask stays text-only.'],
          ['Activity Bar → Nerve', 'Jobs grouped by machine alias. Colour dots match the macOS / tmux / site palette. This-folder jobs are marked here.'],
          ['Tooltip', 'Producer · alias · last prompt. The prompt never falls back to the activity summary.'],
          ['Badge', 'Ask (your turn / review / approval) + problem count. Tooltip: “N ready for you”. Not an OS banner.'],
          ['Ask toast', 'Optional (nerve.notifications.ask, default on). InformationMessage for suggested; WarningMessage only for required/urgent. Open runs Focus.'],
        ],
      },
      { type: 'h2', text: 'Commands' },
      {
        type: 'table',
        headers: ['Command', 'Action'],
        rows: [
          ['Nerve: Show Jobs', 'Focus the Nerve view'],
          ['Nerve: Focus Job…', 'Quick Pick the full hub set and jump'],
          ['Nerve: Copy Location / Copy Summary', 'Clipboard helpers'],
          ['Nerve: Reconnect', 'Drop and re-open the SSE stream'],
          ['Filter All / Attention / Running / This Folder', 'View title buttons. Default is All — a peer surface sees every machine.'],
        ],
      },
      { type: 'h2', text: 'Focus' },
      {
        type: 'p',
        text: 'A job on this machine is matched by extensions.pid against a VS Code terminal, then by workspace path. A hit on the current folder is “already here”: the row is highlighted, the extension does not pretend it can select a Claude Code chat session. A job on another machine never compares its pid or file:// path locally. The button reads Open on <Host> — the ~/.ssh/config Host the hub reached that machine through — and opens a vscode-remote window on it; a window already open on that Host treats the job as its own.',
      },
      {
        type: 'callout',
        title: 'Remote windows get this for free',
        text: 'Every machine runs its own resident singleton hub. The local hub uses SSH LocalForward to reach the remote hub, calls remote nerve-hub ensure, and subscribes to its local-only task stream. It never installs remote binaries. Disconnect retains the snapshot and marks the origin offline; reconnect replaces it. SSH configuration and connections belong to the hub.',
      },
      { type: 'h2', text: 'When the view is not what you expect' },
      {
        type: 'table',
        headers: ['You see', 'It means'],
        rows: [
          ['Nerve · offline', 'Hub not reachable — it retries. The editor is not blocked.'],
          ['Nerve: no jobs', 'Hub is up but nothing is reporting'],
          ['No jobs in this folder', 'This Folder filter is on; All still has rows'],
          ['Open on Arrhenius', 'That job is not on this machine. It will not open a local folder.'],
        ],
      },
      {
        type: 'p',
        text: './scripts/nerve.sh --verify-vscode runs the unit suite (status golden, frame parse, focus ranking, hub launch). It does not boot a VS Code UI.',
      },
    ],
  },
  {
    slug: 'windows',
    title: 'Windows tray',
    lede: 'Windows has no menu bar, so the surface lives in the notification area — and the ribbon moves into the panel behind it.',
    blocks: [
      { type: 'h2', text: 'What the icon says' },
      {
        type: 'p',
        text: 'A tray icon is 16 pixels square at 100% scaling, so the menu bar\u2019s continuous ribbon cannot fit. It folds instead: seven statuses into three stacked bands in fixed slots, so a band\u2019s position always means the same thing.',
      },
      {
        type: 'table',
        headers: ['Band', 'Colour', 'Means'],
        rows: [
          ['Top', 'Red or orange', 'Something needs you'],
          ['Middle', 'Blue', 'Work is happening'],
          ['Bottom', 'Violet or green', 'Work finished'],
        ],
      },
      {
        type: 'ul',
        items: [
          'An empty slot is dropped, so one status is one thick bar rather than three thin ones.',
          'The stack lengthens with how much is running \u2014 the same ladder the macOS ribbon uses, so one job never looks like forty.',
          'A single problem among forty running jobs keeps at least 12% of the width. That floor is the whole reason the ribbon exists.',
          'Idle is one short gray bar, centred. Offline is the last state faded, with a diagonal slash.',
          'The icon never animates. A blinking tray icon reads as malware, not as activity.',
        ],
      },
      {
        type: 'callout',
        title: 'Windows 11 hides new tray icons',
        text: 'They go into the overflow chevron by default. Drag it out once to keep it visible \u2014 otherwise Nerve is running and you will never see it.',
      },
      { type: 'h2', text: 'The panel' },
      {
        type: 'p',
        text: 'Left-click the icon to open or close the panel; right-click for startup and notification preferences. The real ribbon runs along the top, drawn with the same weights as the macOS menu bar, then counts, then rows grouped by machine, priority or status. Clicking a row opens its detail: the prompt you actually typed, where it is running, Open and Copy, and the last five timeline entries.',
      },
      {
        type: 'ul',
        items: [
          'It dismisses on focus loss or Escape. No taskbar button and no Alt-Tab entry \u2014 it is a glance, not a window to manage.',
          'Resize the panel to suit your display; its size is remembered next time. Escape, focus loss and Alt+F4 hide the panel. Use Quit in the tray menu to exit Nerve.',
          'Hiding it never drops the stream, so it outlives any window.',
          'Open takes you to the job; Copy puts its line on the clipboard. There is no approve, cancel or submit \u2014 Nerve never reverse-controls an agent.',
          'A job on another machine is never opened locally: the same path very likely exists here too, and opening the wrong one silently is worse than opening nothing. Its location is copied instead, and the panel says why.',
        ],
      },
      { type: 'h2', text: 'Install' },
      {
        type: 'code',
        lang: 'powershell',
        code: `# from the extracted Windows download (no Rust required)
./scripts/nerve.ps1 -Install -Run

# from a checkout (requires Rust and the MSVC build tools)
./scripts/nerve.ps1 -Install
./scripts/nerve.ps1 -Run

# or just the binaries
cargo install nerve-hub nerve-windows-surface`,
      },
      {
        type: 'p',
        text: '-Install copies both binaries to %LOCALAPPDATA%\\Programs\\Nerve and creates the Start Menu shortcut. The Windows download includes this script and both executables, so installation does not require compiling. From a checkout, the script builds them first. To use binaries in another folder, add -BinaryDirectory C:\\path\\to\\binaries. Quit Nerve, its other surfaces and the hub before upgrading or uninstalling. -Uninstall keeps your preferences.',
      },
      {
        type: 'callout',
        title: 'SmartScreen',
        text: 'An unsigned executable warns on first run. That is expected until the binaries are signed.',
      },
      { type: 'h2', text: 'Notifications' },
      {
        type: 'p',
        text: 'Off by default. You very plausibly run the VS Code extension on the same machine, and surfaces are peers that cannot know about each other \u2014 so two banners for one Ask is a worse first impression than none. Turn them on from the tray\u2019s right-click menu; Notification sound is a separate switch. The app registers its notification identity, but delivery still depends on Windows notification settings and unpackaged-app support.',
      },
      {
        type: 'ul',
        items: [
          'Only the Ask channel interrupts: input, approval, auth, permission, decision, elicitation, review, at suggested or above.',
          'Waiting on a lock, a queue or a dependency paints gray but never notifies \u2014 nothing you do right now would move it.',
          'The same job at the same level stays quiet for 120 seconds after firing.',
          'Clicking a banner takes you to the job.',
        ],
      },
      { type: 'h2', text: 'Start at login' },
      {
        type: 'p',
        text: 'Off by default, and in the tray menu when you want it. It writes HKCU\\...\\CurrentVersion\\Run, which appears in Task Manager \u2192 Startup \u2014 where you would look to remove it. Worth knowing: because the surface holds the stream open, autostart makes nerve-hub.exe permanently resident rather than a process that exits when you stop looking.',
      },
      { type: 'h2', text: 'What is not here' },
      {
        type: 'ul',
        items: [
          'The tmux sidebar. tmux has no Windows port \u2014 use WSL for that, or the VS Code extension.',
          'Raising an agent\u2019s own terminal window. Opening its location is what Focus means here.',
          'Clearing the hub from this surface: one peer wiping every peer\u2019s view is a product decision, not a port decision.',
        ],
      },
    ],
  },
  {
    slug: 'status',
    title: 'Status & lifecycle',
    lede: 'Display status is derived from structured facets only. One continuous ribbon; sessions leave on SessionEnd.',
    blocks: [
      { type: 'h2', text: 'Where status lives' },
      {
        type: 'p',
        text: 'The authority is nerve-hub, a small local daemon on fixed loopback 127.0.0.1:17890. Producers POST there; it holds every job and its timeline in memory and fans the whole set out to surfaces over SSE. The menu-bar app is a pure surface — it paints what the hub streams and derives no truth of its own, so the jobs outlive any single window.',
      },
      {
        type: 'ul',
        items: [
          'The port is fixed and not configurable: binding 17890 is itself the single-instance lock, so there is no port field in Settings (only the endpoint, shown for copying) and no NERVE_* env to set.',
          'The app auto-spawns the nerve-hub binary bundled inside Nerve.app when nothing answers on the port, and attaches to the running hub otherwise.',
          '所有界面断开后，hub 依然常驻。nerve-hub ensure 负责单例发现、后台启动与就绪检查。订阅数只描述投递路线；任务一直留在内存里，直到 hub 重启。',
          'Every surface — menu bar, tmux plugin, plain curl — reads the same frames, so status never depends on which one you have open.',
        ],
      },
      { type: 'h2', text: 'Display statuses' },
      {
        type: 'table',
        headers: ['Status', 'Default', 'Meaning'],
        rows: [
          ['Problem', 'Red', 'Failed / cannot continue'],
          ['Attention', 'Orange', 'Needs your input, approval, or review'],
          ['Running', 'Blue', 'Actively executing (main thread, or a background shell/subagent)'],
          ['Monitor', 'Purple', 'Watching a background stream; not executing'],
          ['Waiting', 'Gray', 'Waiting on the system; no action needed'],
          ['Success', 'Green', 'Turn complete (session remains open), or ended success'],
          ['Inactive', 'Gray', 'Ready (no turn yet), paused, or unknown'],
        ],
      },
      {
        type: 'p',
        text: 'Six hues, five of them rainbow: red problem, orange attention, blue running, purple monitor, green success — plus gray idle. Automatic waits are gray; orange is reserved for human attention. A normal Stop makes an open session green (Turn complete), without claiming the whole task is done. A background shell or subagent still executing is Running blue; only a monitor holding the stream is purple. Open sessions stay while lifecycle is active; SessionEnd removes the row. Your turn is Attention — continue in the agent UI. SessionStart is Ready/Inactive.',
      },
      {
        type: 'p',
        text: 'Rows also carry a status word next to the colour, refined by attention.reason: “Approval needed” (approval / permission / auth), “Input needed” (input / elicitation), “Review needed” (review), “Decision needed” (decision), “Needs attention” otherwise. An open session whose turn just finished reads “Turn complete”; an ended one reads “Completed”. attention.title overrides the row text whenever attention.level ≥ suggested.',
      },
      { type: 'h2', text: 'Main-session lifecycle' },
      {
        type: 'table',
        headers: ['Phase', 'Facet', 'Ribbon'],
        rows: [
          ['Start', 'starting (“Ready”)', 'Inactive'],
          ['Work', 'thinking · tool', 'Running'],
          ['Turn complete', 'completed · attention.level=none', 'Success'],
          ['Explicit input request', 'idle · attention.reason=input', 'Attention'],
          ['Approval in agent', 'waiting · attention.reason=approval', 'Attention'],
          ['Background shell / subagent', 'subagent (+ background_tasks)', 'Running'],
          ['Background monitor only', 'monitor + outcome=partial', 'Monitor'],
          ['End', 'ended (+ endReason)', 'Leaves panel'],
        ],
      },
      { type: 'h2', text: 'Focus (A+B — not control)' },
      {
        type: 'ul',
        items: [
          'Snapshots carry location.openURL (IDE deep link when hosted in Cursor/VS Code, else workspace file://) and location.focusHint (producer · project · host · path).',
          'Panel primary action is Open / Focus — jumps to the agent workspace. Copy is secondary; Open logs reveals location.logPath. No Approve / Type here.',
          'Notification click selects the job, expands it in the panel, and runs Open/Focus.',
          'Attention copy is honest and calm: “Your turn” / “A review is waiting” / “Approval needed in agent” — return to the agent UI to continue. No CRITICAL / stacked exclamation marks.',
          'Default interrupt channel is Ask reasons (input, review, decision, approval, …) at attention.level ≥ suggested. System waits only colour the ribbon. Suggested Ask banners stay silent even when Play sounds is on.',
        ],
      },
      { type: 'h2', text: 'How a session leaves the panel' },
      {
        type: 'ul',
        items: [
          'SessionEnd (clear, logout, prompt_input_exit, …) — authoritative.',
          'Same UI slot + new SessionStart — previous id ended as superseded (/new · /clear without SessionEnd).',
          'Local producer PID gone — app reaps as process_gone (closed terminal / kill).',
        ],
      },
      { type: 'h2', text: 'Design notes' },
      {
        type: 'ul',
        items: [
          'Jobs, not agents — machines are tunnels; producers report jobs.',
          'Memory-only runtime for jobs, timelines, and pending actions.',
          'Fail-open hooks; fixed loopback ingest; no project env vars.',
          'Out of scope: multi-display ribbons, cloud sync, disk history, in-app agent chat, submit_input / approve from Nerve.',
        ],
      },
    ],
  },
  {
    slug: 'ingest',
    title: 'Ingest API',
    lede: 'Loopback only: http://127.0.0.1:17890. The port is fixed, not a setting. Remotes reach it through SSH reverse tunnels.',
    blocks: [
      {
        type: 'p',
        text: 'This contract belongs to nerve-hub, a small local daemon that holds the jobs. Producers POST into it; the menu-bar app and the tmux plugin are surfaces that read from it. Any alias is accepted — there is no allow-list.',
      },
      {
        type: 'ul',
        items: [
          'The port is not a setting. 17890 is fixed because binding it is the single-instance lock, so producers can hard-code the address and there is no NERVE_* env to read. The macOS app shows the endpoint under Settings → Local Endpoint but offers no port field to change.',
          'You do not start the hub by hand. The menu-bar app spawns the nerve-hub binary bundled inside Nerve.app when nothing answers on the port, and attaches to the already-running hub otherwise.',
        ],
      },
      { type: 'h2', text: 'Logs' },
      {
        type: 'p',
        text: 'The hub and every surface write debug logs with standard libraries (Rust tracing, Apple Unified Logging, VS Code’s log output channel). Prompt text is never logged — only event names, producer keys, job ids, and counts.',
      },
      {
        type: 'ul',
        items: [
          'nerve-hub: stderr plus a daily file at ~/Library/Logs/Nerve/nerve-hub.log.YYYY-MM-DD (Linux: ~/.local/state/nerve/logs/, Windows: %LOCALAPPDATA%\\Nerve\\Logs\\). Default filter is info. `nerve-hub serve --verbose` or `RUST_LOG=nerve_hub=debug` for every hook event and surface attach/detach.',
          'macOS app: Console.app, subsystem app.nerve.Nerve, category hub.',
          'tmux / Windows tray: same log directory, nerve-tmux.log / nerve-windows.log. RUST_LOG=nerve_surface_core=debug for frame-by-frame traces.',
          'VS Code: Output panel → Nerve (log channel).',
        ],
      },
      { type: 'h2', text: 'Endpoints' },
      {
        type: 'table',
        headers: ['Method', 'Path', 'Purpose'],
        rows: [
          ['GET', '/v1/health', 'Liveness'],
          ['GET', '/v1/jobs', 'Current jobs (in memory), each with its timeline'],
          ['POST', '/v1/refresh', 'Surface Refresh: reap dead local PIDs, expire pending, republish a frame, return the job list'],
          ['GET', '/v1/stream', 'SSE — full frames for surfaces'],
          ['POST', '/v1/snapshot', 'Full job snapshot(s) — requires alias'],
          ['POST', '/v1/events', 'Incremental events — requires alias when creating jobs'],
          ['POST', '/v1/demo', 'Built-in demo jobs'],
          ['POST', '/v1/clear', 'Clear in-memory jobs'],
          ['GET', '/v1/actions/pending?producerId=', 'Poll action queue'],
          ['POST', '/v1/actions/result?producerId=', 'Report action completion'],
        ],
      },
      { type: 'h2', text: 'Snapshot body' },
      {
        type: 'code',
        lang: 'json',
        code: `{
  "alias": "gpu-box",
  "machineKind": "linux",
  "jobs": [
    {
      "id": "claude-code:sess_1",
      "kind": "session",
      "name": "nerve",
      "alias": "gpu-box",
      "producer": {
        "id": "claude-code",
        "name": "Claude Code",
        "kind": "agent.claude"
      },
      "lifecycle": "active",
      "current": { "type": "thinking", "summary": "…" },
      "attention": { "level": "none" },
      "health": "ok",
      "progress": { "kind": "none" },
      "createdAt": "…",
      "updatedAt": "…",
      "version": 1
    }
  ]
}`,
      },
      {
        type: 'ul',
        items: [
          'alias — free-form machine label shown in the panel',
          'kind — job shape (session, build, test, …), not “agent”',
          'producer — who reported the job',
          'name — typically project basename (cwd); status lives in current / attention',
          'attention.level — none < informational < suggested < required < urgent. The hub derives display status; surfaces read display.status and never infer from prose.',
          'attention.reason — Ask (input, approval, auth, permission, decision, elicitation, review) may interrupt; Wait (resource, queue, failure, …) paints Attention but does not banner by default.',
        ],
      },
      { type: 'h2', text: 'Surface stream' },
      {
        type: 'p',
        text: 'GET /v1/stream is Server-Sent Events. Every frame carries the whole truth — there is no delta protocol.',
      },
      {
        type: 'code',
        lang: 'json',
        code: JSON.stringify(hubFixture, null, 2),
      },
      {
        type: 'ul',
        items: [
          'jobs — the authoritative full set. The first frame arrives on connect.',
          'departed — terminal states of jobs evicted since the previous frame (lifecycle ended, endedAt, outcome). A hint so surfaces do not lose the ending; jobs stays the authority.',
          'notifications — commands targeted to one client instance and connection, each with a unique notification ID. Only the hub detects Ask/escalation, applies the 120-second window and selects capable clients under single/all. Preference is macos, windows, tether, vscode, then tmux. That order ranks only connections that registered with notifications=true; draw-only surfaces such as the tmux sidebar never register, so they are never selected or named as the notify owner. A surface that registered with notifications=true and has not sent preferences is eligible. An undelivered Ask is tried again when a client becomes eligible. Connect and polling frames do not replay a notification that was already sent. An old protocol requires an upgrade.',
          'Reconnecting is resyncing — drop the connection and the next first frame is the full set again.',
          'Every job in a frame has the same shape as one from /v1/jobs, including the timeline the hub keeps for it: up to 40 entries, heartbeats excluded.',
          '?surface=<label>&instanceId=<unique>&notifications=true registers a notification executor; PUT /v1/clients/<instance> configures eligibility. GET /v1/frame is the polling/recovery endpoint. GET/PUT /v1/machines and connect/disconnect/discover operations are hub-owned SSH settings.',
        ],
      },
      {
        type: 'callout',
        title: 'Resident hub lifecycle',
        text: '所有界面断开后，hub 依然常驻。nerve-hub ensure 负责单例发现、后台启动与就绪检查。订阅数只描述投递路线；任务一直留在内存里，直到 hub 重启。',
      },
      { type: 'h2', text: 'Action protocol (producers poll themselves)' },
      {
        type: 'code',
        lang: 'bash',
        code: `curl -s 'http://127.0.0.1:17890/v1/actions/pending?producerId=my-producer'
curl -s -X POST 'http://127.0.0.1:17890/v1/actions/result?producerId=my-producer' \\
  -H 'Content-Type: application/json' \\
  -d '{"id":"<pending-id>","state":"succeeded","message":"ok"}'`,
      },
      {
        type: 'p',
        text: 'There is no /v1/actions/invoke — the hub answers 404. Running an action (Open / Focus, Copy) is a surface capability: the hub echoes the actions a producer declares and derives none of its own.',
      },
      {
        type: 'p',
        text: 'Wire sample in the repo: fixtures/demo_snapshot.json — `./scripts/nerve.sh --demo` POSTs it to /v1/snapshot.',
      },
    ],
  },
  {
    slug: 'privacy',
    title: 'Privacy',
    lede: 'You do not have to trust the privacy claim, you can read the source that proves it.',
    blocks: [
      {
        type: 'ul',
        items: [
          'Jobs, timelines, and pending actions are memory-only for the nerve-hub process',
          'Your last prompt per job (extensions.lastPrompt, 400 characters) travels in the same loopback snapshot and lives in hub RAM only — it dies with the job and with the hub',
          'Closing a surface leaves the hub and its runtime tasks intact; restarting the hub clears its local in-memory tasks',
          'Only UI preferences use UserDefaults. Machine identity and SSH configuration are persisted by the hub. Runtime tasks stay in memory.',
          'Every machine runs its own resident singleton hub. The local hub uses SSH LocalForward to reach the remote hub, calls remote nerve-hub ensure, and subscribes to its local-only task stream. It never installs remote binaries. Disconnect retains the snapshot and marks the origin offline; reconnect replaces it. SSH configuration and connections belong to the hub.',
          'Ingest never leaves 127.0.0.1',
          'Remotes only via SSH reverse tunnels you configure',
          'Hooks fail open — agents never block on Nerve',
        ],
      },
      {
        type: 'callout',
        text: 'There is no “save names/summaries” toggle because nothing is persisted for jobs. Demo and clear are HTTP ingest only.',
      },
    ],
  },
];

const zhPluginPage: DocPage = {
    slug: 'plugin',
    title: 'Agent 插件',
    lede: '一个市场插件会把会话生命周期作为任务报告给 Nerve。各家用各自的官方钩子类型。失败开放，不需要项目环境变量。',
    blocks: [
      {
        type: 'callout',
        title: '每个会话一个任务',
        text: '任务 id 是 {producer}:{session_id}（永远不追加 agent_id）。Subagent 不会成为面板中的独立行——它们只更新主会话的 current 切面。设置了 agent_id 时，subagent 内的工具噪声会被忽略。应用还会丢弃旧的子行（parentJobId / role=subagent / 多段 id）。Stop 表示等待输入；SessionEnd 会移除该行。如果主机在 /new · /clear · fork 时跳过 SessionEnd，同一 UI slot 下一个 SessionStart 会为之前的 session_id 发送 ended 快照。本地快照会携带 pid，因此关闭的终端可以自动清理。',
      },
      { type: 'h2', text: '安装' },
      {
        type: 'table',
        headers: ['Harness', '安装', 'Producer id'],
        rows: [
          [
            'Claude Code',
            '/plugin marketplace add Roy-Kid/nerve → /plugin install nerve@nerve',
            'claude-code',
          ],
          [
            'Codex',
            'codex plugin marketplace add Roy-Kid/nerve → codex plugin add nerve@nerve',
            'codex',
          ],
          ['Grok', '使用同一个兼容 Claude 的市场 / 插件', 'grok'],
        ],
      },
      { type: 'h3', text: 'Claude Code' },
      {
        type: 'code',
        lang: 'text',
        code: `/plugin marketplace add Roy-Kid/nerve
/plugin install nerve@nerve`,
      },
      { type: 'h3', text: 'Codex CLI' },
      {
        type: 'code',
        lang: 'bash',
        code: `codex plugin marketplace add Roy-Kid/nerve
codex plugin add nerve@nerve

# local development
codex plugin marketplace add /ABS/PATH/TO/nerve
codex plugin add nerve@nerve`,
      },
      {
        type: 'p',
        text: '交互式 Codex：/plugins → nerve → install。如果收到提示，请用 /hooks 信任钩子。',
      },
      { type: 'h2', text: '官方钩子类型' },
      {
        type: 'table',
        headers: ['主机', '官方类型', '实际做什么'],
        rows: [
          ['Claude Code', 'command（exec form）', '官方：`"command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/hooks/nerve.js"]`。原生 Node，不走 shell。除 SessionEnd 外 `async: true`。'],
          ['Grok', 'command', '`node grok-post.js` 把事件 JSON 写到 http://127.0.0.1:17890/v1/hook 并在有界耗时内等待确认。Grok 的 `type: http` 会拦截 loopback（SSRF）。端口没开不会卡住这一轮。'],
          ['Codex', 'command', '官方文档：python3 ${PLUGIN_ROOT}/hooks/…。Codex 没有 HTTP 钩子类型。脚本：hooks/nerve.py，除 SessionEnd 外 async。脚本只在有界耗时内等待确认。'],
        ],
      },
      {
        type: 'p',
        text: 'Codex、Claude、Grok 都把原始事件转发到本机 /v1/hook?producer=…，仅采集会话、宿主 PID 和稳定终端 slot。状态映射、生命周期、会话替换、去重和回收全部由 hub 负责。网络等待有界，始终退出 0；SessionEnd 同步发送，其他注册项对应宿主提供的生命周期事件，不是重复的任务实现。',
      },
      { type: 'h2', text: '钩子会报告什么' },
      {
        type: 'table',
        headers: ['Hook', '主会话切面', '状态条'],
        rows: [
          ['SessionStart', 'active + starting (“Ready”)', '未活动'],
          ['UserPromptSubmit', 'active + thinking', '运行中'],
          ['PreToolUse / PostToolUse（主线程）', 'active + tool / subagent', '运行中'],
          ['SubagentStart', 'active + current.type=subagent', '运行中'],
          ['SubagentStop（没有其他后台工作）', 'active + thinking', '运行中'],
          ['Stop + shell/subagent 后台任务', 'current.type=subagent', '运行中'],
          ['Stop + 仅 monitor 后台任务', 'current.type=monitor + outcome=partial', '监视中'],
          ['Stop 空后台', 'active + current.type=completed；无 Ask', '本轮结束（绿色）'],
          ['idle_prompt 无 background_tasks', '保留最后状态，不根据消息文字分类', '不变'],
          ['明确请求输入 / elicitation', 'attention.reason=input', '需要你'],
          ['PermissionRequest / permission_prompt', 'attention.reason=approval', '需要你'],
          ['PreCompact', 'thinking（或仍在的后台任务）', '运行中 / 监视中'],
          ['PostCompact + 后台任务', 'subagent · monitor', '运行中 / 监视中'],
          ['PostCompact 无后台', 'thinking · “Context compacted — continuing”', '运行中'],
          ['PermissionDenied', 'waiting · attention.reason=approval（与 PermissionRequest 相同）', '需要你'],
          ['StopCancelled / Elicitation', 'idle · attention.reason=input · “Your turn in agent”', '需要你'],
          ['CwdChanged', 'info · “Workspace changed”（刷新 workspace/location）', '运行中'],
          ['ElicitationResult', 'info（结构化 summary/title）', '运行中'],
          ['TaskCreated / TaskCompleted', 'info · current.name = 任务标题', '运行中'],
          ['TeammateIdle', 'info · 队友闲置不是人类 Ask', '运行中'],
          ['PostToolUseFailure', 'informational · reason=failure · 标题 “{tool} failed” · health=degraded', 'Problem'],
          ['StopFailure', 'informational · reason=failure · 标题 “Turn failed” · health=degraded', 'Problem'],
          ['SessionEnd', 'ended + endReason (+ success|cancelled)', '离开面板'],
          ['SessionStart（同一 UI slot 下的新 id）', '之前的 id → ended (superseded)', '旧行离开'],
          ['其他 Notification（没有 type）', 'active + info', '运行中'],
        ],
      },
      {
        type: 'ul',
        items: [
          '失败开放：Nerve 未运行时，Claude/Grok 的 command 钩子是非阻塞连接失败，nerve-hub hook 以 0 退出。永远不阻塞 agent。',
          '无环境变量。接入 URL 固定为 http://127.0.0.1:17890/v1/hook。',
          'Slot 记在 hub 里（producer + workspace），不是临时文件，因此没有 SessionEnd 的 /new 仍然能关闭之前的 session_id。',
          'UserPromptSubmit 还会发送 extensions.lastPrompt（以及 lastPromptAt），截断为 400 个字符。只有这次钩子运行能看到该提示，因此 hub 会把它延续到后续快照中——每个 surface 都会显示它：tmux 侧边栏的 Prompt 面板、macOS 展开行里的 Prompt 块，以及 VS Code 树的 tooltip。',
          '本地操作：先是 Open / Focus，然后是 Copy，然后是 Open logs（当 location.logPath 存在时）。行通过 SessionEnd、slot supersede 或 PID reap 离开——没有 Dismiss / Approve / submit_input。',
          '每个快照都有 location.openURL + focusHint，因此面板可以跳回 agent UI。',
          'extensions 携带 sessionId、slot、pid、model、agentType、hookEvent、endReason，以及（UserPromptSubmit 时）lastPrompt / lastPromptAt。空字符串与 null 一样会被丢弃。',
          'current.startedAt 在每个未结束的 job 上都存在；只有已结束的 job 才省略它。',
          'Alias = 自由形式的机器标签（在 macOS 上优先使用 Bonjour LocalHostName）。',
          '状态永远不会从自由文本推断——只使用事件名和结构化字段。',
        ],
      },
      { type: 'h2', text: '开发' },
      {
        type: 'code',
        lang: 'bash',
        code: `python3 sources/agents/tests/test_nerve_hook.py
node --test plugins/nerve/hooks/nerve.test.js
cargo test -p nerve-hub hook`,
      },
    ],
  };

const zhMachinesPage: DocPage = {
  slug: 'machines',
  title: '机器与远程主机',
  lede: '设置 → 机器会管理 SSH 反向隧道，让远程机器的本地回环接入能到达正在运行 Nerve 的 Mac。',
  blocks: [
    {
      type: 'p',
      text: '设置中的机器只用于隧道。快照中任何自由形式的 alias 都会显示在面板中——没有允许列表。',
    },
    { type: 'h2', text: '在运行 Nerve 的 Mac 上' },
    {
      type: 'ol',
      items: [
        '打开设置 → 机器',
        '这台 Mac 始终存在（alias = hostname 短名 / Bonjour LocalHostName）',
        '远程列表从你的 ~/.ssh/config 加载——使用刷新控件重新读取 Hosts',
        '每台机器运行自己的常驻单例 hub。本机 hub 通过 SSH LocalForward 连接远程 hub，先运行远程 nerve-hub ensure，再订阅仅本机任务的协议流；不会自动安装远程程序。断线保留快照并显示离线，重连全量替换。SSH 配置与连接由 hub 管理。',
      ],
    },
    {
      type: 'callout',
      title: 'known_hosts 与 OTP / 验证码集群',
      text: '主机密钥来自本地 known_hosts。对于 MFA/验证码：先在终端中运行 `ssh <alias>` 以启动 ControlMaster；可用时，连接会在该 master 上使用 `ssh -O forward`。',
    },
    {
      type: 'callout',
      title: 'Alias 提示',
      text: '使用远程主机的 hostname 短名作为 alias，这样钩子无需额外设置就能匹配。校园 DHCP hostname 经常与 Bonjour LocalHostName 不同——不匹配可能会丢弃快照。',
    },
    { type: 'h2', text: '在远程机器上' },
    {
      type: 'ol',
      items: [
        '安装 nerve 市场插件',
        '照常运行会话',
        '钩子会 POST 到 http://127.0.0.1:17890——隧道会把请求转发到运行 Nerve 的主机',
      ],
    },
    { type: 'h2', text: '面板里的远程任务' },
    {
      type: 'p',
      text: '来自另一台机器的任务会保留那台机器的 alias，它的工作区路径也属于那台机器——所以这里不会去本地打开它。面板的主操作会写明去向（“Connect to Arrhenius”），改为打开一个到那台机器的 ssh 会话，交给你为 ssh: 注册的应用（默认是终端）。Host 就是 hub 连到那台机器时用的 ~/.ssh/config stanza，所以它也是回去的路——不按机器给自己起的名字去猜。IDE 深链（cursor://、vscode://）仍按原样打开——它们自己会路由到各自的远程。在 Tether 里，已经打开在那个 Host 上的 tab 优先。',
    },
    {
      type: 'p',
      text: 'tmux 侧边栏用自己的方式回答同一个问题：在远程任务上按 Enter，会跳到你已经 ssh 进那台机器的那个 pane。那个 pane 通向的是**机器**而不是某个任务——同一台机器上的每个任务都会解析到同一个 ssh 会话，所以把高亮移到远程任务上会同时做两件事：那个 ssh pane 被搬到侧边栏旁边，同时请那台机器的 tmux 切到该任务——这样一个共享的会话显示的才是光标所在的那一行，而不是它上次停在的地方。Enter 做同一件事并把你送过去：聚焦那个 pane，然后在那台机器上跑一条命令（同样的 pid → tty → pane，然后 select-window / select-pane）。有活的 ControlMaster 时几百毫秒内完成，不阻塞侧边栏、不会索要密码；如果 agent 不在对面的 tmux 里就什么也不做。两个 surface 都不会拿远程的 pid 或远程路径去和本地的东西匹配。',
    },
  ],
};

const zhTmuxPage: DocPage = {
  slug: 'tmux',
  title: 'tmux 插件',
  lede: '菜单栏和 tmux 读取同一份实时更新，因此两者无需相互依赖也能保持最新。',
  blocks: [
    {
      type: 'callout',
      title: '快速设置',
      text: '从仓库 checkout 出发，一条命令就会构建 helper、连好 tmux 入口并重新加载 tmux。',
    },
    {
      type: 'code',
      lang: 'bash',
      code: `./scripts/nerve.sh --build --tmux --tmux-reload`,
    },
    {
      type: 'p',
      text: 'nerve-tmux-surface 会打开一个侧边栏 pane（与 tmux-agent-sidebar 对齐）：状态筛选栏、可滚动的任务列表，以及可折叠的 Prompt/Git 面板——Prompt 会显示你最后向该 agent 提出的内容，这正是状态行无法告诉你的一件事。prefix + e 用来切换它。数据通过 SSE 来自 nerve-hub——与菜单栏应用读取的 frame 相同。不需要菜单栏，因此它也能在无界面的 Linux 机器上工作。',
    },
    { type: 'h2', text: '安装 helper' },
    {
      type: 'code',
      lang: 'bash',
      code: `cargo install --path crates/nerve-tmux-surface`,
    },
    {
      type: 'p',
      text: '这会把 nerve-tmux-surface 放到 ~/.cargo/bin。从 checkout 开发时，你完全不必安装——插件会先查找仓库自己的 target/release，然后依次查找 /opt/homebrew/bin、/usr/local/bin、~/.cargo/bin，最后是 PATH。helper 就是整个插件：install（按键、选项、hooks）、侧边栏 TUI，以及 toggle/close。nerve.tmux 只是一个 fail-open 跳板，找到该二进制并运行 install——接线逻辑里不再有 bash。',
    },
    { type: 'h2', text: '接入 tmux' },
    {
      type: 'code',
      lang: 'bash',
      code: `# ~/.tmux.conf — from a checkout
run-shell ~/src/nerve/surfaces/tmux/nerve.tmux

# ~/.tmux.conf — with TPM handling the clone and updates
set -g @plugin 'Roy-Kid/nerve'
run-shell ~/.tmux/plugins/nerve/surfaces/tmux/nerve.tmux`,
    },
    {
      type: 'callout',
      title: '为什么 TPM 需要第二行',
      text: 'TPM 只会自动 source 插件仓库根目录下的 *.tmux 文件。Nerve 是 monorepo，入口点位于 surfaces/tmux/nerve.tmux，因此 @plugin 负责 clone 和更新，run-shell 则指向入口点。如果你愿意自己 clone，只有 run-shell 那一行就够了。',
    },
    {
      type: 'p',
      text: '重复 source 是安全的：按键绑定会重新设置，当窗口中已有侧边栏时，再次切换不会执行任何操作。',
    },
    { type: 'h2', text: '按键' },
    {
      type: 'table',
      headers: ['按键', '操作'],
      rows: [
        ['prefix + e', '侧边栏循环：打开（聚焦）→ 取消聚焦 → 聚焦。自动创建的侧边栏不聚焦，新窗口不会打断你正在输入的地方'],
        ['j / k', '移动选择；右侧 pane 预览该任务'],
        ['Enter', '跳转到该任务的真实 session/window/pane'],
        ['h / l / Tab', '循环切换状态筛选器'],
        ['Shift+Tab', '底部面板在 Prompt ⇄ Git 之间切换'],
        ['Ctrl-d / Ctrl-u, PgDn / PgUp', '滚动底部面板——选择始终留在任务列表中'],
        ['Space', '把面板折叠到标题行（点击标题效果相同）'],
      ],
    },
    { type: 'h2', text: '选项' },
    {
      type: 'table',
      headers: ['选项', '默认值', '用途'],
      rows: [
        ['@nerve_sidebar_width', '15%', '侧边栏宽度（列数或 %）'],
        ['@nerve_sidebar_position', 'left', 'left 或 right'],
        ['@nerve_sidebar_bottom_height', '20', '底部面板高度（0 表示隐藏）'],
        ['@nerve_sidebar_auto_create', 'on', '在新窗口中自动创建侧边栏'],
        ['@nerve_sidebar_key', 'e', 'prefix 之后的切换键'],
        ['@nerve_sidebar_close_key', 'q', 'prefix 之后的关闭键'],
      ],
    },
    {
      type: 'callout',
      title: '仅用于显示',
      text: 'Enter 会跳转到与该任务匹配的 tmux session/window/pane。这里没有 approve、cancel 或 submit，tmux 也永远不会打开 Finder 文件夹。',
    },
    { type: 'h2', text: '它与 hub 的关系' },
    {
      type: 'ul',
      items: [
        'helper 是 consumer，不是 authority。它会查找 nerve-hub（/opt/homebrew/bin → /usr/local/bin → ~/.cargo/bin → PATH）；如果 127.0.0.1:17890 没有响应，就启动一个，且最快每 10s 尝试一次。',
        '侧边栏 pane 只保持一条 GET /v1/stream?surface=tmux。这条打开的连接就是该 surface 的 hub refcount。',
        '每个窗口一个侧边栏（默认自动创建）。关闭该 pane，hub 就会失去一个 subscriber。',
        '任何内容都不会写入磁盘：没有 launchd job、systemd unit 或 state file。存在的少量状态位于 tmux options 中，它们会随 tmux server 一起消失。',
      ],
    },
    { type: 'h2', text: '远程主机无需额外配置' },
    {
      type: 'p',
      text: '每台机器运行自己的常驻单例 hub。本机 hub 通过 SSH LocalForward 连接远程 hub，先运行远程 nerve-hub ensure，再订阅仅本机任务的协议流；不会自动安装远程程序。断线保留快照并显示离线，重连全量替换。SSH 配置与连接由 hub 管理。',
    },
    {
      type: 'p',
      text: '另一台机器上报的任务在这台机器上没有 pane，所以它按你观察它的那个会话来匹配：正在 ssh 到那台主机的 pane。Enter 会跳到那里——这是「带我回到那个 agent」在本地最诚实的回答。匹配的是那个 ssh 指向 hub 到达该任务时所用的 ~/.ssh/config Host 的 pane（Arrhenius 上的任务对应 ssh Arrhenius），只比较这个名字：用登录节点自己的名字输入的 ssh arrhenius1 是另一个目的地。',
    },
    {
      type: 'p',
      text: '那个 pane 通往的是机器，不是任务：那台机器上的每个任务都解析到同一个 ssh 会话。所以把高亮移到远程任务上会同时做两件事——ssh pane 来到侧边栏旁边，那台机器的 tmux 被要求转到这个任务——这样一个共享会话显示的就是光标下的那一行，而不是它之前停留的内容。',
    },
    {
      type: 'p',
      text: 'Enter 做同样的事，并把你带过去：它聚焦 ssh pane，然后在那台机器上运行一条命令——同样的 pid → tty → pane 解析，再 select-window / select-pane——于是远端转到你选的任务，而不是它原本显示的内容。经由已建立的 ControlMaster，几百毫秒内完成；它从不阻塞侧边栏，从不询问密码（BatchMode），agent 不在那边的 tmux pane 里时什么也不做。如果那个远程 tmux 上连着不止一个客户端，会选中窗口但不拖动任何人的视图——你的和别人的无法区分。',
    },
    {
      type: 'callout',
      title: '远程 pid 从不在本地匹配',
      text: '远程任务上的 pid 和工作区路径描述的是另一台机器的进程和文件系统，所以两者都不会与本地 pane 比较——这和 hub 在回收进程已消失的任务之前遵循的规则相同。',
    },
    { type: 'h2', text: '侧栏不发系统通知' },
    {
      type: 'p',
      text: '系统横幅是「每个界面、每台机器、由用户自己开关」的能力——菜单栏应用和 Windows 托盘会发，侧边栏不发。它用颜色和状态行 `{ask}?` 计数（Ask reason 且 level ≥ suggested）做温柔的「轮到你」提示，而不是操作系统告警。`{attention}` 仍统计所有需要看一眼的行（含系统等待）；默认格式优先 `{ask}`。',
    },
    { type: 'h2', text: '当侧边栏不符合预期时' },
    {
      type: 'table',
      headers: ['你看到的内容', '它的含义'],
      rows: [
        ['没有侧边栏', '运行 prefix + e，或检查 nerve-tmux-surface 是否已安装'],
        ['nerve: offline', 'Hub 无法访问——它会自动重试'],
        ['nerve: no jobs', 'Hub 已启动，但没有任务正在报告'],
      ],
    },
    {
      type: 'p',
      text: '无论跳板找不到什么，它都会以 0 退出，永远不阻塞 tmux——会破坏终端的状态工具，还不如没有。./scripts/nerve.sh --verify-tmux 会针对一个隔离的 tmux server 端到端验证整条路径，因此它永远不会碰你正在使用的那一个。',
    },
  ],
};

const zhVscodePage: DocPage = {
  slug: 'vscode',
  title: 'VS Code 扩展',
  lede: '第三条对等显示面：同一条 hub 流，画在你已经待着的编辑器里。Focus 落到本窗口的 terminal 或文件夹，而不是再走一圈 vscode://。',
  blocks: [
    {
      type: 'callout',
      title: '仅用于显示',
      text: '扩展不跑 agent，也不拥有状态。它只保持一条 GET /v1/stream?surface=vscode。本地动作是 Focus 和 Copy。没有 approve、cancel 或 submit。它不发系统横幅——那属于平台原生界面，且每个界面各自决定。VS Code 对 Ask 升级用温和的编辑器内 toast，以及柔和的状态栏文案与 Activity Bar 徽章。',
    },
    { type: 'h2', text: '从仓库安装' },
    {
      type: 'code',
      lang: 'bash',
      code: `cd vsc-ext
npm install
npm test
npm run watch`,
    },
    {
      type: 'p',
      text: '然后 Run and Debug → Run Nerve Extension（F5），或 ./scripts/nerve.sh --vscode。hub 端口固定为 127.0.0.1:17890；没有响应时扩展会像 tmux 一样拉起 nerve-hub，并且永远不会杀掉它。',
    },
    { type: 'h2', text: 'Windows 动态插件（预览）' },
    { type: 'p', text: 'surfaces/tether-web/package 是一个独立的 manifest 加 HTML/CSS/JavaScript 包。在带 web 宿主的 Windows 版 Tether 中，使用 设置 → 扩展 → 安装 web 插件，选择该包目录即可。无需重新编译，也不依赖任何 Swift 包。' },
    { type: 'p', text: '请先安装 Windows 版 Nerve 配套程序；打开面板时，如有需要会自动启动它的 hub。web 界面通过宿主的只读网络能力读取完整帧，且仅限 http://127.0.0.1:17890。它没有终端、文件系统或 agent 控制权限。搜索、机器筛选、状态色带和可展开的任务详情实时更新；重连带退避。关闭插件会释放它的 SSE 订阅。' },
    { type: 'p', text: '这个预览只做显示：离线时它请 Windows 宿主启动已安装的 hub，不发送系统通知。它的界面标签是 tether-web，所以已有的通知界面保持优先。每打开一个面板，Windows 宿主最多承载一条事件流。macOS 插件在「快速开始」中说明，位于 surfaces/tether。' },
    { type: 'h2', text: '你会看到什么' },
    {
      type: 'table',
      headers: ['界面', '含义'],
      rows: [
        ['状态栏', '常驻文案：Nerve · your turn、Nerve · running、Nerve · offline。点击打开任务视图。仅 hard Ask（required/urgent）或 Problem 使用 warning/error 底色——suggested Ask 只改文字。'],
        ['Activity Bar → Nerve', '按机器 alias 分组。色点与 macOS / tmux / 站点调色板一致。当前文件夹里的任务标 here。'],
        ['Tooltip', 'producer · alias · 最后一条提示。提示词绝不回退成 activity 摘要。'],
        ['徽章', 'Ask（轮到你 / review / 批准）+ problem 条数。Tooltip：「N ready for you」。不是操作系统横幅。'],
        ['Ask toast', '可选（nerve.notifications.ask，默认开）。suggested 用 InformationMessage；仅 required/urgent 用 WarningMessage。Open 执行 Focus。'],
      ],
    },
    { type: 'h2', text: '命令' },
    {
      type: 'table',
      headers: ['命令', '作用'],
      rows: [
        ['Nerve: Show Jobs', '聚焦 Nerve 视图'],
        ['Nerve: Focus Job…', 'Quick Pick 全表并跳转'],
        ['Nerve: Copy Location / Copy Summary', '剪贴板'],
        ['Nerve: Reconnect', '断开并重连 SSE'],
        ['Filter All / Attention / Running / This Folder', '视图标题按钮。默认是 All——对等 surface 看见每一台机器。'],
      ],
    },
    { type: 'h2', text: 'Focus' },
    {
      type: 'p',
      text: '本机任务先用 extensions.pid 匹配 VS Code terminal，再用工作区路径。命中当前文件夹就是「已经在这里」：高亮该行，扩展不假装能选中某条 Claude Code 会话。外机任务的 pid 和 file:// 路径永不拿来和本机比。按钮文案是 Open on <Host>——hub 连到那台机器时用的 ~/.ssh/config Host——并在它上面打开 vscode-remote 窗口；已经打开在这个 Host 上的窗口把任务当作自己的。',
    },
    {
      type: 'callout',
      title: '远程窗口无需额外配置',
      text: '每台机器运行自己的常驻单例 hub。本机 hub 通过 SSH LocalForward 连接远程 hub，先运行远程 nerve-hub ensure，再订阅仅本机任务的协议流；不会自动安装远程程序。断线保留快照并显示离线，重连全量替换。SSH 配置与连接由 hub 管理。',
    },
    { type: 'h2', text: '当视图不符合预期时' },
    {
      type: 'table',
      headers: ['你看到的内容', '它的含义'],
      rows: [
        ['Nerve · offline', 'Hub 不可达——它会重试。编辑器不会被挡住。'],
        ['Nerve: no jobs', 'Hub 在，但没有 producer 在报'],
        ['No jobs in this folder', '开了 This Folder 过滤；All 里还有行'],
        ['Open on Arrhenius', '该任务不在这台机器上。它不会打开本地文件夹。'],
      ],
    },
    {
      type: 'p',
      text: './scripts/nerve.sh --verify-vscode 跑单元测试（status golden、frame 解析、focus 排序、hub 拉起）。它不会启动 VS Code UI。',
    },
  ],
};

const zhWindowsPage: DocPage = {
  slug: 'windows',
  title: 'Windows 托盘',
  lede: 'Windows 没有菜单栏，所以界面住在通知区——而真正的状态条移进了它背后的面板。',
  blocks: [
    { type: 'h2', text: '图标在说什么' },
    {
      type: 'p',
      text: '100% 缩放下托盘图标只有 16 像素见方，菜单栏那条连续状态条放不下。于是它折叠起来：七种状态收进三条固定槽位的堆叠色带，位置固定，所以某一条的含义永远不变。',
    },
    {
      type: 'table',
      headers: ['色带', '颜色', '含义'],
      rows: [
        ['上', '红或橙', '需要你'],
        ['中', '蓝', '正在干活'],
        ['下', '紫或绿', '已经结束'],
      ],
    },
    {
      type: 'ul',
      items: [
        '空的槽位直接丢掉，所以单一状态是一条粗带，而不是三条细带。',
        '堆叠的长度随活跃数量增长——与 macOS 状态条同一条阶梯，所以 1 个任务不会看起来像 40 个。',
        '40 个运行中夹 1 个问题，那一条至少占 12% 宽度。这个下限正是状态条存在的理由。',
        '空闲是一条居中的灰色短带；离线是上一个状态淡化并加一道斜杠。',
        '图标从不做动画。不停闪烁的托盘图标读起来像恶意软件，而不是活动。',
      ],
    },
    {
      type: 'callout',
      title: 'Windows 11 会藏起新的托盘图标',
      text: '它们默认进入溢出区的箭头里。拖出来一次即可常驻——否则 Nerve 在跑，而你永远看不见它。',
    },
    { type: 'h2', text: '面板' },
    {
      type: 'p',
      text: '点图标。顶部是真正的状态条，用与 macOS 菜单栏完全相同的权重绘制，下面是计数，再下面是按机器、优先级或状态分组的行。点一行展开详情：你实际输入的 prompt、它在哪运行、Open 与 Copy，以及最近五条时间线。',
    },
    {
      type: 'ul',
      items: [
        '失去焦点或按 Esc 即消失。没有任务栏按钮，也不出现在 Alt-Tab 里——它是一瞥，不是需要管理的窗口。',
        '隐藏面板绝不会断开数据流，所以它比任何窗口活得久。',
        'Open 带你去那个任务，Copy 把它那一行放进剪贴板。没有 approve、cancel 或 submit——Nerve 从不反向控制 agent。',
        '别的机器上的任务绝不会在本地打开：同样的路径在这台机器上很可能也存在，静默打开错误的那个比什么都不打开更糟。它会改为复制位置，并告诉你为什么。',
      ],
    },
    { type: 'h2', text: '安装' },
    {
      type: 'code',
      lang: 'powershell',
      code: `# 从仓库
./scripts/nerve.ps1 -Install
./scripts/nerve.ps1 -Run

# 或者只要二进制
cargo install nerve-hub nerve-windows-surface`,
    },
    {
      type: 'p',
      text: '-Install 会把两个二进制复制到 %LOCALAPPDATA%\\Programs\\Nerve 并创建开始菜单快捷方式。Windows 下载包含这个脚本和两个可执行文件，所以安装无需编译；在源码目录中，脚本会先构建它们。要使用其他目录里的二进制，加上 -BinaryDirectory C:\\path\\to\\binaries。升级或卸载前，请退出 Nerve、它的其他界面以及 hub。-Uninstall 会保留你的偏好设置。',
    },
    {
      type: 'callout',
      title: 'SmartScreen',
      text: '未签名的可执行文件首次运行会触发警告。在二进制被签名之前，这是预期行为。',
    },
    { type: 'h2', text: '系统通知' },
    {
      type: 'p',
      text: '默认关闭。你很可能在同一台机器上也装了 VS Code 扩展，而各个界面互为对等、彼此并不知晓——所以同一个 Ask 弹两次通知，比一次都不弹的第一印象更差。要开就从托盘右键菜单开。',
    },
    {
      type: 'ul',
      items: [
        '只有 Ask 通道会打断：input、approval、auth、permission、decision、elicitation、review，且等级 ≥ suggested。',
        '等锁、等队列、等依赖显示为灰色，但绝不通知——你此刻做什么都推不动它。',
        '同一任务同一等级，发出后 120 秒内保持安静。',
        '点击通知会带你去那个任务。',
      ],
    },
    { type: 'h2', text: '开机自启' },
    {
      type: 'p',
      text: '默认关闭，需要时从托盘菜单打开。它写入 HKCU\\...\\CurrentVersion\\Run，会出现在任务管理器 → 启动项里，也就是你想关掉它时会去找的地方。值得知道的是：hub 按需启动后始终常驻，关闭所有界面也不会退出。',
    },
    { type: 'h2', text: '这里没有什么' },
    {
      type: 'ul',
      items: [
        'tmux 侧栏。tmux 没有 Windows 原生版——那种场景用 WSL，或者用 VS Code 扩展。',
        '把 agent 自己的终端窗口抬到前台。在这里，Focus 的含义就是打开它的位置。',
        '从这个界面清空 hub：一个对等界面抹掉所有界面的视图，是产品决策而不是移植决策。',
      ],
    },
  ],
};

const zhStatusPage: DocPage = {
  slug: 'status',
  title: '状态与生命周期',
  lede: '显示状态只从结构化切面推导。一条连续状态条；会话在 SessionEnd 时离开。',
  blocks: [
    { type: 'h2', text: '状态存在哪里' },
    {
      type: 'p',
      text: '权威来源是 nerve-hub：一个运行在固定本地回环 127.0.0.1:17890 上的小型守护进程。Producer 向它 POST；它在内存中保存每个任务及其时间线，并通过 SSE 把整个集合广播给 surface。菜单栏应用是纯 surface——它只绘制 hub 推送的内容，不会自行推导事实，因此任务的寿命不受任何单一窗口影响。',
    },
    {
      type: 'ul',
      items: [
        '端口固定且不可配置：绑定 17890 本身就是单实例锁，因此设置中没有端口字段（只显示可复制的 endpoint），也没有要设置的 NERVE_* env。',
        '当端口没有响应时，应用会自动启动 Nerve.app 中捆绑的 nerve-hub binary；否则就连接已运行的 hub。',
        '所有界面断开后，hub 依然常驻。nerve-hub ensure 负责单例发现、后台启动与就绪检查。订阅数只描述投递路线；任务一直留在内存里，直到 hub 重启。',
        '每个 surface——菜单栏、tmux 插件、普通 curl——都读取同一份 frame，因此状态永远不依赖你打开了哪一个 surface。',
      ],
    },
    { type: 'h2', text: '显示状态' },
    {
      type: 'table',
      headers: ['状态', '默认颜色', '含义'],
      rows: [
        ['Problem', '红色', '失败 / 无法继续'],
        ['Attention', '橙色', '需要你输入、批准或审阅'],
        ['Running', '蓝色', '正在执行（主线程，或后台 shell/subagent）'],
        ['Monitor', '紫色', '正在监视后台输出，本身不再执行'],
        ['Waiting', '灰色', '等待系统，无需你操作'],
        ['Success', '绿色', '本轮已结束（会话保持打开），或已成功结束'],
        ['Inactive', '灰色', '就绪（尚未开始 turn）、已暂停或未知'],
      ],
    },
    {
      type: 'p',
      text: '六种颜色，其中五种是彩虹：红 Problem、橙 Attention、蓝 Running、紫 Monitor、绿 Success——加上灰 Inactive。等待系统显示灰色；橙色表示需要你处理。普通 Stop 后显示绿色“本轮结束”，不代表整个任务已完成。后台 shell / subagent 仍在执行是蓝色 Running；只有盯着 stream 的 monitor 是紫色。lifecycle 为 active 时，打开的会话留在面板中；SessionEnd 时立刻移除。轮到你时是 Attention——请在 agent UI 中继续。SessionStart 是 Ready/Inactive。',
    },
    {
      type: 'p',
      text: '行上色块旁还有状态词，按 attention.reason 细分：“Approval needed”（approval / permission / auth）、“Input needed”（input / elicitation）、“Review needed”（review）、“Decision needed”（decision）、其余为“Needs attention”。刚结束一轮的打开会话显示“Turn complete”；已结束的显示“Completed”。只要 attention.level ≥ suggested，attention.title 就会覆盖行文本。',
    },
    { type: 'h2', text: '主会话生命周期' },
    {
      type: 'table',
      headers: ['阶段', 'Facet', '状态条'],
      rows: [
        ['开始', 'starting (“Ready”)', 'Inactive'],
        ['工作', 'thinking · tool', 'Running'],
        ['本轮结束', 'completed · attention.level=none', 'Success'],
        ['明确请求输入', 'idle · attention.reason=input', 'Attention'],
        ['在 agent 中批准', 'waiting · attention.reason=approval', 'Attention'],
        ['后台 shell / subagent', 'subagent (+ background_tasks)', 'Running'],
        ['仅后台 monitor', 'monitor + outcome=partial', 'Monitor'],
        ['结束', 'ended (+ endReason)', '离开面板'],
      ],
    },
    { type: 'h2', text: '聚焦（A+B——不是控制）' },
    {
      type: 'ul',
      items: [
        '快照会携带 location.openURL（宿主为 Cursor/VS Code 时是 IDE deep link，否则是工作区 file://）以及 location.focusHint（producer · project · host · path）。',
        '面板的主操作是 Open / Focus——跳转到 agent 工作区。Copy 是次要操作；Open logs 会打开 location.logPath。没有 Approve / Type here。',
        '点击通知会选中任务、在面板中展开它，并执行 Open/Focus。',
        'Attention 文案冷静如实：“Your turn” / “A review is waiting” / “Approval needed in agent”——返回 agent UI 继续。不用 CRITICAL 或叠感叹号。',
        '默认打断通道是 Ask reason（input、review、decision、approval 等）且 attention.level ≥ suggested。系统等待只上色。Suggested Ask 横幅即使开了 Play sounds 也保持静音。',
      ],
    },
    { type: 'h2', text: '会话如何离开面板' },
    {
      type: 'ul',
      items: [
        'SessionEnd（clear、logout、prompt_input_exit、…）——权威信号。',
        '同一 UI slot + 新 SessionStart——之前的 id 会以 superseded 结束（没有 SessionEnd 的 /new · /clear）。',
        '本地 producer PID 消失——应用会以 process_gone 清理（关闭终端 / kill）。',
      ],
    },
    { type: 'h2', text: '设计说明' },
    {
      type: 'ul',
      items: [
        '对象是任务，不是 agent——机器是隧道；producer 报告任务。',
        '任务、时间线和 pending actions 的运行时数据只存在内存中。',
        '钩子失败开放；固定本地回环接入；没有项目 env vars。',
        '范围外：多显示器状态条、云同步、磁盘历史、应用内 agent chat、从 Nerve 执行 submit_input / approve。',
      ],
    },
  ],
};

const zhIngestPage: DocPage = {
  slug: 'ingest',
  title: '接入 API',
  lede: '仅本地回环：http://127.0.0.1:17890。端口是固定的，不是设置项。远程机器通过 SSH 反向隧道访问它。',
  blocks: [
    {
      type: 'p',
      text: '这份契约属于 nerve-hub：一个保存任务的小型本地守护进程。Producer 向它 POST；菜单栏应用和 tmux 插件是从它读取的 surface。任何 alias 都会被接受——没有允许列表。',
    },
    {
      type: 'ul',
      items: [
        '端口不是设置项。17890 是固定的，因为绑定它本身就是单实例锁；因此 producer 可以硬编码该地址，也没有要读取的 NERVE_* env。macOS 应用会在设置 → 本地端点下显示 endpoint，但不提供可修改的端口字段。',
        '你不需要手动启动 hub。当端口没有响应时，菜单栏应用会启动 Nerve.app 中捆绑的 nerve-hub binary；否则就连接已运行的 hub。',
      ],
    },
    { type: 'h2', text: '日志' },
    {
      type: 'p',
      text: 'hub 和每个 surface 用主流日志库写调试日志（Rust tracing、Apple Unified Logging、VS Code 的 log output channel）。不会记录 prompt 正文，只记事件名、producer、job id 和计数。',
    },
    {
      type: 'ul',
      items: [
        'nerve-hub：stderr，外加每日文件 ~/Library/Logs/Nerve/nerve-hub.log.YYYY-MM-DD（Linux：~/.local/state/nerve/logs/，Windows：%LOCALAPPDATA%\\Nerve\\Logs\\）。默认 info。`nerve-hub serve --verbose` 或 `RUST_LOG=nerve_hub=debug` 可看到每条 hook 和 surface 的 attach/detach。',
        'macOS 应用：Console.app，subsystem 为 app.nerve.Nerve，category hub。',
        'tmux / Windows 托盘：同一日志目录下的 nerve-tmux.log / nerve-windows.log。`RUST_LOG=nerve_surface_core=debug` 可看到每一帧。',
        'VS Code：Output 面板 → Nerve（log channel）。',
      ],
    },
    { type: 'h2', text: '端点' },
    {
      type: 'table',
      headers: ['Method', 'Path', '用途'],
      rows: [
        ['GET', '/v1/health', '存活检查'],
        ['GET', '/v1/jobs', '当前任务（内存中），每个任务都带有时间线'],
        ['POST', '/v1/refresh', 'Surface 刷新：回收已死的本机 PID、过期 pending、重发一帧，返回任务列表'],
        ['GET', '/v1/stream', 'SSE——向 surface 发送完整 frame'],
        ['POST', '/v1/snapshot', '完整任务快照——需要 alias'],
        ['POST', '/v1/events', '增量事件——创建任务时需要 alias'],
        ['POST', '/v1/demo', '内置演示任务'],
        ['POST', '/v1/clear', '清除内存中的任务'],
        ['GET', '/v1/actions/pending?producerId=', '轮询 action queue'],
        ['POST', '/v1/actions/result?producerId=', '报告 action 完成'],
      ],
    },
    { type: 'h2', text: '快照请求体' },
    {
      type: 'code',
      lang: 'json',
      code: `{
  "alias": "gpu-box",
  "machineKind": "linux",
  "jobs": [
    {
      "id": "claude-code:sess_1",
      "kind": "session",
      "name": "nerve",
      "alias": "gpu-box",
      "producer": {
        "id": "claude-code",
        "name": "Claude Code",
        "kind": "agent.claude"
      },
      "lifecycle": "active",
      "current": { "type": "thinking", "summary": "…" },
      "attention": { "level": "none" },
      "health": "ok",
      "progress": { "kind": "none" },
      "createdAt": "…",
      "updatedAt": "…",
      "version": 1
    }
  ]
}`,
    },
    {
      type: 'ul',
      items: [
        'alias——显示在面板中的自由形式机器标签',
        'kind——任务形态（session、build、test、…），不是“agent”',
        'producer——报告任务的一方',
        'name——通常是项目 basename（cwd）；状态存在于 current / attention',
        'attention.level——none < informational < suggested < required < urgent。表面从分面派生显示色，从不靠自由文本推断状态。',
        'attention.reason——Ask（input、approval、auth、permission、decision、elicitation、review）可打断；Wait（resource、queue、failure 等）只上色为 Attention，默认不弹横幅。',
      ],
    },
    { type: 'h2', text: 'Surface stream' },
    {
      type: 'p',
      text: 'GET /v1/stream 使用 Server-Sent Events。每个 frame 都携带完整事实——没有 delta protocol。',
    },
    {
      type: 'code',
      lang: 'json',
      code: JSON.stringify(hubFixture, null, 2),
    },
    {
      type: 'ul',
      items: [
        'jobs——权威的完整集合。连接时会收到第一个 frame。',
        'departed——自上一个 frame 以来已移除任务的终止状态（lifecycle ended、endedAt、outcome）。它是一个提示，让 surface 不会丢失结尾；jobs 仍是权威来源。',
        'notifications——带唯一通知 ID、目标客户端实例和连接的执行指令。Ask、级别升级、120 秒去重、single/all 与目标选择全部在 hub；优先顺序是 macos、windows、tether、vscode、tmux。该顺序只对以 notifications=true 注册的连接排序；tmux 侧栏等只负责显示的 surface 不注册，因此既不会被选中，也不会显示为通知 owner。带 notifications=true 且尚未提交偏好的 surface 可以接收。无人能展示的 Ask 会在有客户端可接收时再试一次。已经发出的通知不会在重连或轮询时重放；旧协议必须升级。',
        '重新连接就是重新同步——断开连接后，下一个第一 frame 仍然是完整集合。',
        'frame 中的每个任务都与 /v1/jobs 返回的任务形状相同，包括 hub 为它保存的时间线：最多 40 个条目，不包含 heartbeat。',
          '?surface=<label>&instanceId=<unique>&notifications=true registers a notification executor; PUT /v1/clients/<instance> configures eligibility. GET /v1/frame is the polling/recovery endpoint. GET/PUT /v1/machines and connect/disconnect/discover operations are hub-owned SSH settings.',
      ],
    },
    {
      type: 'callout',
      title: '常驻 hub 的生命周期',
      text: '所有界面断开后，hub 依然常驻。nerve-hub ensure 负责单例发现、后台启动与就绪检查。订阅数只描述投递路线；任务一直留在内存里，直到 hub 重启。',
    },
    { type: 'h2', text: 'Action 协议（producer 自行轮询）' },
    {
      type: 'code',
      lang: 'bash',
      code: `curl -s 'http://127.0.0.1:17890/v1/actions/pending?producerId=my-producer'
curl -s -X POST 'http://127.0.0.1:17890/v1/actions/result?producerId=my-producer' \\
  -H 'Content-Type: application/json' \\
  -d '{"id":"<pending-id>","state":"succeeded","message":"ok"}'`,
    },
    {
      type: 'p',
      text: '不存在 /v1/actions/invoke——hub 会回答 404。执行 action（Open / Focus、Copy）是 surface capability：hub 统一提供展示操作；surface 只执行 Open / Focus、Copy 等导航操作。',
    },
    {
      type: 'p',
      text: '仓库中的 wire sample：fixtures/demo_snapshot.json——`./scripts/nerve.sh --demo` 会将它 POST 到 /v1/snapshot。',
    },
  ],
};

const zhPrivacyPage: DocPage = {
  slug: 'privacy',
  title: '隐私',
  lede: '你不必盲目相信隐私声明，可以直接阅读证明它的源码。',
  blocks: [
    {
      type: 'ul',
      items: [
        '任务、时间线和 pending actions 只存在于 nerve-hub 进程内存中',
        '每个任务的最后一条 prompt（extensions.lastPrompt，400 个字符）会在同一个本地回环快照中传输，且只存在于 hub RAM——它会随任务和 hub 一起消失',
        '关闭 Nerve 界面保留 hub 与任务；重启 hub 才会清除本机内存状态',
        '只有 UI 偏好保存在 UserDefaults；机器身份与 SSH 配置由 hub 持久化，任务仅存于内存',
        '每台机器运行自己的常驻单例 hub。本机 hub 通过 SSH LocalForward 连接远程 hub，先运行远程 nerve-hub ensure，再订阅仅本机任务的协议流；不会自动安装远程程序。断线保留快照并显示离线，重连全量替换。SSH 配置与连接由 hub 管理。',
        '接入永远不会离开 127.0.0.1',
        '远程主机只通过你配置的 SSH 反向隧道连接',
        '钩子失败开放——agent 永远不会因 Nerve 而阻塞',
      ],
    },
    {
      type: 'callout',
      text: '没有“保存名称/摘要”开关，因为任务数据根本不会持久化。Demo 和 clear 也只是 HTTP ingest。',
    },
  ],
};

const zhDocPages: DocPage[] = [
  {
    slug: 'get-started',
    title: '开始使用',
    lede: 'Nerve 通过开放的本地回环协议，汇总 agent 已经在推送的状态；你也可以自己实现这套协议。',
    blocks: [
      { type: 'h2', text: 'macOS 上的 Tether 插件' },
      {
        type: 'p',
        text: '在 Tether 的 Settings → Extensions → Install 中选择本仓库的 surfaces/tether 目录，即可动态安装 Nerve 的任务面板和常驻底部状态条。允许网络权限后，插件只读取固定的本机 hub SSE 地址。nerve-hub 需要单独运行；Web 插件不会安装或启动原生程序。启停和卸载都在 Extensions 中完成。',
      },
      {
        type: 'p',
        text: '面板中的状态统一使用同一种圆点，以颜色区分。悬停查看含义，点击过滤，再次点击恢复全部。通过搜索图标或 ⌘/Ctrl F 搜索，用方向键浏览，点击任务或按 Enter 展开活动与时间线。连接中断时保留并淡化最后一份快照；悬停连接圆点查看恢复说明，点击重连图标重新连接。',
      },
      {
        type: 'p',
        text: '使用支持 tabIndicator 插件贡献的 Tether 版本时，任务状态还会显示为对应 tab 名称前的彩色圆点。关联依据机器和控制 TTY，重命名 tab 不影响关联。机器由 hub 命名：本机用 Bonjour 名（LocalHostName.local，不随网络变化），远端用连到它的 ~/.ssh/config Host——也就是 Tether tab 打开时用的那个 Host。需要同步更新 hub、钩子和已安装的 Web 插件；下一条钩子事件会提供终端身份。hub 为每个终端选择一个状态；分屏 tab 显示当前聚焦终端的状态，与 hub 断开后清除标志。',
      },
      {
        type: 'p',
        text: 'Nerve 和 Tether 第一次启动时会请求通知权限。如果已经拒绝，各自会提示打开系统设置 → 通知。之后 Ask、失败和长时间完成由被选中的一端提醒。菜单栏应用在已连接且允许通知时优先，因此两边不会同时打断。当时没有接收方的 Ask，会在有 surface 可以接收时再试一次。已经发出的通知不会重放。',
      },
      { type: 'h2', text: '系统要求' },
      {
        type: 'p',
        text: 'hub 和钩子插件在哪都能跑。你拿到哪种界面，取决于这台机器。',
      },
      {
        type: 'table',
        headers: ['机器', '界面', '需要'],
        rows: [
          ['macOS 14+', '菜单栏色带', '从源码构建应用需要 Xcode 15+'],
          ['Windows 10/11', '托盘图标 + 弹出面板', '除了二进制文件之外无需其他'],
          ['Linux，或以上任意一种', 'tmux 侧栏 · VS Code 扩展', 'tmux 3.x · VS Code 1.90+'],
        ],
      },
      {
        type: 'ul',
        items: [
          'Rust 1.82+（从源码构建 nerve-hub 时需要）',
          'Node 18+（Claude 钩子插件）或 Python 3（Codex 钩子插件）',
          'OpenSSH 客户端（用于远程机器）',
        ],
      },
      { type: 'h2', text: '从仓库运行' },
      {
        type: 'code',
        lang: 'bash',
        code: `./scripts/nerve.sh --run

# optional: demo jobs (hub must already be running)
./scripts/nerve.sh --demo

# optional smoke checks
./scripts/nerve.sh --verify-loop`,
      },
      {
        type: 'p',
        text: 'macOS 上菜单栏会出现一条连续状态条——没有 Dock 图标，也没有悬浮窗口。Windows 上同样的状态折叠进通知区图标，状态条本身则移进它背后的弹出面板。',
      },
      { type: 'h2', text: '状态条操作' },
      {
        type: 'table',
        headers: ['操作', '效果'],
        rows: [
          ['左键点击', '打开状态面板（↑/↓，Enter 展开；展开行会显示最后一条提示、详情、时间线和操作）'],
          ['右键点击', '打开设置…或退出 Nerve'],
        ],
      },
      {
        type: 'p',
        text: '设置：通用（菜单栏、面板、端点）· 机器（SSH 隧道）· 外观（状态条尺寸与颜色）· 通知 · 关于。',
      },
      { type: 'h2', text: '网站（本站）' },
      {
        type: 'code',
        lang: 'bash',
        code: `cd index
npm install
npm run dev      # local preview
npm run build    # static → index/dist/`,
      },
    ],
  },
  zhPluginPage,
  zhMachinesPage,
  zhTmuxPage,
  zhVscodePage,
  zhWindowsPage,
  zhStatusPage,
  zhIngestPage,
  zhPrivacyPage,
];

export const docNavByLocale: Record<Locale, DocNavItem[]> = {
  en: docNav,
  zh: zhDocNav,
};

export const docPagesByLocale: Record<Locale, DocPage[]> = {
  en: docPages,
  zh: zhDocPages,
};

export function getDocNav(locale: Locale): DocNavItem[] {
  return docNavByLocale[locale];
}

export function getDocPage(slug: string, locale: Locale = 'en'): DocPage | undefined {
  return docPagesByLocale[locale].find((p) => p.slug === slug);
}
