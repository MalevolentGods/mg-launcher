import { scaleCatalog } from "../fixtures/scale.ts";
import { mkdtempSync, writeFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
const dir = mkdtempSync(join(tmpdir(), "mg-scale-"));
try {
  const file = join(dir, "catalog.json");
  writeFileSync(file, scaleCatalog());
  execFileSync(
    "cargo",
    [
      "test",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--release",
      "--locked",
      "-p",
      "manager",
      "--test",
      "profile",
      "--",
      "--ignored",
      "--nocapture",
    ],
    { env: { ...process.env, MG_SCALE: file }, stdio: "inherit" },
  );
} finally {
  rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
}
