# Nerve for Tether

A web plugin: `manifest.json` and the page in `web/`, installed from
Tether's Settings → Extensions. Its Settings button opens `nerve://settings`,
the macOS app's Settings window.

It reports the hub's `tabIndicators` unchanged — one status per terminal,
chosen by the hub — and only colours them, with its palette. Tether draws each before that tab's
name, before a tmux session whose pane it is, and on the tab showing that
session.

Keep `nerve-hub` running. It is the same loopback hub the macOS app uses.
Public instructions live in the website's `/docs/get-started` page.

Model tests: `node --test testing/tether/model.test.cjs`.
