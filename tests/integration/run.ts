import { readdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
const files = readdirSync("tests/integration")
  .filter((f) => f.endsWith(".test.ts"))
  .map((f) => "tests/integration/" + f);
if (!files.length) throw Error("No integration tests");
const result = spawnSync(process.execPath, ["--test", ...files], {
  stdio: "inherit",
});
process.exitCode = result.status ?? 1;
