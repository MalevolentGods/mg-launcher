import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import {
  mkdtempSync,
  realpathSync,
  readdirSync,
  rmSync,
  writeFileSync,
  unlinkSync,
} from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { panel } from "./panel.ts";
import { story } from "./observations.ts";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";

// Facilitator controls only. The participant uses the ordinary fixture desktop.
export function facilitator(dir: string, state: { version: number }) {
  const control = sessionControls(state);
  return (command: string) => {
    const entries = readdirSync(dir, { withFileTypes: true }).filter(
      (e) => e.isDirectory() && /^mg-launcher-[0-9a-f-]{36}$/.test(e.name),
    );
    if (entries.length !== 1) return "Waiting for one fixture session";
    const root = join(dir, entries[0].name);
    assert.equal(realpathSync(root), root);
    return control(root, command);
  };
}

export function sessionControls(state: { version: number }) {
  let phase = "install";
  return (root: string, command: string) => {
    const busy = join(root, "fixture-gain.busy");
    if (command === "hold" && phase === "install") {
      const db = new DatabaseSync(join(root, "library.db"), { readOnly: true });
      try {
        if (
          !db
            .prepare(
              "SELECT 1 FROM installations WHERE product='fixture-gain' AND version='1.0.0' AND health='ready'",
            )
            .get()
        )
          return phase;
      } finally {
        db.close();
      }
      writeFileSync(busy, "host", { flag: "wx" });
      state.version = 2;
      phase = "held";
    } else if (command === "clear" && phase === "held") {
      unlinkSync(busy);
      phase = "released";
    }
    return phase;
  };
}
if (import.meta.main) {
  const { server, state } = await serve(1432, packages());
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "mg-participant-")));
  const control = facilitator(dir, state);
  let controls: Awaited<ReturnType<typeof panel>> | undefined;
  try {
    const exe =
      process.platform === "win32"
        ? "MG Launcher Fixtures.exe"
        : "MG Launcher Fixtures.app/Contents/MacOS/mg-launcher";
    let finish!: (status: number | null) => void;
    const finished = new Promise<number | null>((resolve) => {
      finish = resolve;
    });
    const cancel = () => finish(0);
    process.once("SIGINT", cancel);
    controls = await panel(
      story,
      false,
      () => {
        process.off("SIGINT", cancel);
        const app = spawn(join("artifacts", "desktop", exe), [], {
          stdio: ["ignore", "inherit", "inherit"],
          env: {
            ...process.env,
            MG_SMOKE_SESSION: "1",
            TMPDIR: dir,
            TMP: dir,
            TEMP: dir,
          },
        });
        once(app, "close").then(
          ([status]) => finish(status),
          () => finish(1),
        );
      },
      control,
    );
    console.log(
      "Facilitator only. Open this local address privately:",
      controls.url,
    );
    console.log(
      "Save observations before quitting the launcher. Press Ctrl+C to cancel before starting.",
    );
    const browser =
      process.platform === "win32"
        ? spawn("rundll32.exe", ["url.dll,FileProtocolHandler", controls.url])
        : spawn("/usr/bin/open", [controls.url]);
    browser.on("error", () =>
      console.log("Open the printed address manually."),
    );
    assert.equal(await finished, 0);
  } finally {
    controls?.close();
    server.closeAllConnections();
    server.close();
    rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
  }
}
