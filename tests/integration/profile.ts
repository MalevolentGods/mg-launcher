import { scaleCatalog } from "../fixtures/scale.ts";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";
const file = join(mkdtempSync(join(tmpdir(), "mg-scale-")), "catalog.json");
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
