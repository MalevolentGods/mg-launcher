import { gallery } from "./gallery.ts";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { randomUUID } from "node:crypto";
import {
  mkdirSync,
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
const { server, state } = await serve(1433, packages());
const updater = await serve(1432).catch((error) => {
  server.close();
  throw error;
});
state.slow = true;
try {
  for (const phase of ["review-small", "review"]) {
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
          timeout: 100000,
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
      assert.deepEqual(names, [
        "discover",
        "library",
        "components",
        "install",
        "settings",
        "update",
        "downloads",
      ]);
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
gallery();
