# Nervi for Cordis

A web plugin with no view of its own: `manifest.json` and a background page
in `web/` (`background.js`, with the pure logic in `model.js`). The Mac
Cordis ships it: a Cordis built beside this checkout carries this folder
(Cordis's `desktop/bundled-plugins`), and installing that Cordis installs or
updates the plugin; it is turned off in Settings → Extensions, not
uninstalled. Between Cordis builds, `./scripts/nervi.sh --cordis` updates it
from the checkout (Cordis's own `--update-plugin`; a sandboxed Cordis reads
the folder once it has been given it — the home folder at first launch, or
this folder through Settings → Extensions → Nervi → Update…), and a running
Cordis reloads it within two seconds. Installing or updating grants access
to the declared hub addresses and the Nervi companion app. Cordis can then start the bundled hub, read the ribbon
and notification preferences Nervi publishes, and report notification delivery.

Notifications are the system's (Cordis's `host.notify`, shown while Cordis is
in front as well), never also an in-app notice (`host.notice`). They go out with the
hub's notification id and the job as `activation`, answered by a
`notificationResult` event that the page reports back to the hub.

Its Settings button opens `nervi://settings`, the installed desktop app’s GPUI Settings window.

Away from the Mac, notifications go to the iPhone. The page's one stream
also carries a second executor, `cordis-phone` (`relayInstanceId`), with
`deliverWhen: "away"`. The hub tells it
only while the screen is locked or there has been no input for
`awayAfterMinutes` (default 3). It hands each notification to
`host.notifyDevices` (permission `devices.notify`), and Cordis carries it
through the person's own iCloud to every iPhone with Cordis signed in to the
same Apple ID. Nervi.app's Settings ▸ Notifications ▸ iPhone turns it off
(`notifyPhoneWhenAway`) and sets Away After (`awayAfterMinutes`, 1–30
minutes). An Ask or finished turn still waiting when the person leaves
reaches the iPhone then, once. Lock and idle come from Nervi.app, or from the
hub's own look at the Mac while Nervi.app is not running. Each notice names the job's terminal
(`extensions.terminal`, as Open uses it), so tapping it on the iPhone opens
that machine's saved host in Cordis and selects the agent's tmux pane. An
agent in one of the Mac's own Cordis tabs opens through the Mac, while Cordis
there offers its terminals to other devices.

The status ribbon is the macOS one: the same weights, length curve, motion
style and colours (lifted 4% toward white on a dark background), sent as
`host.status`. It reports the hub's `tabIndicators` unchanged — one status per
terminal, chosen by the hub — and only colours them, with the same palette. Cordis draws each before that tab's
name, before a tmux session whose pane it is, and on the tab showing that
session.

Clicking the ribbon opens the job list just above it, as a menu. The page sends
that list with `panel.set` (`model.panel`), and Cordis draws it with the same
menu component as its own host picker; the toolbar is the menu's footer, and
presses come back as `panel` events. The footer shows two colored counts,
running first and needs attention second. Opening a job brings
its terminal forward and closes the list. Cordis reaches only its own tabs:
an agent in a Terminal or iTerm2 tab is opened by Nervi.app instead, asked
through the hub (`POST /v1/focus`), which hands the job to the surfaces that
open for others and answers once one got there. Without Nervi.app running,
such a job cannot be located from Cordis.

The plugin and Nervi.app share one loopback hub. Without the companion app,
start it with `nervi-hub ensure`.

Model tests: `node --test testing/cordis/model.test.cjs`.
