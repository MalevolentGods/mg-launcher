import { spawn } from "node:child_process";
import { once } from "node:events";
import assert from "node:assert/strict";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";

import { mkdirSync, writeFileSync } from "node:fs";

const cycles = process.argv.includes("--long") ? 120 : 24;
const { server, state } = await serve(1432, packages());
state.version = 2;
try {
  const child = spawn(
    "cargo",
    [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--features",
      "fixtures",
      "--lib",
      "commands::lifecycle::repeated_lifecycle",
      "--",
      "--ignored",
      "--exact",
      "--nocapture",
    ],
    {
      env: {
        ...process.env,
        RUST_MIN_STACK: "8388608",
        MG_TEST_PROBE: "1",
        MG_SOAK_CYCLES: String(cycles),
      },
      stdio: ["ignore", "pipe", "inherit"],
    },
  );
  let output = "";
  child.stdout.on("data", (chunk) => {
    output += chunk;
    process.stdout.write(chunk);
  });
  const [code] = await once(child, "close");
  assert.equal(code, 0);
  assert.match(output, /SOAK verified cleanup/);
  assert.equal(state.inflight, 0);
  assert(state.requests >= cycles);
  const samples = [
    ...output.matchAll(/^SOAK (\d+) (\d+) (\d+) (\d+) (\d+) (\d+) (\d+)\r?$/gm),
  ].map((match) => {
    const [
      cycle,
      residentBytes,
      diskBytes,
      peakDiskBytes,
      elapsedMs,
      databaseBytes,
      sidecarBytes,
    ] = match.slice(1).map(Number);
    assert(databaseBytes > 0 && diskBytes >= databaseBytes + sidecarBytes);
    return {
      cycle,
      residentBytes,
      diskBytes,
      peakDiskBytes,
      elapsedMs,
      databaseBytes,
      sidecarBytes,
    };
  });
  assert.deepEqual(
    samples.map((s) => s.cycle),
    [1, ...Array.from({ length: cycles / 4 }, (_, i) => 4 * (i + 1))],
  );
  const dir = "artifacts/regression/" + process.platform;
  mkdirSync(dir, { recursive: true });
  writeFileSync(
    dir + "/soak-" + cycles + ".json",
    JSON.stringify(
      {
        completed: new Date(),
        platform: process.platform,
        cycles,
        operations: cycles * 5,
        samples,
      },
      null,
      2,
    ),
  );
} finally {
  server.closeAllConnections();
  server.close();
}
