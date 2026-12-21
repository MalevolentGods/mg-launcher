import { spawn } from "node:child_process";
import { once } from "node:events";
import assert from "node:assert/strict";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";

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
      env: { ...process.env, RUST_MIN_STACK: "8388608", MG_TEST_PROBE: "1" },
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
  assert(state.requests >= 24);
} finally {
  server.closeAllConnections();
  server.close();
}
