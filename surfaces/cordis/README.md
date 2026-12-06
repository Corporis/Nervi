# Nervi for Cordis

A web plugin with no view of its own: `manifest.json` and a background page
in `web/` (`background.js`, with the pure logic in `model.js`), installed from
Cordis's Settings → Extensions, or from a checkout with
`./scripts/nervi.sh --cordis` (Cordis's own `--install-plugin` /
`--update-plugin`). Installing or updating allows the hub addresses the
manifest declares; with Cordis open, Reload the extension so it picks them up.

Notifications are the system's (Cordis's `host.notify`, shown while Cordis is
in front as well), never also an in-app notice (`host.notice`). They go out with the
hub's notification id and the job as `activation`, answered by a
`notificationResult` event that the page reports back to the hub.

Its Settings button opens `nervi://settings`, the macOS app's Settings window.

The status ribbon is the macOS one: the same weights, length curve, motion
style and colours (lifted 4% toward white on a dark background), sent as
`host.status`. It reports the hub's `tabIndicators` unchanged — one status per
terminal, chosen by the hub — and only colours them, with the same palette. Cordis draws each before that tab's
name, before a tmux session whose pane it is, and on the tab showing that
session.

Clicking the ribbon opens the job list just above it, as a menu. The page sends
that list with `panel.set` (`model.panel`), and Cordis draws it with the same
menu component as its own host picker; the toolbar is the menu's footer, and
presses come back as `panel` events. Opening a job brings
its terminal forward and closes the list.

Keep `nervi-hub` running. It is the same loopback hub the macOS app uses.

Model tests: `node --test testing/cordis/model.test.cjs`.
