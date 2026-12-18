import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { strict as assert } from "node:assert";

function extensionManifestPath(): string {
  let dir = __dirname;
  while (dir !== dirname(dir)) {
    const candidate = join(dir, "package.json");
    if (existsSync(candidate) && dir.endsWith("vsc-ext")) return candidate;
    dir = dirname(dir);
  }
  throw new Error(`could not locate vsc-ext/package.json from ${__dirname}`);
}

const pkg = JSON.parse(readFileSync(extensionManifestPath(), "utf8")) as {
  activationEvents?: string[];
  contributes?: {
    commands?: Array<{ command: string; title: string }>;
    viewsContainers?: { activitybar?: Array<{ id: string; icon: string }> };
    configuration?: { properties?: Record<string, { default?: unknown }> };
  };
};

/** The width and height each subpath of a traced icon spans, in its own
 *  units. The tracer writes `M`/`m`, `l`, `c` and `z` only. */
function subpathSpans(d: string): Array<{ width: number; height: number }> {
  const spans: Array<{ width: number; height: number }> = [];
  let x = 0, y = 0, startX = 0, startY = 0;
  let box: { x0: number; x1: number; y0: number; y1: number } | undefined;
  const grow = (): void => {
    box = box
      ? { x0: Math.min(box.x0, x), x1: Math.max(box.x1, x), y0: Math.min(box.y0, y), y1: Math.max(box.y1, y) }
      : { x0: x, x1: x, y0: y, y1: y };
  };
  const close = (): void => {
    if (box) spans.push({ width: box.x1 - box.x0, height: box.y1 - box.y0 });
    box = undefined;
  };
  for (const [, command, rest] of d.matchAll(/([MmLlCcZz])([^MmLlCcZz]*)/g)) {
    const numbers = (rest.match(/-?\d+(?:\.\d+)?/g) ?? []).map(Number);
    const relative = command === command.toLowerCase();
    if (command === "z" || command === "Z") {
      close();
      x = startX;
      y = startY;
      continue;
    }
    // A curve's last pair is where it ends; its control points stay inside
    // a traced outline closely enough for a span.
    const step = command.toLowerCase() === "c" ? 6 : 2;
    for (let i = 0; i + step <= numbers.length; i += step) {
      const endX = numbers[i + step - 2];
      const endY = numbers[i + step - 1];
      x = relative ? x + endX : endX;
      y = relative ? y + endY : endY;
      if (command.toLowerCase() === "m" && i === 0) {
        close();
        startX = x;
        startY = y;
      }
      grow();
    }
  }
  close();
  return spans;
}

suite("manifest", () => {

  test("the Activity Bar icon is the mark alone, on no ground", () => {
    // VS Code paints the SVG as a mask in the bar's foreground colour: a
    // subpath as large as the view box is a filled square behind the mark.
    const containers = pkg.contributes?.viewsContainers?.activitybar ?? [];
    assert.equal(containers.length, 1);
    const svg = readFileSync(join(dirname(extensionManifestPath()), containers[0].icon), "utf8");
    const [, , , side] = (svg.match(/viewBox="([^"]+)"/)?.[1] ?? "").split(/\s+/).map(Number);
    const scale = Number(svg.match(/scale\((-?[\d.]+)/)?.[1] ?? 1);
    const spans = [...svg.matchAll(/\sd="([^"]+)"/g)].flatMap(([, d]) => subpathSpans(d));
    assert.ok(spans.length > 0, "the icon has an outline");
    for (const span of spans) {
      assert.ok(
        span.width * Math.abs(scale) < side * 0.99 || span.height * Math.abs(scale) < side * 0.99,
        "no subpath fills the view box",
      );
    }
  });

  test("never contributes reverse-control commands", () => {
    const commands = (pkg.contributes?.commands ?? []).map((item) =>
      item.command.toLowerCase(),
    );
    for (const forbidden of ["approve", "cancel", "submit", "reject", "dismiss"]) {
      assert.equal(
        commands.some((command) => command.includes(forbidden)),
        false,
        forbidden,
      );
    }
  });

  test("does not expose a hub endpoint setting", () => {
    const keys = Object.keys(pkg.contributes?.configuration?.properties ?? {});
    assert.equal(
      keys.some((key) => /endpoint|port|url/i.test(key)),
      false,
    );
  });

});
