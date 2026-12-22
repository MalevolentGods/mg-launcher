import { before, test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";

// Desktop::open needs the portable manifest as well as the updater payloads.
let probeOutput: string;
before(() => {
  probeOutput = execFileSync(process.execPath, ["tests/fixtures/portable.ts"], {
    encoding: "utf8",
  });
});

test("portable roots, compatibility, failed downloads, tampered packages, launch and persistence", () => {
  const r = spawnSync(
    "cargo",
    [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "manager",
      "--test",
      "portable",
      "--features",
      "fixtures",
    ],
    { encoding: "utf8" },
  );
  assert.equal(r.status, 0, r.stdout + r.stderr);
});
test("independent game and utility probes in three versions", () => {
  for (const v of [1, 2, 3])
    for (const [name, state] of [
      ["Score", 2],
      ["Utility", 0],
    ])
      assert.ok(probeOutput.includes(name + " " + v + ".0.0 " + state));
});

test("rejects bad launcher signatures, wrong versions and malformed platforms, then rehearses an explicit update", () => {
  const log = execFileSync(
    "cargo",
    [
      "test",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--locked",
      "--features",
      "fixtures",
      "--lib",
      "updater",
      "--",
      "--ignored",
    ],
    { encoding: "utf8" },
  );
  for (const name of [
    "updater_refuses_active_workers_and_refresh",
    "invalid_updater_inputs",
    "updater_rehearsal",
  ]) {
    if (!log.includes(name + " ... ok"))
      throw Error("Missing updater case " + name);
  }
});
