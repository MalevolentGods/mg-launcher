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
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createInterface } from "node:readline";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";

// Facilitator controls only. The participant uses the ordinary fixture desktop.
export function facilitator(dir: string, state: { version: number }) {
  let phase = "install";
  return (command: string) => {
    const entries = readdirSync(dir, { withFileTypes: true }).filter(
      (e) => e.isDirectory() && /^mg-launcher-[0-9a-f-]{36}$/.test(e.name),
    );
    if (entries.length !== 1) return "Waiting for one fixture session";
    const root = join(dir, entries[0].name);
    assert.equal(realpathSync(root), root);
    const busy = join(root, "fixture-gain.busy");
    if (command === "hold" && phase === "install") {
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
  const input = createInterface({ input: process.stdin });
  try {
    const exe =
      process.platform === "win32"
        ? "MG Launcher Fixtures.exe"
        : "MG Launcher Fixtures.app/Contents/MacOS/mg-launcher";
    const app = spawn(join("artifacts", "desktop", exe), [], {
      stdio: ["ignore", "inherit", "inherit"],
      env: { ...process.env, TMPDIR: dir, TMP: dir, TEMP: dir },
    });
    const control = facilitator(dir, state);
    console.log(
      "Facilitator only. Enter hold after Gain installs, clear after recording answers. Quit the app to finish.",
    );
    input.on("line", (line) => {
      try {
        console.log(control(line.trim()));
      } catch {
        console.error(
          "Fixture control failed. Close the app and repeat with a fresh profile.",
        );
      }
    });
    const [status] = await once(app, "close");
    assert.equal(status, 0);
  } finally {
    input.close();
    server.closeAllConnections();
    server.close();
    rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
  }
}
