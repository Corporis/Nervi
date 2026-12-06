// The VS Code window that `./scripts/nervi.sh --snapshot-vscode` launched,
// captured over the Chrome DevTools Protocol it serves on <port>: no input
// is sent to it, and nothing outside its own page is read.
//
//   node scripts/snapshot-vscode.mjs <port> <out-dir>
//
// Writes vscode-dark.png (the whole window) and vscode-jobs-dark.png (the
// Activity Bar and the Nervi side bar), at a fixed size and scale, once the
// side bar shows the sample jobs; vscode-failed.png when it never does.
// Node's own fetch and WebSocket only.

import { writeFileSync } from "node:fs";
import { join } from "node:path";

const [port, out] = process.argv.slice(2);
if (!port || !out) {
  console.error("usage: snapshot-vscode.mjs <port> <out-dir>");
  process.exit(2);
}

const WIDTH = 1280;
const HEIGHT = 800;
const SCALE = 2;
/** A sample job's name: the side bar has drawn the frame once it shows. */
const DRAWN = "long-job";
const TICK_MS = 250;
const TICKS = 240;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function workbench() {
  for (let tick = 0; tick < TICKS; tick += 1) {
    try {
      const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = targets.find((t) => t.type === "page" && t.url.includes("workbench"));
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      // Not serving yet.
    }
    await sleep(TICK_MS);
  }
  throw new Error(`no workbench page on :${port}`);
}

async function connect(url) {
  const socket = new WebSocket(url);
  const pending = new Map();
  let next = 0;
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    const settle = pending.get(message.id);
    if (!settle) return;
    pending.delete(message.id);
    settle(message);
  };
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(new Error(`could not open ${url}`));
  });
  const call = (method, params = {}) =>
    new Promise((resolve, reject) => {
      next += 1;
      pending.set(next, (message) =>
        message.error ? reject(new Error(`${method}: ${message.error.message}`)) : resolve(message.result),
      );
      socket.send(JSON.stringify({ id: next, method, params }));
    });
  return { call, close: () => socket.close() };
}

async function evaluate(cdp, expression) {
  const { result } = await cdp.call("Runtime.evaluate", { expression, returnByValue: true });
  return result.value;
}

async function capture(cdp, name, clip) {
  const params = { format: "png", captureBeyondViewport: false };
  if (clip) params.clip = { ...clip, scale: 1 };
  const { data } = await cdp.call("Page.captureScreenshot", params);
  const path = join(out, name);
  writeFileSync(path, Buffer.from(data, "base64"));
  console.log(`ok: ${path}`);
}

const cdp = await connect(await workbench());
await cdp.call("Emulation.setDeviceMetricsOverride", {
  width: WIDTH,
  height: HEIGHT,
  deviceScaleFactor: SCALE,
  mobile: false,
});
let drawn = false;
for (let tick = 0; tick < TICKS && !drawn; tick += 1) {
  drawn = await evaluate(cdp, `document.querySelector(".part.sidebar")?.innerText.includes(${JSON.stringify(DRAWN)}) ?? false`);
  if (!drawn) await sleep(TICK_MS);
}
if (!drawn) {
  // What it showed instead, for whoever reads the failure.
  await capture(cdp, "vscode-failed.png");
  console.error(await evaluate(cdp, "document.body.innerText.slice(0, 2000)"));
  throw new Error("the Nervi side bar never showed the sample jobs");
}
// Let the resize settle and the badge and status bar catch up.
await sleep(1500);
await capture(cdp, "vscode-dark.png");
const jobs = await evaluate(
  cdp,
  `(() => {
    const bar = document.querySelector(".part.activitybar").getBoundingClientRect();
    const side = document.querySelector(".part.sidebar").getBoundingClientRect();
    const top = Math.min(bar.top, side.top);
    return { x: Math.floor(bar.left), y: Math.floor(top),
             width: Math.ceil(side.right - bar.left), height: Math.ceil(Math.max(bar.bottom, side.bottom) - top) };
  })()`,
);
await capture(cdp, "vscode-jobs-dark.png", jobs);
cdp.close();
