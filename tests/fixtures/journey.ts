import { spawn } from "node:child_process";
import { once } from "node:events";
import { randomUUID } from "node:crypto";
import { serve } from "./server.ts";
import { packages } from "./portable.ts";
const name = "mg-journey-" + randomUUID();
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
      phase === "audio" ? "audio_archives" : "journey",
      "--",
      "--ignored",
      "--nocapture",
    ],
    {
      stdio: "inherit",
      env: {
        ...process.env,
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
