import { test } from "node:test";
import { execFileSync } from "node:child_process";
test("rejects bad launcher signatures, wrong versions and malformed platforms, then rehearses an explicit update", () => {
  execFileSync(process.execPath, ["tests/fixtures/updater.ts"]);
  execFileSync("cargo", [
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
  ]);
});
