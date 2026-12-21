import { spawnSync } from "node:child_process";
import {
  mkdirSync,
  writeFileSync,
  readFileSync,
  openSync,
  closeSync,
  rmSync,
} from "node:fs";
import { join } from "node:path";
import assert from "node:assert/strict";
import { warmMemory, warmStages } from "./measurements.ts";
import { screens } from "./gallery.ts";
const args = process.argv.slice(2);
const mode = args[0] ?? "full";
assert.ok(
  args.length <= 1 && ["full", "core", "desktop"].includes(mode),
  "Use full, core or desktop",
);
const npm = process.env.npm_execpath;
assert.ok(npm, "Run via npm run test:regression");
const os = process.platform;
assert.ok(
  (os === "darwin" && process.arch === "arm64") ||
    (os === "win32" && process.arch === "x64"),
);
const root = join("artifacts", "regression", os);
mkdirSync(root, { recursive: true });
const lock = join(root, "running");
mkdirSync(lock);
type Stage = { name: string; passed: boolean; ms: number; log: string };
const stages: Stage[] = [];
const report = {
  os,
  arch: process.arch,
  mode,
  started: new Date().toISOString(),
  fixturesOnly: true,
  pairId: process.env.MG_FIXTURE_PAIR,
  releaseQualified: false,
  passed: false,
  stages,
  soak: [] as {
    cycle: number;
    residentBytes: number;
    diskBytes: number;
    peakDiskBytes: number;
    ms: number;
  }[],
  populatedMs: undefined as ReturnType<typeof warmStages> | undefined,
  startupMs: undefined as ReturnType<typeof warmStages> | undefined,
  metrics: {} as Record<string, number>,
};
const save = () =>
  writeFileSync(
    join(root, mode + ".json"),
    JSON.stringify(report, null, 2) + "\n",
  );
function run(
  name: string,
  command: string,
  params: string[],
  check?: (log: string) => void,
) {
  const log = mode + "-" + name + ".log";
  const path = join(root, log);
  const fd = openSync(path, "w");
  const start = Date.now();
  const stage = { name, log, passed: false, ms: 0 };
  stages.push(stage);
  console.log("Starting", name);
  try {
    const result = spawnSync(command, params, {
      stdio: ["ignore", fd, fd],
      env: {
        ...process.env,
        CARGO_NET_OFFLINE: "true",
        npm_config_offline: "true",
      },
    });
    if (result.error) throw result.error;
    assert.equal(result.status, 0, name + " failed. See " + path);
    check?.(readFileSync(path, "utf8"));
    stage.passed = true;
  } finally {
    closeSync(fd);
    stage.ms = Date.now() - start;
    save();
    if (!stage.passed) console.error(readFileSync(path, "utf8").slice(-1800));
  }
  console.log("Passed", name, stage.ms, "ms");
}
function script(name: string, check?: (log: string) => void) {
  run(name.replaceAll(":", "-"), process.execPath, [npm!, "run", name], check);
}
try {
  save();
  if (mode !== "desktop") {
    script("check");
    script("test");
    script("test:integration");
    run("workspace", "cargo", [
      "test",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--workspace",
    ]);
    script("test:distribution", (log) =>
      assert.match(log, /repeat publication of 8 eligible fixture releases/),
    );
    script("test:stress", (log) => {
      const peaks = [
        ...log.matchAll(
          /Cycle \d+ (?:install|retry|upgrade) asset requests \d+ peak concurrency (\d+)/g,
        ),
      ];
      assert.equal(peaks.length, 9);
      report.metrics.concurrentTransfers = Math.max(
        ...peaks.map((m) => Number(m[1])),
      );
      report.metrics.verifiedProductOperations = peaks.length * 3;
    });
    script("test:soak", (log) => {
      assert.match(log, /SOAK verified cleanup/);
      report.soak = [
        ...log.matchAll(/^SOAK (\d+) (\d+) (\d+) (\d+) (\d+)/gm),
      ].map((m) => {
        const [cycle, residentBytes, diskBytes, peakDiskBytes, ms] = m
          .slice(1)
          .map(Number);
        return { cycle, residentBytes, diskBytes, peakDiskBytes, ms };
      });
      assert.deepEqual(
        report.soak.map((s) => s.cycle),
        [1, 4, 8, 12, 16, 20, 24],
      );
      report.metrics.soakCycles = 24;
      report.metrics.soakPeakResidentBytes = Math.max(
        ...report.soak.map((s) => s.residentBytes),
      );
      report.metrics.soakPeakDiskBytes = report.soak.at(-1)!.peakDiskBytes;
    });
    script("test:journey", (log) => {
      assert.match(
        log,
        /Verified restart and stale uninstall retry after reinstall/,
      );
      for (const id of ["score", "utility", "gain"])
        assert.ok(
          log.includes(
            "Verified clean reinstall and stale removal refusal for fixture-" +
              id,
          ),
          "Missing reinstall evidence for " + id,
        );
      assert.match(log, /Passed rollback in disposable profile/);
      assert.match(log, /Validated resume after process restart/);
      assert.match(log, /Populated library and retained archives unchanged/);
    });
    script("test:profile", (log) => {
      const p95 = log.match(/serialization ms .*p95 (\d+)/);
      assert.ok(p95);
      report.metrics.cacheP95ms = Number(p95[1]);
    });
    script("audit:fixtures");
    run(
      "package",
      process.execPath,
      ["tests/fixtures/package-check.ts"],
      (log) => assert.match(log, /Verified local fixture archive/),
    );
  }
  if (mode !== "core") {
    script("test:review", (log) => {
      assert.match(log, /Desktop PASS review-small/);
      assert.match(log, /Desktop PASS review\s/);
      for (const dir of ["review", "review-small"]) {
        for (const screen of screens) {
          const png: Buffer = readFileSync(
            join("artifacts", "review", os, dir, screen + ".png"),
          );
          assert.equal(png.subarray(1, 4).toString(), "PNG");
          assert.equal(png.readUInt32BE(16), dir === "review" ? 1152 : 800);
          assert.equal(png.readUInt32BE(20), dir === "review" ? 768 : 560);
        }
      }
      report.metrics.screenshots = screens.length * 2;
    });
    run(
      "warm",
      process.execPath,
      ["tests/fixtures/large.ts", "--desktop", "--warm-only"],
      (log) => {
        const result = log.match(/Warm launches in ms (\[.*\]) p95 (\d+)/);
        assert.ok(result);
        assert.equal(JSON.parse(result[1]).length, 20);
        report.startupMs = warmStages(log);
        report.metrics.warmPeakBytes = warmMemory(log);
        report.metrics.desktopP95ms = Number(result[2]);
      },
    );
    run(
      "populated",
      process.execPath,
      ["tests/fixtures/large.ts", "--desktop", "--warm-only", "--populated"],
      (log) => {
        const result = log.match(/Populated launches in ms (\[.*\]) p95 (\d+)/);
        assert.ok(result);
        assert.equal(JSON.parse(result[1]).length, 20);
        report.populatedMs = warmStages(log);
        report.metrics.populatedP95ms = Number(result[2]);
        report.metrics.populatedPeakBytes = warmMemory(log, "populated");
      },
    );
  }
  report.passed = true;
  console.log("Fixture regression passed", os, mode, report.metrics);
} finally {
  try {
    save();
    if (mode === "full") {
      const history = join(root, "history");
      mkdirSync(history, { recursive: true });
      writeFileSync(
        join(history, report.started.replaceAll(":", "-") + ".json"),
        JSON.stringify(report, null, 2) + "\n",
      );
    }
  } finally {
    rmSync(lock, { recursive: true, force: true });
  }
}
