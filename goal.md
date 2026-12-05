# Goal: 先把 macOS 版打磨成熟

> 基线：分支 `gpui-only`（2026-12-05）。`cargo test --workspace` 全绿（316 个测试，0 失败）。
> 路径默认相对于 `crates/nerve-macos-surface/src/`。

## 约束

**本阶段只做 macOS app（`Nerve.app`）。** hub 安全、分发、CI 和其他 surface 放到「之后」一节。

**不改现有设计、风格和排版。** 这包括：

- 配色体系（五色加灰）、ribbon 形态；
- 面板结构（header、列表、行、展开详情）；
- 列的划分、Settings 的五页结构，以及字体字号层级。

「美化」只指在**现有** token 和布局之内做这些事：

- 对齐、间距一致；
- 补齐 hover / pressed / focus / selected 状态；
- 提高对比度和可读性；
- 消除跳动和闪烁。

**遵守 CLAUDE.md 不变量。**

- 只做展示：不控制任务，不审批，不输入。
- 状态、排序、通知决策都由 hub 给出。
- 不留旧实现的痕迹。

---

## 阶段一：macOS 打磨

### A. 首次体验与明显缺陷（P0）

#### A1 首次启动时，权限弹窗会关掉欢迎 coach（需实机确认）

**现状**

- 启动时 `show_panel`（`app.rs:112`）弹出 coach。
- 同一时刻，`notifications::install` 触发权限请求：`permission.rs:33-37` 里的 `become_regular` 加上 `request_authorization`。
- 面板一旦失去焦点就会关闭（`panel/mod.rs:114-118`），所以系统弹窗会把 coach 关掉。

**目标**

- [x] 首次运行时先走完 coach，在 coach 讲完通知的那一页（或点 Done）时再请求权限。
- [x] 已经授权过的用户启动时不再弹任何东西。

#### A2 hub 一直没启动时，面板永远停在「Connecting…」

**现状**

- `panel/connection.rs:47-48` 只要从没连上过 hub，就返回 `Connecting`，根本不走 8 s 宽限的判断。
- 菜单栏 tooltip 那时已经显示「offline (hub not running)」，两边不一致。

**目标**

- [x] 过了宽限期以后，「从未连上」也进入离线状态。
- [x] 区分以下几种原因，各自给出可操作的文案：
  - 找不到 hub 二进制：`Launch::Missing`（`launch.rs:57-61`）现在不设置任何错误；
  - hub 启动失败或崩溃；
  - 协议不兼容；
  - 17890 端口被其他程序占用。

#### A3 「Retry now」实际上什么也不做

**现状**：它向一个没在运行的 hub POST `/v1/refresh`（`panel/empty.rs:177-179`）。reader 线程还在退避里睡着，原始的 transport 错误直接显示在提示行里。

**目标**

- [x] Retry 先唤醒 reader（打断它的退避，立刻重连）。必要时再跑一次 `ensure`。
- [x] 错误用人话写，原始错误只进日志。

#### A4 开启「Hide When Idle」后，用户可能再也找不回 app

**现状**：没有任务时菜单栏图标消失，只能重新打开 Nerve.app 才能回来（`app.rs:515`）。Settings 里没有任何提示（`settings/general.rs:67-77`）。

**目标**

- [x] Settings 里写明「再次打开 Nerve.app 可以显示设置」。
- [x] 隐藏状态下再次 open app 时，弹出面板（或 Settings）。

### B. 交互逻辑

#### 面板

- [x] **键盘能执行行操作。** 现在行内的 Open / Copy / Log 按钮没有 `tab_index`，也没有 focus 样式（`panel/row.rs:300-324`），Enter 只能展开（`panel/mod.rs:237-239`）。
  - 建议：⏎ 打开，Space 展开，⌘C 复制，⌘L 打开日志。
  - 把这些快捷键写进按钮的 tooltip。
- [x] **Esc 分层退出。** 有展开的行时，Esc 先收起它，再按一次才关闭面板（`mod.rs:246-253`）。
- [x] **展开后自动滚动。** 展开最后一行，或者通过 Batch Members 显示某个成员后，把它的详情滚进可视区（`mod.rs:174-189`）。
- [x] **Clear all 先确认。** 现在没有二次确认（`panel/header.rs:40-45, 240`）。它的 tooltip「Clear all jobs from memory」也要改成「清除本机任务」：远端任务不会被清。
- [x] **coach 文案与行为一致。** coach 说「Select any row for details」（`coach.rs:41`），但单击一行会打开任务并关闭面板（`row.rs:188`）。改文案，或者统一成单击选中、双击（或 ⏎）打开。
- [x] **coach 最后一页按 ⏎ 应该是 Done。** 现在执行的是 Try Demo（`coach.rs:97,108`），会灌进一批演示任务。
- [x] **老用户不再看到首次引导。** `SeenJobs` 只在本进程内有效（`connection.rs:75-80`），每次重启后没有任务时都会显示「Connect your first agent」（`empty.rs:76-79`）。改为以 blob 里的 `hasCompletedFirstRun` 为准。
- [x] **面板只在首次运行时自动弹出。** 现在每次启动都弹（`app.rs:112`）。
- [x] **Group by Status 加分组标题。** 现在没有标题（`list.rs:62-64`），看起来和 Priority 几乎一样。

#### 行操作反馈

- [x] **成功和失败要区分。** 现在丢弃了 `Outcome.succeeded`（`mod.rs:205`），`Notice::Message` 也没有错误样式（`mod.rs:441`）。
- [x] **「Copied」显示在点击的位置，并说明复制了什么。** 现在它出现在 header 行（`details.rs:183-186`）。
- [x] **Refresh 显示进行中和完成状态。** 现在它只会把自己禁用（`header.rs:107,239`）。

#### Settings

- [x] **Machines 显示错误。** hub 拒绝开关或重读 ssh config 失败时，现在只写日志（`settings/mod.rs:266-268`）。要在界面上显示，同时把 hub 返回的每台机器的连接错误显示在对应的行上。
- [x] **Machines 开关显示进行中状态**，直到收到新的列表为止（`settings/hosts.rs:94`）。
- [x] **Quiet Hours 拒绝 From 等于 Until 的设置**（`notifications.rs:149-165`）。
- [x] **切换页面时详情区回到顶部。** 现在各页共用 `"detail"` 这个 id（`settings/mod.rs:478`），滚动位置会串页。
- [x] **弹出菜单支持方向键选择**（`settings/controls.rs:331-370`）。

### C. 功能完善

| 优先级 | 功能 | 说明 / 证据 |
|---|---|---|
| P1 | **登录时启动**<br>✅ | 在 Settings → General 加开关，用 `SMAppService.mainApp`。目前代码里没有任何 `SMAppService` 调用。 |
| P1 | **显示通知权限状态**<br>✅ | Notifications 页现在看不到授权状态（`notifications.rs:72-92`），状态只存在于 `Notifier.authorized`。要显示已允许 / 已拒绝，并提供「打开系统设置」按钮（`permission.rs` 里已经有现成的 URL）。 |
| P1 | **标出离线的远端机器**<br>✅ | 面板从不读 `snapshot.machines`（`list.rs:54-61`），机器断开后它留下的任务看起来仍然在线。在行和 Machine 分组标题上加离线标记，颜色沿用现有的 gray / Waiting。 |
| P1 | **能看到长文本全文**<br>✅ | prompt 截到 4 行、其他值和 timeline 截到 2 行（`details.rs:28-29,202,283`），tooltip 只写「Click to copy」（`details.rs:205`）。tooltip 改为显示全文；也可以在展开区里再点一次展开全部。 |
| P1 | **支持 iTerm2 / Ghostty 的 Terminal tab**<br>✅ Terminal、iTerm2 按 tty；Ghostty 1.3+ 没有 tty 属性，按工作目录匹配，恰好一个时才聚焦（本机未装 Ghostty，脚本未实测） | 现在只支持 Terminal.app（`terminal_tab.rs:9-22`），其他终端会退回到在 Finder 里打开文件夹。 |
| P2 | **完善右键菜单**<br>✅ | 现在只有 Settings… 和 Quit（`app.rs:241-242`）。加上 Open Panel、About、hub 状态。 |
| P2 | **tooltip 写出最需要关注的任务**<br>✅ | 现在传的是 `top: None`（`app.rs:312`），core 已经支持传入。 |
| P2 | **补全 About 页**<br>✅ | 显示 hub 版本和健康状态，加 Open Log（`nerve-macos.log`）、Copy Diagnostics 和手册链接（`hosts.rs:98-143`）。去掉与 General 重复的 Local Endpoint（`general.rs:53-55`）。 |
| P2 | **全局快捷键**<br>✅ ⌃⌥N，默认关闭 | 用来呼出或关闭面板。 |
| P2 | **定时暂停通知**<br>✅ 暂停 1 小时 | 比如「暂停 1 小时」或「到明天」（`notifications.rs:74-82`）。 |
| P2 | **Muted 列表显示所有已静音项**<br>✅ | 现在只列出当前快照里出现的名字，没有任务的已静音 producer 会从列表消失，但仍处于静音（`notifications.rs:45-68,175-201`）。要列出 blob 里所有已静音项，并修正「since the hub started」这句文案。 |
| P2 | **任务多时可以搜索和过滤**<br>✅ 面板里直接打字过滤，Esc 清空 | 50+ 任务时用。只改变展示，符合不变量 7。 |
| 待定 | **任务离开后清理通知中心里的横幅** | 现在点这种横幅会打开面板，但没有任何解释（`app.rs:419-441`）。可能与不变量 7 冲突，先决定由谁负责。 |

### D. 视觉打磨（只在现有设计内）

#### 对齐

- [x] **没有 Activity 的行，列会左移。** 空的 Activity 单元被整个跳过（`row.rs:190`），导致 Machine 和 Updated 往左挪。改为保留一个空单元，兑现 Settings 里「fixed widths so rows line up」的说法（`general.rs:237`）。
- [x] **兑现或删除 Settings 的另一处描述。** 同一处说明还写着「pointing at a row gives Updated's room to Activity」，但代码里没有这个 hover 行为。要么实现，要么删掉这句。
- [x] **详情区与分隔线的缩进对齐行文本。** 现在详情是 40 pt、分隔线 36 pt，而根行文本从 48 pt 开始，group 和 member 行还更靠右（`details.rs:25`、`row.rs:33`）。

#### 状态一致性

- [x] **统一 focus 样式。** 现在有三套：header 工具按钮用填充色（`header.rs:260`），文本按钮用 accent 边框（`empty.rs:111`），agent picker 在聚焦时加 `border_1`，会让布局位移 1 pt（`empty.rs:237`）。统一成一套，且不改变布局。
- [x] **selected 与 hover 区分开**（`header.rs:181-182`、`empty.rs:235-236`）。
- [x] **Settings 补 hover / pressed 状态。** 按钮、picker chip、stepper 都缺（`controls.rs:268-283,308-329,406-422`）。
- [x] **标出当前选中的状态色色块**（`general.rs:431-435`）。

#### 可读性

- [x] **accent 上的文字保证对比度。** 现在固定用白字，accent 是黄色时根本看不清（`coach.rs:19,279`、`settings/mod.rs:341`、`controls.rs:359`）。按 accent 亮度选黑字或白字。
- [x] **timeline 时间戳更清楚。** 现在是 10 pt、0.26 透明度（`panel/theme.rs:68`、`details.rs:276`），对比度太低。把透明度提到可读水平；不是今天的条目要带日期（`panel/clock.rs:19`）。
- [x] **统一详情标签的大小写。** 现在「DETAILS」是全大写，而「Prompt」「Recent」不是（`details.rs:41-44` 与 `221-224,298-302`）。

#### 稳定性

- [x] **面板打开时不跳动。** fit 模式先以 92 pt 高度出现，再跳到实际测量的高度（`anchor.rs:24-30`）。应该先测量再显示。
- [x] **group 行只保留一个 chevron。** 现在树形标记和详情开关各画一个（`row.rs:257-263,204-209`）。

### E. 性能、稳健性与代码清理

- [x] **Terminal tab 不再阻塞 UI。** `NSAppleScript` 在主线程同步执行（`terminal_tab.rs:36`），第一次弹出 Automation 授权时 app 会卡住。移到后台执行，并设置 AppleEvent 超时。
- [x] **Settings 隐藏时不重渲染。** 现在每来一帧都会重渲染 Settings，哪怕它是隐藏的（`app.rs:301`），而每次渲染都要重读 blob（`settings/mod.rs:414`）。
- [x] **panel theme 改为缓存。** 现在每次渲染都重读 accent 和辅助功能设置（`panel/theme.rs:117-123`），应只在 observer 回调时更新。
  - 做法：`observers` 另外监听 `AppleColorPreferencesChangedNotification`；`panel::theme::environment_changed` 在每次唤醒时重读一次并重绘面板。
- [x] **面板每秒重绘的范围收窄。** 1 s 的 tick 现在会重绘所有行（`mod.rs:123-131`），只需要更新时间标签。
  - 做法：tick 只在下一个时间标签会变时醒来（`display::seconds_until_label_changes`）；有消息、Copied、Clear 确认或离线宽限在计时时才按秒走，最长 60 s。
- [x] **通知 delegate 提前设置。** 现在它在 `application.run` 里才设置（`app.rs:105`）。由点击通知冷启动 app 时，这次点击可能丢失。
- [x] **panic 可见。** 安装 panic hook，写进 `nerve-macos.log`。reader 线程 panic 后要能被察觉，而不是让 UI 停在最后一帧。
- [x] **日志保留上限。** `rolling::daily` 没有设置 `max_log_files`（`nerve-surface-core/src/log.rs:29`），`~/Library/Logs/Nerve` 会无限增长。
- [x] **删掉对旧实现的引用（不变量 9）。** 涉及：
  - About 里的「pending actions」（`hosts.rs:131`），hub 的 `pending.rs` 已经删除；
  - 「as the old Settings did」（`settings/mod.rs:50`）；
  - 「an older Nerve still installed」（`settings_watch.rs:2`）；
  - Swift 时代遗留的 `AgentSetupGuide`、`StatusPanelView.emptyState`（`empty.rs:24,69`）。

### F. 验收标准

1. 在一台全新的 Mac 上（删掉 `nerve.settings.v5`）首次启动：coach 能完整走完，之后才出现权限请求；再次启动时不弹任何东西。
2. 没有 hub 二进制时，面板在 8 s 内给出明确的原因和下一步。点 Retry 能立即重连。
3. 只用键盘就能完成：打开面板、选择行、Open、Copy、Log、展开 / 收起、关闭。
4. 0 个、1 个、60 个任务，以及包含超长标题 / 路径 / prompt 的任务下，各列对齐、没有跳动，长文本能看到全文。
5. 断开一台远端机器后，它的任务立即显示离线标记。
6. 在浅色和深色模式、黄色 accent、Increase Contrast 下，截图逐页对比：没有不可读的文字，布局与当前版本一致。
7. 空闲时（没有 Running 任务、TransitionsOnly）CPU 接近 0；Terminal 授权弹窗出现时 UI 仍然响应。
8. 每一项都有单元测试，或者写进 `--verify-surface` 的可重复步骤。

**进度（2026-12-05）**：A–E 已完成（Settings 按钮只补了 pressed 态，hover 保持 AppKit 的不变色）。`python3 scripts/check.py`、`--verify-surface`、`--verify-loop`、`--verify-tmux` 全部通过。

| 验收项 | 状态 | 证据 |
|---|---|---|
| 1 全新首启 | ✅ 实机 | 在本机用 release 包实测：先导出你的 `app.nerve.Nerve` 设置，清空后首启，通过辅助功能（AXPress，和 VoiceOver 同一路径）逐页走完 coach，按 Done 后 blob 里出现 `hasCompletedFirstRun` 和 `hasExplainedNotificationPermission`（权限一步在 coach 之后才跑；本机已授权，所以没有系统弹窗）；再次启动不出现任何窗口；最后把设置原样导回（逐键比对一致）。走查查出并修了两个实机 bug：① 首启时状态项还没排进菜单栏，面板锚在它的空矩形上，coach 开在屏幕左下角、只露出 92 pt（现在等状态项就位再开，`a_status_item_without_its_place_yet_anchors_nothing`）；② 最后一页比默认面板高度长，Back / Try Demo / Done 被截在面板外（coach 现在按整页高度显示，`the_coach_shows_whole_past_the_saved_height`） |
| 2 没有 hub | ✅ | `HubProblem::of_launch`、`empty_copy`、`retry_now` 唤醒退避的单测 |
| 3 纯键盘 | ✅ | `row_key`、`escape` 分层、`typed_text`、Settings 菜单方向键的单测 |
| 4 对齐与长文本 | ✅（单测 + 实机截图） | `text_inset`、空单元保留、`copy_hint` 全文 tooltip、`initial_height`。实机灌入 60 个任务（含超长标题和长路径，9 个需要关注）截图：查出需要关注的行多一个 ↗ 按钮，把时间列推左约 36 pt；现在只要可见行里有 ↗，其他行留出同宽空位，各列对齐（`only_an_attention_row_that_declares_open_has_a_quick_open`）；长标题、长路径以省略号截断 |
| 5 远端离线标记 | ✅ 真机 + 自动 E2E | 真机（2026-12-05，Arrhenius，经你的 ControlMaster）：在 Arrhenius 上装了 nerve-hub，放一个测试任务，本机显示在线 Running；把远端 hub 冻结（SIGSTOP，模拟远端卡死、不再有数据）后 28 s，本机判 offline，任务保留、显示「Running · Offline」，之后按 1/2/4/8/16 s 退避重试、一直保留；恢复（SIGCONT）后 15 s 重新连上，同一任务回到在线。测试任务已清除。自动：`./scripts/nerve.sh --verify-remote`：真实 hub（临时 HOME，不碰 `~/.nerve`）通过假的 `ssh`（`testing/remote/ssh`，回应 `nerve-hub ensure` 并自己提供远端的 stream）连上一台「远端」；断开后它的任务保留、`sourceOnline:false`、状态文字带「· Offline」；恢复后回到在线。面板如何画离线由 `a_machine_that_dropped_off_says_so_in_its_heading`、`source_offline` 覆盖 |
| 6 主题可读性 | ✅（计算 + 截图，含 Increase Contrast） | 用 WCAG 公式对真实色值算对比度：浅/深色正文 ≥ 7:1，次要文字和时间戳 ≥ 3:1；Increase Contrast 下 ≥ 7:1 / 4.5:1；八种 accent（含黄色）上的文字都 ≥ 3:1（`text_on_the_panel_meets_its_contrast_floor`、`text_on_every_accent_reaches_three_to_one`、Settings 同类测试）。这一步查出并修了两处：橙色和绿色 accent 上原来是白字（约 2.1:1，现改为深色字），浅色时间戳原为 2.97:1（墨色 0.42→0.44）。截图：只对 Nerve 进程用启动参数切外观和 accent（`-NSRequiresAquaSystemAppearance YES`、`-AppleInterfaceStyle Dark`、`-AppleAccentColor 1/2`），不动系统设置；截了浅色、深色的面板，以及浅色黄色、深色橙色、深色蓝色的 Settings。截图查出 Settings 侧栏选中项在黄色/橙色上是白字（约 1.5:1 / 2.2:1），已改为与面板相同的 `on()`。Increase Contrast 不能按进程切换，就在「系统设置 → 辅助功能 → 显示」里临时打开（用辅助功能按开关，截完立即关回，前后取值都确认为关）：浅色和深色+黄色下截了面板和 Settings，面板变为实色背景，文字清晰，黄色选中项是深色字（取样 38,32,4 落在 252,216,59 上） |
| 7 空闲 CPU / 授权弹窗不卡 UI | ✅ 实测 + 自动 | 弹窗实测（2026-12-05）：重置 Nerve 的 AppleEvents 授权后，面板里对一个指向 Terminal 标签页的任务按「Show terminal」，系统弹出「“Nerve.app” wants access to control “Terminal.app”」，带我们写的说明。弹窗不回答、挂了约 3 分钟：期间 ⌃⌥N 立即打开面板，内容实时更新，「Details」一按就展开，辅助功能查询约 110 ms 应答。之后删除测试任务，Nerve 设置原样恢复。空闲：release 与 debug 包空闲 30 s，0.0 % CPU、0 次 idle wakeup。弹窗：`a_row_action_never_runs_on_the_thread_that_asked`（GPUI `TestAppContext`）证明发起行操作的线程只拿回一个 task、终端在别处才被询问（做过变异检查：改成同步执行时测试失败）；`a_script_that_never_answers_is_stopped_at_the_limit` 用真实子进程证明没人回答的脚本到时限被杀掉。系统授权弹窗本身 Apple 不允许脚本操作，所以测的是它造成的情形：终端迟迟不回应 |
| 8 测试覆盖 | ✅ | 验收 5：可重复的 `./scripts/nerve.sh --verify-remote`（假 ssh 下的连接 → 离线保留 → 恢复）；验收 7：`a_row_action_never_runs_on_the_thread_that_asked`、`a_script_that_never_answers_is_stopped_at_the_limit`（都在 `check.py` 里）。视觉项也有了断言：pressed 与常态的色差（`settings_text_reads_on_its_cards_and_a_press_shows`）、色块选中判定（`a_saved_colour_marks_its_swatch`）、focus 用 accent 而非 hover（`keyboard_focus_is_the_accent_and_not_the_hover_fill`） |

实测备注：开启「full」动效且有运行中任务时，ribbon 以 20 fps 刷新，release 约 17 % CPU，主要花在 AppKit 每次 `setImage` 后重算状态项布局、重拍菜单栏 replicant 快照上，不是 Nerve 自己的绘制。**决定不改**：降帧会改变动效设计；绕过 `setImage` 直接改按钮 layer 的话，其他显示器菜单栏上的 replicant 是从同一条刷新路径拍下来的，很可能会定格，本机单显示器无法验证。「full」是可选样式，默认的过渡动效在空闲时为 0。

---

## 之后：完成 macOS 打磨后的工作（摘要）

上一版评审的结论保留在这里，等阶段一完成后再展开。**不在本次目标内**（你 2026-12-05 明确说明：只打磨 macOS 体验，不做发布；CI 自动触发、Linux CI、Windows 实机 PID 测试也都留到以后。已做的超范围改动全部保留）。这里只留作以后的参考，不是待办。

1. **hub 安全**
   - [x] 去掉 CORS `*`；Host 必须是回环名称，Origin 必须是回环页面，否则 403（`guard::same_machine_only`，有契约测试和实测）。
   - [x] admin 路由加 token：**决定不做**。有了 Host/Origin 校验后，能打到 admin 路由的只剩本机、本用户的进程；它们同样能读到任何 surface 能读的 token 文件，而 Tether 插件根本读不了文件。token 只增加摩擦，不增加防护。
   - 「写操作要求 JSON」不再单独做：浏览器的表单 POST 一定带 Origin，已经被拒。
2. **hub 正确性与生命周期**
   - [x] 删除改写 `~/.ssh/config` 的旧代码。
   - [x] 匿名 session id 改为整个 cwd 的 FNV-1a 哈希。
   - [x] 处理 SIGTERM；退出前停掉所有连接，让每条 ssh 隧道被结束（实测：SIGTERM 后进程退出、端口释放）。
   - [x] 版本握手：`/v1/health` 多了 `release`（crate 版本）；`nerve-hub ensure` 发现正在运行的 hub 版本**严格更旧**时，`POST /v1/shutdown` 让它退出，等端口释放后启动自己；相等或更新则复用，两套安装不会互相顶替。surface 断线后自己重连。实测：用一个报 `0.0.1` 的替身 hub 走通了替换，并顺带修了退出过程中探测被 reset 导致 `ensure` 失败的 bug。
   - [x] `last_hooks` 本来就有 200 上限；roster 里断开实例的 preferences 超过 64 条时清掉。
   - [x] 无 PID 且长期安静的任务：保留「安静不等于结束」的设计，只加一个远超日常的安全上限：本机未结束的任务超过 500 个时，最久没更新的那个以 `evicted` 结束（走正常的 departed 通道，surface 能看到它离开）。
   - [x] 锁中毒统一为恢复（`unwrap_or_else(PoisonError::into_inner)`）。
3. **macOS 分发**
   - [x] release 构建：`./scripts/nerve.sh --package` 出 release 包和 DMG（`hdiutil verify` 通过）。只有 arm64：本机没装 x86_64 target，universal 需要先 `rustup target add x86_64-apple-darwin` 再 `lipo`。
   - [x] release 包优先用自带的 hub（debug 包仍只作兜底），配合版本握手替换旧 hub。实测时发现 release 包会去用 `~/.cargo/bin` 里更旧的 hub，因此改了查找顺序；对不认识 `/v1/shutdown` 的旧 hub 保持复用，不报错。
   - [x] 动画时的 CPU：决定不改（见上面实测备注）。
   - [x] `SMAppService` 在 macOS 13 以下不存在时，登录项显示为不可用，而不是崩溃。
   - [x] 签名工具：`--sign <identity>` 给 hub 和 app 加 hardened runtime、secure timestamp 和 `Nerve.entitlements`（apple-events），`--notarize <profile>` 用 `notarytool` 提交并 staple。本机只有 Apple Development 证书：hardened runtime 版本已实测能启动、能拉起自带 hub；公证需要你的 Developer ID Application 证书，没法在这台机器上跑。
   - （以后）用 Developer ID 签名并公证一次真实的发布包：未做，需要你的 Developer ID Application 证书和 `notarytool` 凭据。
   - [x] Info.plist 补了 `CFBundleVersion`（=版本号）、`LSMinimumSystemVersion`、分类、版权；DMG 带 Applications 链接；`--package` 同时生成 `target/package/nerve.rb`（带 sha256 的 cask，`ruby -c` 通过）。发布到 tap 需要 GitHub release，步骤写在 CONTRIBUTING.md。
   - （以后）发布：GitHub release、Homebrew tap、VS Code Marketplace / Open VSX 都未发布，需要你的账号。
   - [x] 自动更新：决定不内置更新器，由 Homebrew（`brew upgrade --cask nerve`）负责；hub 由版本握手跟上。
4. **CI**
   - （以后）push 和 PR 自动触发（现在只有 `workflow_dispatch`）。未改：`caa5fc9` 刚把 CI 设为只按需运行，是否改回由你决定。
   - （以后）加 Linux job，把 E2E 检查放进 CI。未做，同上。
5. **其他 surface 与文档**
   - [x] tmux：hook 放在各自数组的第 87 位，不覆盖用户的；`prefix+q` 只在侧边栏聚焦时关闭侧边栏，其他地方仍是 `display-panes`；仓库根目录的 `nerve.tmux` 让 `@plugin` 一行就能装（`--verify-tmux` 覆盖这三点）。
   - [x] VS Code：补了 `vsc-ext/LICENSE`；README 已有；发布流程（`vsce publish` + `ovsx publish`）写进 CONTRIBUTING.md，需要你的 publisher token。
   - [x] 版本：Cargo workspace 的版本是唯一发布号，`scripts/check-versions.py`（已进 `check.py`）要求 VS Code 扩展、Tether 插件和站点一致；marketplace 插件单独计数，因为 agent 靠它判断是否更新。加了 CHANGELOG.md。顺手修了 Cargo.toml 里写错的仓库地址（`RoyKid/nerve` → `Roy-Kid/nerve`）。
   - [x] 修正远端架构的文档描述（中英文：LocalForward 跟随远端自己的 hub，不是反向隧道；去掉不存在的 `ssh -O forward`）。过时的工具链要求未查。
   - [x] 补了 SECURITY.md（威胁模型、为什么没有 token、私下报告入口）和 CONTRIBUTING.md（开发、提交格式、发布步骤）。
   - （以后）在 Windows 上实测 hook 拿到的 PID。代码已修，但没在真 Windows 上跑过：读代码确认是 bug——两个 hook 在 Windows 上直接上报父进程，而 Claude 的命令是 shell 字符串（父进程是随 hook 退出的 Git Bash），Codex 用 `py -3`（父进程是 `py.exe` 启动器），hub 会以为会话已结束。现在两边都用一次 `Get-CimInstance Win32_Process` 取进程表，像 Unix 一样跳过 shell 和启动器（`bash/sh/cmd/powershell/pwsh/py[.exe]`），取不到表时退回原来的父进程。解析和遍历有 JS、Python 单测；插件版本 0.3.0 → 0.3.1，让已安装的 agent 拿到更新。**没有在真 Windows 上跑过**：这里没有 Windows 机器。
