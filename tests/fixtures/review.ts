import { gallery, screens } from "./gallery.ts";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { randomUUID } from "node:crypto";
import {
  mkdirSync,
  realpathSync,
  renameSync,
  copyFileSync,
  readFileSync,
  writeFileSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import assert from "node:assert/strict";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";
const mac = process.platform === "darwin";
execFileSync(
  "cargo",
  [
    "build",
    "--locked",
    "--manifest-path",
    "src-tauri/Cargo.toml",
    "--features",
    "desktop-test,custom-protocol",
  ],
  {
    stdio: "inherit",
    env: {
      ...process.env,
      TAURI_CONFIG: readFileSync("src-tauri/tauri.fixtures.conf.json", "utf8"),
    },
  },
);
const files = packages();
const heldBytes = 256 * 1024;
const target = mac ? "darwin-aarch64" : "windows-x86_64";
const score = files[`fixture-score-1-portable-${target}.zip`];
const { server, state } = await serve(1433, files);
const updater = await serve(1432).catch((error) => {
  server.close();
  throw error;
});

try {
  for (const phase of ["review-small", "review"]) {
    Object.assign(state, {
      slow: true,
      chunkDelay: 50,
      holdAtBytes: heldBytes,
      version: 1,
      corrupt: false,
      corruptUtility: false,
      offline: false,
    });
    const id = randomUUID(),
      dir = join(tmpdir(), "mg-desktop-" + id);
    const dest = join("artifacts", "review", process.platform, phase);
    mkdirSync(dest, { recursive: true });
    mkdirSync(dir, { mode: 0o700 });
    try {
      copyFileSync(
        "artifacts/fixtures/manifest.json",
        join(dir, "manifest.json"),
      );
      const child = spawn(
        "src-tauri/target/debug/mg-launcher" + (mac ? "" : ".exe"),
        [],
        {
          env: {
            ...process.env,
            MG_DESKTOP_PHASE: phase,
            MG_DESKTOP_TEST_ID: id,
          },
          stdio: ["ignore", "pipe", "inherit"],
          timeout: 360000,
        },
      );
      let buffer = "";
      const names: string[] = [];
      child.stdout.setEncoding("utf8");
      child.stdout.on("data", (chunk) => {
        buffer += chunk;
        while (buffer.includes("\n")) {
          const i = buffer.indexOf("\n"),
            line = buffer.slice(0, i).trim();
          buffer = buffer.slice(i + 1);
          if (!line.startsWith("MGSHOT ")) {
            console.log(line);
            continue;
          }
          const [, name, data] = line.split(" ");
          assert.match(name, /^[a-z]+$/);
          if (name === "downloads") {
            state.holdAtBytes = 0;
            state.slow = false;
            state.corrupt = true;
          }
          if (name === "failed") state.corrupt = false;
          if (name === "locations") state.version = 2;
          if (name === "updates")
            writeFileSync(join(dir, "review-interrupt"), "");
          if (name === "recovery") {
            rmSync(join(dir, "review-interrupt"));
            rmSync(join(dir, "fixture-score.busy"));
          }
          if (name === "history") state.offline = true;
          if (name === "offline") state.offline = false;
          if (name === "updated") {
            state.version = 3;
            state.corruptUtility = true;
          }
          if (name === "partial") state.corruptUtility = false;
          if (name === "uninstall") {
            // Move only the disposable fixture binary. The repair must replace it.
            const path = join(
              realpathSync(dir),
              "Library",
              mac ? "Score.app/Contents/MacOS/Score" : "Score-bin/Score.exe",
            );
            assert.equal(realpathSync(path), path);
            renameSync(path, join(dir, "missing-score"));
          }
          const png = join(dest, name + ".png");
          const bytes = Buffer.from(data, "base64");
          if (mac) {
            const tiff = join(dir, name + ".tiff");
            writeFileSync(tiff, bytes);
            execFileSync("/usr/bin/sips", [
              "-s",
              "format",
              "png",
              tiff,
              "--out",
              png,
            ]);
          } else writeFileSync(png, bytes);
          names.push(name);
          console.log(phase, name, bytes.length);
        }
      });
      const [status] = await once(child, "close");
      assert.equal(status, 0);
      assert.deepEqual(names, screens);
    } finally {
      rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
    }
  }
  assert.equal(updater.state.launcherDownloads, 0);
  assert.equal(updater.state.launcherChecks, 2);
} finally {
  updater.server.closeAllConnections();
  updater.server.close();
  server.closeAllConnections();
  server.close();
}
// The native progress control can paint stale pixels despite a correct DOM value.
execFileSync(
  "cargo",
  [
    "run",
    "--offline",
    "--locked",
    "--release",
    "--manifest-path",
    "src-tauri/Cargo.toml",
    "-p",
    "catalog",
    "--example",
    "review_progress",
    "--",
    String(heldBytes / score.data!.length),
    ...["review-small", "review"].flatMap((size) =>
      ["active.png", "downloads.png"].map((name) =>
        join("artifacts", "review", process.platform, size, name),
      ),
    ),
  ],
  { stdio: "inherit" },
);
gallery();
