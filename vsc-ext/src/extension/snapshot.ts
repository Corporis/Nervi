import { readFileSync } from "node:fs";
import { join } from "node:path";
import * as vscode from "vscode";
import { parseFrame } from "../model/job";
import { JobStore } from "../store/jobStore";
import { showJobs } from "./views";

/** The frame the snapshot draws, beside the extension's `package.json`. */
export const SAMPLE_FRAME = "sample-frame.json";

/**
 * The Jobs view, its badge and the status bar item over a sample frame, for a
 * picture of them in VS Code itself (`./scripts/nervi.sh --snapshot-vscode`).
 * Its own bundle (`rslib.snapshot.config.mts`), never packaged.
 *
 * It never talks to the hub: the frame is the testkit's sample jobs as the
 * hub's own projection publishes them (`nervi-surface-core` example
 * `sample_frame`), on sample machines that name nobody's.
 */
export function activate(context: vscode.ExtensionContext): void {
  const store = new JobStore();
  showJobs(context, store, () => undefined);
  store.applyFrame(parseFrame(readFileSync(join(context.extensionPath, SAMPLE_FRAME), "utf8")));
  void vscode.commands.executeCommand("nervi.showJobs");
}

export function deactivate(): void {}
