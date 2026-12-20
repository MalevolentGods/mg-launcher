import { test } from "node:test";
import { execFileSync } from "node:child_process";
test("rejects bad launcher signatures, wrong versions and malformed platforms, then rehearses an explicit update", () => {
  execFileSync(process.execPath, ["tests/fixtures/updater.ts"]);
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
