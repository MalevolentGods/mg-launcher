import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { readFileSync, readdirSync, mkdirSync, writeFileSync } from "node:fs";
import { sha, vectors } from "./catalog.ts";
const win = process.platform === "win32";
const ext = win ? ".exe" : "";
const app = "artifacts/desktop/MG Launcher Fixtures";
const fixture = readFileSync(
  app + (win ? ext : ".app/Contents/MacOS/mg-launcher"),
);
const shell = readFileSync("src-tauri/target/release/mg-launcher" + ext);
const helperPath = "src-tauri/target/release/vst3-helper" + ext;
const helper = readFileSync(helperPath);
const config = JSON.parse(
  readFileSync("src-tauri/tauri.fixtures.conf.json", "utf8"),
);
const { catalogKey, root } = vectors();
const controls = [
  "MG_DESKTOP_TEST_ID",
  "MG_DESKTOP_PHASE",
  "MGTEST PASS",
  "MGSHOT ",
  "MGSTART ",
  "window.mgCaptured=true",
  "MG_PHASE",
];
const markers = [
  config.identifier,
  catalogKey,
  "fixture_launcher",
  "127.0.0.1:1432",
];
const blocked = [
  ...controls,
  ...markers,
  config.plugins.updater.pubkey,
  Buffer.from(config.plugins.updater.pubkey, "base64")
    .toString()
    .split("\n")[1],
  ...root.products.flatMap((p) => [p.id, ...p.keys.map((k) => k.publicKey)]),
  "4oqJcHUzMr1y/vQT5rCy7xtKrdp6osFB8jNxKmh2s1E=",
  "1O7Bhp+xuKToF1Fq1akxVXy1aAXD6xbo86gD1kffeGk=",
];
function exclude(bytes: Buffer, values: string[]) {
  for (const value of values)
    assert.ok(
      !bytes.includes(value) && !bytes.includes(Buffer.from(value, "utf16le")),
      "found isolated marker " + value,
    );
}
for (const marker of markers)
  assert.ok(fixture.includes(marker), "missing positive control " + marker);
exclude(fixture, controls);
for (const bytes of [shell, helper]) exclude(bytes, blocked);
for (const file of readdirSync("dist/assets").filter((f) => f.endsWith(".js")))
  exclude(readFileSync("dist/assets/" + file), blocked);
assert.throws(
  () => exclude(Buffer.from(controls[0], "utf16le"), blocked),
  /isolated marker/,
);
if (win) {
  const signatures = execFileSync(
    "powershell.exe",
    [
      "-NoProfile",
      "-NonInteractive",
      "-Command",
      "Get-AuthenticodeSignature -FilePath 'artifacts/desktop/MG Launcher Fixtures.exe','src-tauri/target/release/mg-launcher.exe','src-tauri/target/release/vst3-helper.exe' | ForEach-Object { $_.Status.ToString() }",
    ],
    { encoding: "utf8", timeout: 15000 },
  );
  assert.deepEqual(signatures.trim().split(/\s+/), [
    "NotSigned",
    "NotSigned",
    "NotSigned",
  ]);
} else {
  for (const [path, identifier] of [
    [app + ".app", config.identifier],
    ["src-tauri/target/release/mg-launcher", "mg_launcher"],
    [helperPath, "vst3_helper"],
  ]) {
    execFileSync("/usr/bin/codesign", ["--verify", "--strict", path]);
    const signature = spawnSync("/usr/bin/codesign", ["-dv", path], {
      encoding: "utf8",
    });
    assert.equal(signature.status, 0);
    const lines = signature.stderr.split("\n");
    assert.ok(
      lines.includes("Signature=adhoc") &&
        lines.includes("Identifier=" + identifier),
    );
  }
}
const disabled = spawnSync(helperPath, [], { encoding: "utf8", timeout: 5000 });
assert.equal(disabled.status, 1);
assert.equal(
  disabled.stderr.trim(),
  "This development build has no enabled actions.",
);
mkdirSync("artifacts/story", { recursive: true });
const report = {
  platform: process.platform,
  arch: process.arch,
  fixture: sha(fixture),
  shell: sha(shell),
  disabledHelper: sha(helper),
  fixtureSigning: win ? "unsigned" : "ad hoc",
  releaseQualified: false,
};
writeFileSync(
  "artifacts/story/release-boundary-" + process.platform + ".json",
  JSON.stringify(report, null, 2) + "\n",
);
console.log("Development boundary checks passed", report);
