import { spawnSync } from "node:child_process";
import { statfsSync } from "node:fs";
import { tmpdir } from "node:os";
const { bavail, bsize } = statfsSync(tmpdir());
if (bavail * bsize < 6 * 2 ** 30) throw Error("Need 6 GiB of temporary space");
if (process.argv.includes("--desktop")) {
  if (bavail * bsize < 10 * 2 ** 30)
    throw Error("Need 10 GiB of temporary space");
  const { desktopTransfers } = await import("./desktop-transfer.ts");
  await desktopTransfers();
} else {
  const result = spawnSync(
    "cargo",
    [
      "test",
      "--release",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--locked",
      "-p",
      "publisher",
      "--test",
      "reconcile",
      "multipart",
      "--",
      "--ignored",
      "--nocapture",
    ],
    { stdio: "inherit" },
  );
  process.exitCode = result.status ?? 1;
}
