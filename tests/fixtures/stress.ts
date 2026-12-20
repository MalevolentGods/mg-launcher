import { randomUUID } from "node:crypto";
import { mkdirSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spawn } from "node:child_process";
import { once } from "node:events";
import assert from "node:assert/strict";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";

const { server, state } = await serve(1432, packages());
try {
  for (let cycle = 1; cycle <= 3; cycle++) {
    const id = randomUUID(),
      dir = join(tmpdir(), "mg-regression-" + id);
    mkdirSync(dir, { mode: 0o700 });
    try {
      for (const [phase, version] of [
        ["install", 1],
        ["interrupted", 2],
        ["retry", 2],
        ["upgrade", 3],
      ] as const) {
        Object.assign(state, {
          version,
          interrupt: phase === "interrupted",
          slow: true,
          chunkDelay: 8,
          maxInflight: 0,
          requests: 0,
        });
        const child = spawn(
          "cargo",
          [
            "test",
            "--manifest-path",
            "src-tauri/Cargo.toml",
            "--locked",
            "--features",
            "fixtures",
            "--lib",
            "commands::lifecycle::regression_cycle",
            "--",
            "--ignored",
            "--exact",
            "--nocapture",
          ],
          {
            env: {
              ...process.env,
              MG_REGRESSION_ID: id,
              MG_PHASE: phase,
              MG_TEST_PROBE: "1",
            },
            stdio: ["ignore", "pipe", "inherit"],
          },
        );
        let output = "";
        child.stdout.on("data", (chunk) => {
          output += chunk;
          process.stdout.write(chunk);
        });
        const [status] = await once(child, "close");
        assert.equal(status, 0, phase);
        assert.ok(
          output.includes("REGRESSION verified " + phase),
          "test did not run",
        );
        assert.equal(state.inflight, 0);
        if (phase !== "interrupted")
          assert.equal(
            state.maxInflight,
            2,
            "expected two overlapping transfers",
          );
        else assert.ok(state.requests > 0);
        console.log(
          "Cycle",
          cycle,
          phase,
          "asset requests",
          state.requests,
          "peak concurrency",
          state.maxInflight,
        );
      }
    } finally {
      rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
    }
  }
} finally {
  server.closeAllConnections();
  server.close();
}
