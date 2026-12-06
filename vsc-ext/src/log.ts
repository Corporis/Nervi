import * as vscode from "vscode";

/** VS Code log output channel. Open via Output → Nervi. */
export type NerviLog = vscode.LogOutputChannel;

export function createNerviLog(): NerviLog {
  return vscode.window.createOutputChannel("Nervi", { log: true });
}
