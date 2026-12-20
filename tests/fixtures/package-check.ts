// Local rehearsal only. ZIP entries and extraction targets come from this fixed list.
import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  writeFileSync,
  readFileSync,
  rmSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";
import { zipSync, unzipSync, type Zippable } from "fflate";
import assert from "node:assert/strict";
import { sha } from "./catalog.ts";
const win = process.platform === "win32";
const name = "MG Launcher Fixtures" + (win ? ".exe" : ".app");
const exe = win ? name : name + "/Contents/MacOS/mg-launcher";
const paths = win
  ? [exe]
  : [
      exe,
      ...[
        "Info.plist",
        "Resources/icon.icns",
        "_CodeSignature/CodeResources",
      ].map((p) => name + "/Contents/" + p),
    ];
const report = JSON.parse(
  readFileSync(
    "artifacts/story/release-boundary-" + process.platform + ".json",
    "utf8",
  ),
);
assert.equal(report.platform, process.platform);
assert.equal(report.arch, process.arch);
assert.equal(report.releaseQualified, false);
const files: Zippable = {};
for (const path of paths) {
  const bytes = readFileSync(join("artifacts/desktop", path));
  if (path === exe) assert.equal(sha(bytes), report.fixture);
  files[path] = [
    bytes,
    { os: 3, attrs: (path === exe ? 0o100755 : 0o100644) << 16 },
  ];
}
const dest = join("artifacts", "regression", process.platform);
mkdirSync(dest, { recursive: true });
const archive = join(dest, "launcher-fixture.zip");
const packed = zipSync(files, { level: 1 });
writeFileSync(archive, packed);
const digest = sha(Buffer.from(packed));
const stored = readFileSync(archive);
assert.equal(sha(stored), digest);
const content = unzipSync(stored);
assert.deepEqual(Object.keys(content).sort(), paths.slice().sort());
const dir = mkdtempSync(join(tmpdir(), "mg-rehearsal-"));
try {
  for (const path of paths) {
    const target = join(dir, path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, content[path], {
      mode: path === exe ? 0o755 : 0o644,
    });
    assert.equal(
      sha(readFileSync(target)),
      sha(readFileSync(join("artifacts/desktop", path))),
    );
  }
  if (!win)
    execFileSync("/usr/bin/codesign", [
      "--verify",
      "--strict",
      join(dir, name),
    ]);
  console.log("Verified local fixture archive", digest, report.fixtureSigning);
} finally {
  rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
}
