import * as vscode from "vscode";
import type { JobFilter } from "../model/filter";
import type { Job } from "../model/job";
import { statusOf } from "../model/status";
import type { JobStore } from "../store/jobStore";
import { copyLocation, copySummary, performFocus } from "../ui/focus";
import { JobItem, JobsTreeProvider } from "../ui/jobsTree";
import { NerviStatusBar } from "../ui/statusBar";

const FILTERS: JobFilter[] = ["all", "attention", "running", "folder"];

/**
 * The Jobs view, its Activity Bar badge, the status bar item and the job
 * commands, all drawn from `store`. Whatever fills the store — the hub
 * client, or the snapshot's sample frame — is the caller's.
 */
export function showJobs(
  context: vscode.ExtensionContext,
  store: JobStore,
  reconnect: () => void,
): void {
  const tree = new JobsTreeProvider(store);
  tree.filter = readFilter();
  const treeView = vscode.window.createTreeView("nervi.jobs", {
    treeDataProvider: tree,
    showCollapseAll: false,
  });
  const statusBar = new NerviStatusBar(store, () =>
    vscode.workspace.getConfiguration("nervi").get("statusBar.enabled", true),
  );

  const applyChrome = (): void => {
    const snapshot = store.snapshot();


    const counts = (snapshot.summary.counts ?? {}) as Record<string,number>;
    const badgeCount = (counts.problem ?? 0) + Number(snapshot.summary.ask ?? 0);
    const badgeOn = vscode.workspace
      .getConfiguration("nervi")
      .get("badge.enabled", true);
    treeView.badge =
      badgeOn && snapshot.connected && badgeCount > 0
        ? {
            value: badgeCount,
            tooltip:
              badgeCount === 1
                ? "1 ready for you"
                : `${badgeCount} ready for you`,
          }
        : undefined;
    void vscode.commands.executeCommand(
      "setContext",
      "nervi.connection",
      tree.connection,
    );
  };

  store.onChange(applyChrome);

  const jobFromArg = (arg: unknown): Job | undefined => {
    if (arg instanceof JobItem) return arg.job;
    if (treeView.selection[0] instanceof JobItem) return treeView.selection[0].job;
    return undefined;
  };

  const setFilter = async (filter: JobFilter): Promise<void> => {
    tree.filter = filter;
    await vscode.workspace
      .getConfiguration("nervi")
      .update("filter", filter, vscode.ConfigurationTarget.Global);
    tree.refresh();
    applyChrome();
  };

  context.subscriptions.push(
    treeView,
    statusBar,
    vscode.commands.registerCommand("nervi.showJobs", async () => {
      await vscode.commands.executeCommand("nervi.jobs.focus");
    }),
    vscode.commands.registerCommand("nervi.focusJob", async (arg: unknown) => {
      const job = jobFromArg(arg);
      if (!job) return;
      const message = await performFocus(job);
      vscode.window.setStatusBarMessage(`Nervi: ${message}`, 2500);
    }),
    vscode.commands.registerCommand("nervi.focusJobQuick", async () => {
      const items = store.snapshot().jobs.map((job) => ({
        label: job.name || job.id,
        description: statusOf(job),
        detail: job.current?.summary ?? job.alias,
        job,
      }));
      const picked = await vscode.window.showQuickPick(items, {
        title: "Focus job",
        matchOnDescription: true,
        matchOnDetail: true,
      });
      if (!picked) return;
      const message = await performFocus(picked.job);
      vscode.window.setStatusBarMessage(`Nervi: ${message}`, 2500);
    }),
    vscode.commands.registerCommand("nervi.copyLocation", async (arg: unknown) => {
      const job = jobFromArg(arg);
      if (!job) return;
      vscode.window.setStatusBarMessage(`Nervi: ${await copyLocation(job)}`, 2500);
    }),
    vscode.commands.registerCommand("nervi.copySummary", async (arg: unknown) => {
      const job = jobFromArg(arg);
      if (!job) return;
      vscode.window.setStatusBarMessage(`Nervi: ${await copySummary(job)}`, 2500);
    }),
    vscode.commands.registerCommand("nervi.reconnect", reconnect),
    vscode.commands.registerCommand("nervi.filterAll", () => setFilter("all")),
    vscode.commands.registerCommand("nervi.filterAttention", () =>
      setFilter("attention"),
    ),
    vscode.commands.registerCommand("nervi.filterRunning", () =>
      setFilter("running"),
    ),
    vscode.commands.registerCommand("nervi.filterFolder", () =>
      setFilter("folder"),
    ),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("nervi")) {
        const next = readFilter();
        if (next !== tree.filter) {
          tree.filter = next;
          tree.refresh();
        }
        statusBar.render();
        applyChrome();
      }
    }),
  );

  applyChrome();
}

function readFilter(): JobFilter {
  const value = vscode.workspace.getConfiguration("nervi").get<string>("filter", "all");
  return FILTERS.includes(value as JobFilter) ? (value as JobFilter) : "all";
}
