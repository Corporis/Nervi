import { defineConfig } from "@rslib/core";
import extension from "./rslib.extension.config.mts";

/**
 * The snapshot bundle (`src/extension/snapshot.ts`): the extension's own
 * views over a sample frame, for `./scripts/nervi.sh --snapshot-vscode`.
 * Built beside the extension, never packaged (`.vscodeignore`).
 */
export default defineConfig({
  ...extension,
  lib: extension.lib.map((lib) => ({
    ...lib,
    source: { ...lib.source, entry: { snapshot: "./src/extension/snapshot.ts" } },
    output: {
      ...lib.output,
      distPath: { root: "out-snapshot" },
      filename: { js: "snapshot.js" },
    },
  })),
});
