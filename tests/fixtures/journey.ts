import { spawn } from "node:child_process";
import { once } from "node:events";
import { randomUUID } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";
// The Rust phases create sibling profiles and reopen them across processes.
const scratch = mkdtempSync(join(tmpdir(), "mg-lifecycle-"));
process.once("exit", () => {
  rmSync(scratch, { recursive: true, force: true, maxRetries: 5 });
});
let name = "mg-journey-" + randomUUID();
async function run(phase: string) {
  const proc = spawn(
    "cargo",
    [
      "test",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--locked",
      "--features",
      "fixtures",
      "--lib",
      extended
        ? "lifecycle::lifecycle"
        : phase === "audio"
          ? "audio_archives"
          : phase === "cache"
            ? "catalog_snapshot_from_signed_cache"
            : "journey",
      "--",
      "--ignored",
      "--nocapture",
    ],
    {
      stdio: "inherit",
      env: {
        ...process.env,
        // The debug lifecycle test holds many async command futures.
        RUST_MIN_STACK: "8388608",
        TMPDIR: scratch,
        TMP: scratch,
        TEMP: scratch,
        MG_TEST_PROBE: "1",
        MG_JOURNEY: ["override", "corrupt"].includes(phase)
          ? "mg-journey-" + randomUUID()
          : name,
        MG_PHASE: phase,
      },
    },
  );
  if ((await once(proc, "exit"))[0] !== 0)
    throw Error("Journey failed during " + phase);
}
let extended = false;
await run("cache");
await run("start");
const { server, state } = await serve(1432, packages());
try {
  await run("install");
  await run("override");
  state.corrupt = true;
  await run("corrupt");
} finally {
  server.close();
}
await run("offline");
await run("independent");
await run("audio");

extended = true;
name = "mg-journey-" + randomUUID();
const service = await serve(1432, packages());
try {
  await run("remove-gain");
  await run("recover-gain");
  name = "mg-journey-" + randomUUID();
  await run("maintenance");
  name = "mg-journey-" + randomUUID();
  await run("remove-start");
  await run("remove-interrupt");
  await run("remove-blocked");
  await run("remove-retry");
  await run("remove-reopen");
  name = "mg-journey-" + randomUUID();
  await run("parts");
  service.state.version = 2;
  await run("two");
  service.state.version = 3;
  // Repeat the publisher checks over actual anonymous HTTP, including
  // assets advertised by earlier versions of the same source.
  const before = service.state.requests;
  const check = spawn(
    "cargo",
    [
      "test",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--locked",
      "-p",
      "publisher",
      "--features",
      "loopback",
      "--test",
      "reconcile",
      "anonymous_recheck",
      "--",
      "--ignored",
      "--exact",
    ],
    { stdio: "inherit" },
  );
  if ((await once(check, "exit"))[0] !== 0 || service.state.requests - before !== 18)
    throw Error("Missing anonymous publisher asset checks");
  await run("three");
  service.state.offline = true;
  await run("rollback");
  service.state.offline = false;
  service.state.withdraw = true;
  await run("damage");
  service.state.offline = true;
  await run("interrupt");
  await run("rescue");
  await run("settled");
  service.state.offline = false;
  await run("cleanup");
  service.state.withdraw = false;
  service.state.version = 1;
  service.state.slow = true;
  name = "mg-journey-" + randomUUID();
  await run("pause");
  service.state.slow = false;
  await run("resume");
  if (!service.state.ranges) throw Error("No Range request on resume");
  console.log("Validated resume after process restart");
  name = "mg-journey-" + randomUUID();
  await run("opt");
  const count = service.state.requests;
  service.state.version = 2;
  await run("approve");
  await run("decline");
  if (count !== service.state.requests) throw Error("Unapproved transfer");
  service.state.corruptLauncher = true;
  await run("reject-launcher");
  service.state.corruptLauncher = false;
  if (service.state.launcherDownloads !== 1)
    throw Error("Tauri did not request the tampered package");
  await run("interrupt-launcher");
  await run("manual");
  await run("reopen-library");
  if (Number(service.state.launcherDownloads) !== 3)
    throw Error("Unexpected package download count");
  console.log(
    "Approval wait, decline, no automatic retry and manual update passed",
  );
} finally {
  service.server.close();
}
