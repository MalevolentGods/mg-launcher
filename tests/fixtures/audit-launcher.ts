import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync } from "node:fs";
import { blocked, exclude } from "./isolation.ts";
import { sha } from "./catalog.ts";

const config = JSON.parse(
  readFileSync("src-tauri/tauri.preview.conf.json", "utf8"),
);
const win = process.platform === "win32";
const path =
  process.argv[2] ??
  (win
    ? "src-tauri/target/release/mg-launcher.exe"
    : "src-tauri/target/release/bundle/macos/MG Launcher Preview.app/Contents/MacOS/mg-launcher");
const binary = readFileSync(path);
const forbidden = [
  ...blocked,
  "mgPreview",
  "MG Launcher · Isolated test profile",
  "MG Launcher · Developer Preview",
  "window.mgPhase",
  "MG Desktop Fixtures",
];
exclude(binary, forbidden);
for (const marker of [
  config.identifier,
  config.plugins.updater.pubkey,
  readFileSync("src-tauri/src/preview.pub", "utf8").trim(),
  "developer-v1",
  "https://malevolentgods.github.io/mg-catalog/launcher-v2.json",
]) {
  assert.ok(binary.includes(marker), "missing live marker " + marker);
}
const scripts = readdirSync("dist/assets")
  .filter((f) => f.endsWith(".js"))
  .map((f) => readFileSync("dist/assets/" + f));
assert.ok(scripts.length);
for (const js of scripts)
  exclude(js, [
    ...forbidden,
    "setDefaultRoot",
    "openLibrary",
    "applyLauncher",
    "Isolated test profile",
  ]);
for (const marker of [
  "catalogSnapshot",
  "enqueue",
  "Downloads",
  "Settings",
  "updateLauncher",
])
  assert.ok(
    scripts.some((js) => js.includes(marker)),
    "missing live UI " + marker,
  );
// Short versions can be compiled into instructions instead of string data.
// Read the actual updater version before any window or library is opened.
assert.equal(
  execFileSync(path, ["--version"], { encoding: "utf8", timeout: 15000 }).trim(),
  process.argv[3] ?? config.version,
);
console.log("Launcher audit passed", sha(binary));
