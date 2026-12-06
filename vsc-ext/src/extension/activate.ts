import * as vscode from "vscode";
import { HubClient } from "../hub/client";
import { createNerviLog } from "../log";
import { AskToast } from "../notify/askToast";
import { JobStore } from "../store/jobStore";
import { showJobs } from "./views";

export function activate(context: vscode.ExtensionContext): void {
  const store = new JobStore();
  const askToast = new AskToast();
  const log = createNerviLog();
  const client = new HubClient(store, {
    extensionPath: context.extensionPath,
    spawnEnabled: () =>
      vscode.workspace.getConfiguration("nervi").get("hub.spawn", true),
    log,
    notificationsEnabled: () => vscode.workspace.getConfiguration("nervi").get("notifications.ask",true),
    onNotification: event => askToast.present(event, store.snapshot().jobs.find(job=>job.id === event.jobId)),
  });

  showJobs(context, store, () => client.reconnect());
  context.subscriptions.push(
    log,
    vscode.workspace.onDidChangeConfiguration(event => { if (event.affectsConfiguration("nervi.notifications")) void client.configureNotifications(); }),
    { dispose: () => client.stop() },
  );
  client.start();
}

export function deactivate(): void {
  // HubClient.stop runs through the subscription disposer. Never kill the hub.
}
