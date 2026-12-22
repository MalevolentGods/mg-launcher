import { execFileSync, spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import {
  copyFileSync,
  createReadStream,
  existsSync,
  mkdirSync,
  readFileSync,
  rmSync,
  statSync,
  truncateSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname, resolve } from "node:path";
import { once } from "node:events";
import { createServer } from "node:http";
import { DatabaseSync } from "node:sqlite";
import { pipeline } from "node:stream/promises";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";
import { unzipSync } from "fflate";
import { envelope, sha, vectors } from "./catalog.ts";
import { serve } from "./server.ts";
import { scenarios, type Scenario } from "./observations.ts";
import { panel } from "./panel.ts";
import { sessionControls } from "./usability.ts";
import { scaleCatalog } from "./scale.ts";
import { packages, target } from "./portable.ts";

const mac = process.platform === "darwin";
const exe = (type: string, name: string) =>
  resolve("src-tauri/target", type, name + (mac ? "" : ".exe"));
const desktop = exe("debug", "mg-launcher");
const gib = 2 ** 30;
const score = "fixture-score-1-portable-" + target + ".zip";
const utility = score.replace("score", "utility");
const files = packages();
type Part = { assetName: string; index: number; bytes: number; sha256: string };
type Build = {
  archiveBytes: number;
  archiveSha256: string;
  parts: Part[];
  rootName: string;
  entry: string;
  target: string;
};
async function digest(path: string, length?: number) {
  const h = createHash("sha256");
  for await (const chunk of createReadStream(
    path,
    length ? { end: length - 1 } : {},
  ))
    h.update(chunk);
  return h.digest("hex");
}

function prepare(dir: string, large: boolean) {
  const { root } = vectors(1, undefined, false, files);
  const listing = root.products[0].releases[0];
  const descriptor = JSON.parse(
    Buffer.from(listing.descriptor.payload, "base64").toString(),
  );
  const builds: Build[] = descriptor.components[0].builds;
  const index = builds.findIndex((b) => b.target === target);
  const archive = join(dir, "score.zip");
  if (large) {
    const { entry, rootName } = builds[index];
    for (const [name, data] of Object.entries(unzipSync(files[score].data))) {
      if (!name.startsWith("payload/")) continue;
      const rel = name.slice(8);
      assert(
        rel.startsWith(rootName + "/") &&
          !rel.includes("..") &&
          !rel.includes("\\"),
      );
      const path = join(dir, rel);
      mkdirSync(dirname(path), { recursive: true });
      writeFileSync(path, data, {
        mode: rel === rootName + "/" + entry ? 0o755 : 0o644,
      });
    }
    const bundle = join(dir, rootName);
    const resource = join(
      bundle,
      mac ? "Contents/Resources" : "",
      "score-levels.dat",
    );
    mkdirSync(dirname(resource), { recursive: true });
    writeFileSync(resource, "MG Launcher local streaming test");
    truncateSync(resource, 2 * gib + 4096);
    if (mac)
      execFileSync("/usr/bin/codesign", [
        "--force",
        "--sign",
        "-",
        "--timestamp=none",
        bundle,
      ]);
    builds[index] = JSON.parse(
      execFileSync(exe("release/examples", "large_score"), [dir], {
        encoding: "utf8",
      }),
    );
    assert(
      builds[index].archiveBytes > 2 * gib && builds[index].parts.length === 3,
    );
    listing.descriptor = envelope(descriptor, "fixture-score");
  } else writeFileSync(archive, files[score].data);
  const build = builds[index];
  const manifest: Record<string, unknown> = {
    [utility]: { archiveSha256: files[utility].archiveSha256 },
  };
  for (const part of build.parts)
    manifest[part.assetName] = { ...part, archiveSha256: build.archiveSha256 };
  writeFileSync(join(dir, "manifest.json"), JSON.stringify(manifest));
  return {
    archive,
    build,
    catalog: Buffer.from(JSON.stringify(envelope(root))),
  };
}
async function exercise(
  id: string,
  phase: string,
  onStep?: (step: string) => Promise<void>,
) {
  const start = performance.now();
  const app = spawn(desktop, [], {
    env: {
      ...process.env,
      MG_DESKTOP_TEST_ID: id,
      MG_DESKTOP_PHASE: phase,
      ...(onStep
        ? {
            MG_SMOKE_SESSION: phase === "walk" ? "gain" : phase,
            MG_TEST_PROBE: "1",
          }
        : {}),
    },
    stdio: ["ignore", "pipe", "inherit"],
    timeout: 480000,
  });
  let output = "";
  let elapsed = 0;
  const steps = ["installed", "waiting"];
  app.stdout.on("data", (b) => {
    output += b.toString();
    if (
      onStep &&
      steps.length &&
      output.includes("Desktop READY " + steps[0])
    ) {
      void onStep(steps.shift()!).catch((error) => {
        console.error(error);
        app.kill();
      });
    }
    const marker = ["warm", "populated"].includes(phase)
      ? "Desktop READY " + phase
      : "Desktop PASS ";
    if (!elapsed && output.includes(marker))
      elapsed = performance.now() - start;
  });
  let rss = 0;
  const timer = mac
    ? setInterval(() => {
        try {
          rss = Math.max(
            rss,
            Number(
              execFileSync("/bin/ps", ["-o", "rss=", "-p", String(app.pid)], {
                encoding: "utf8",
                stdio: ["ignore", "pipe", "ignore"],
              }),
            ) * 1024,
          );
        } catch {
          /* process exited */
        }
      }, 200)
    : undefined;
  const [status, signal] = await once(app, "close");
  clearInterval(timer);
  if (!mac) {
    rss = Number(output.match(/^PeakWorkingSetBytes (\d+)/m)?.[1]);
    assert(Number.isSafeInteger(rss) && rss > 0, "Missing Windows working set");
  }
  console.log(output.trim(), {
    status,
    signal,
    ms: Math.round(performance.now() - start),
    rss,
  });
  assert.equal(status, 0);
  assert(output.includes("Desktop PASS " + phase));
  assert(elapsed > 0);
  return elapsed;
}
export async function exerciseTransfers(large: boolean) {
  const id = randomUUID();
  const dir = join(tmpdir(), "mg-desktop-" + id);
  mkdirSync(dir, { mode: 0o700 });
  const requests: { part: number; offset: number }[] = [];
  const network = large && process.argv.includes("--network");
  let fault = "";
  let corrupt = large;
  let checks = 0;
  try {
    const { archive, build, catalog } = prepare(dir, large);
    console.log({
      bytes: build.archiveBytes,
      sha256: build.archiveSha256,
      parts: build.parts.length,
    });
    let transportMs = 0;
    const server = createServer(async (req, res) => {
      const name = req.url?.slice(1);
      if (name === "catalog-v1.json") {
        checks++;
        res.setHeader("ETag", '"' + sha(catalog) + '"');
        res.end(catalog);
        return;
      }
      if (name === utility) {
        const { data, archiveSha256 } = files[utility];
        res.writeHead(200, {
          "Content-Length": data.length,
          ETag: '"' + archiveSha256 + '"',
        });
        for (
          let offset = 0;
          offset < data.length && !res.destroyed;
          offset += 4096
        ) {
          res.write(data.subarray(offset, offset + 4096));
          await delay(60);
        }
        res.end();
        return;
      }
      const part = build.parts.find((p) => p.assetName === name);
      if (!part) {
        res.writeHead(404).end();
        return;
      }
      const tag = '"' + part.sha256 + '"';
      const range = req.headers.range;
      const offset = range ? Number(/^bytes=(\d+)-$/.exec(range)?.[1]) : 0;
      if (
        !Number.isSafeInteger(offset) ||
        offset >= part.bytes ||
        (range && req.headers["if-range"] !== tag)
      ) {
        res.writeHead(416).end();
        return;
      }
      const startTime = performance.now();
      res.once("close", () => {
        transportMs += performance.now() - startTime;
      });
      requests.push({ part: part.index, offset });
      console.log("GET", part.index, offset);
      if (part.index === 1 && fault === "outage") {
        res.writeHead(503).end();
        return;
      }
      if (part.index === 1 && fault === "throttle") {
        res.writeHead(429, { "Retry-After": "5" }).end();
        return;
      }
      if (range)
        res.setHeader(
          "Content-Range",
          "bytes " + offset + "-" + (part.bytes - 1) + "/" + part.bytes,
        );
      res.writeHead(range ? 206 : 200, {
        "Content-Length": part.bytes - offset,
        ETag: tag,
      });
      let start = part.index * gib + offset;
      if (part.index === 2 && corrupt) {
        corrupt = false;
        res.write(Buffer.from([1]));
        start++;
      }
      if (part.index === 1 && fault === "drop") {
        // Send a short, uneven body while advertising the entire remaining part.
        const burst = 2 ** 20;
        for (let i = 0; i < 12; i++) {
          const chunk = createReadStream(archive, {
            start: start + i * burst,
            end: start + (i + 1) * burst - 1,
          });
          for await (const bytes of chunk) {
            if (!res.write(bytes)) await once(res, "drain");
          }
          await delay(i % 2 ? 90 : 15);
        }
        res.destroy();
        return;
      }
      const stream = createReadStream(archive, {
        start,
        end: part.index * gib + part.bytes - 1,
        highWaterMark: 256 * 1024,
      });
      try {
        await pipeline(stream, res);
      } catch {
        stream.destroy();
      }
    });
    server.listen(1433, "127.0.0.1");
    await once(server, "listening");
    const read = (sql: string) => {
      // Abrupt WebView exit can leave a hot rollback journal. Allow SQLite
      // to recover this disposable database while keeping probes query-only.
      const db = new DatabaseSync(join(dir, "library.db"));
      try {
        db.exec("PRAGMA query_only=ON");
        return db.prepare(sql).all();
      } finally {
        db.close();
      }
    };
    const progress = () =>
      read(
        "SELECT o.id,phase,received,expected,t.token,t.digest FROM operations o JOIN transfers t ON t.operation=o.id WHERE o.product='fixture-score'",
      )[0];
    const verifyPrefix = async (record: ReturnType<typeof progress>) => {
      assert.equal(record.digest, build.archiveSha256);
      assert.equal(record.expected, build.archiveBytes);
      const length = Number(record.received);
      const expected = await digest(archive, length);
      assert.equal(
        await digest(
          join(dir, "library.payloads", record.token + ".part"),
          length,
        ),
        expected,
      );
      console.log("Checkpoint SHA-256", expected);
    };
    const installed = () =>
      read(
        "SELECT i.version,i.generation,c.build_digest,c.tree_digest,c.destination,a.token FROM installations i JOIN components c ON c.generation=i.generation JOIN saved_archives a ON a.generation=i.generation WHERE i.product='fixture-score' AND i.health='ready'",
      );
    try {
      if (large) {
        await exercise(id, "pause");
        const first = progress();
        console.log("Paused at", first.received);
        assert.equal(first.phase, "paused");
        await verifyPrefix(first);
        assert(
          Number(first.received) > 32 * 2 ** 20 && Number(first.received) < gib,
        );
        assert.equal(installed().length, 0);
        assert(!existsSync(join(dir, "Library", build.rootName)));
        assert.equal(
          read(
            "SELECT phase FROM operations WHERE product='fixture-utility'",
          )[0].phase,
          "cancelled",
        );
        await exercise(id, "interrupt");
        const second = progress();
        console.log("Interrupted at", second.received);
        assert.equal(second.id, first.id);
        assert.equal(second.token, first.token);
        await verifyPrefix(second);
        assert.equal(second.phase, "downloading");
        assert.equal(installed().length, 0);
        assert(
          Number(second.received) > gib && Number(second.received) < 2 * gib,
        );
        const failures: { error: string; received: number }[] = [];
        if (network) {
          let checkpoint = Number(second.received);
          let offlineSince = 0;
          for (const [phase, error] of [
            ["drop", "interrupted"],
            ["outage", "offline"],
            ["outage", "offline"],
            ["throttle", "throttled"],
          ]) {
            fault = phase;
            if (phase === "outage" && offlineSince) await delay(60000);
            await exercise(id, phase);
            const current = progress();
            assert.equal(current.id, second.id);
            assert.equal(current.token, second.token);
            assert.equal(current.phase, "failed");
            assert.equal(installed().length, 0);
            assert(!existsSync(join(dir, "Library", build.rootName)));
            const saved = read(
              "SELECT error,next_try FROM operations JOIN queue_state ON operations.id=queue_state.operation WHERE product='fixture-score'",
            )[0];
            assert.equal(saved.error, error);
            if (phase === "drop") {
              assert(
                Number(current.received) > checkpoint &&
                  Number(current.received) <= checkpoint + 12 * 2 ** 20,
              );
              checkpoint = Number(current.received);
              await verifyPrefix(current);
            }
            assert.equal(current.received, checkpoint);
            if (phase === "outage") offlineSince ||= performance.now();
            if (phase === "throttle") {
              assert(performance.now() - offlineSince >= 60000);
              const waitMs = Number(saved.next_try) * 1000 - Date.now();
              assert(waitMs > 0 && waitMs <= 5000);
              await delay(waitMs + 100);
            }
            failures.push({ error, received: checkpoint });
          }
          fault = "";
        }
        await exercise(id, network ? "recover" : "retry");
        assert.equal(checks, 4 + failures.length);
        const history = read(
          "SELECT phase,received,error FROM prior_attempts WHERE operation=(SELECT id FROM operations WHERE product='fixture-score') ORDER BY attempt",
        );
        assert.deepEqual(
          history.map((r) => [r.phase, r.received]),
          [
            ["paused", first.received],
            ["paused", second.received],
            ...failures.map((f) => ["failed", f.received]),
            ["failed", 2 * gib],
          ],
        );
        assert.deepEqual(
          history.slice(2, -1).map((r) => r.error),
          failures.map((f) => f.error),
        );
        assert.equal(installed()[0].token, first.token);
        assert.deepEqual(requests, [
          { part: 0, offset: 0 },
          { part: 0, offset: Number(first.received) },
          { part: 1, offset: 0 },
          { part: 1, offset: Number(second.received) - gib },
          ...failures.map((f) => ({ part: 1, offset: f.received - gib })),
          { part: 2, offset: 0 },
          { part: 2, offset: 0 },
        ]);
        assert.equal(
          read(
            "SELECT attempt FROM queue_state WHERE operation=(SELECT id FROM operations WHERE product='fixture-score')",
          )[0].attempt,
          3 + failures.length,
        );
      } else await exercise(id, "small");
      console.log(
        "Useful archive MiB per loopback response second",
        (((build.archiveBytes / 1048576) * 1000) / transportMs).toFixed(2),
        "response milliseconds",
        transportMs.toFixed(2),
      );
      const before = installed();
      assert.equal(before.length, 1);
      assert.equal(before[0].build_digest, build.archiveSha256);
      assert.equal(before[0].version, "1.0.0");
      assert.equal(
        await digest(join(dir, "library.payloads", before[0].token + ".part")),
        build.archiveSha256,
      );
      assert.equal(read("SELECT * FROM transfers").length, 0);
      assert.equal(read("SELECT * FROM payloads").length, 1);
      console.log("Database bytes", statSync(join(dir, "library.db")).size);
      assert(statSync(join(dir, "library.db")).size < 8 * 2 ** 20);
      await exercise(id, "inspect");
      assert.deepEqual(installed(), before);
      assert.equal(read("SELECT * FROM installations").length, 1);
      console.log(
        "Verified live inventory after restart",
        before[0].tree_digest,
      );
    } finally {
      server.closeAllConnections();
      server.close();
    }
  } finally {
    rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
  }
}
async function warmStarts(populated = false) {
  const id = randomUUID();
  const dir = join(tmpdir(), "mg-desktop-" + id);
  mkdirSync(dir, { mode: 0o700 });
  const catalog = scaleCatalog(populated ? files : undefined);
  let stalled = 0;
  let seed = true;
  const server = createServer((req, res) => {
    if (req.url !== "/catalog-v1.json") {
      res.writeHead(404).end();
      return;
    }
    if (seed) res.end(catalog);
    else stalled++;
  });
  try {
    writeFileSync(
      join(dir, "manifest.json"),
      populated ? readFileSync("artifacts/fixtures/manifest.json") : "{}",
    );
    if (populated) {
      const staging = await serve(1433, files);
      try {
        await exercise(id, "fill");
        staging.state.version = 2;
        await exercise(id, "upgrade");
      } finally {
        staging.server.closeAllConnections();
        await new Promise<void>((resolve) =>
          staging.server.close(() => resolve()),
        );
      }
    }
    server.listen(1433, "127.0.0.1");
    await once(server, "listening");
    await exercise(id, populated ? "index" : "seed");
    seed = false;
    const times = [];
    for (let i = 0; i < 20; i++) {
      times.push(
        Math.round(await exercise(id, populated ? "populated" : "warm")),
      );
    }
    assert.equal(stalled, 20);
    times.sort((a, b) => a - b);
    console.log(
      populated ? "Populated launches in ms" : "Warm launches in ms",
      JSON.stringify(times),
      "p95",
      times[18],
    );
  } finally {
    server.closeAllConnections();
    server.close();
    rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
  }
}
async function rehearse(scenario: Scenario) {
  const id = randomUUID();
  const dir = join(tmpdir(), "mg-desktop-" + id);
  const { server, state } = await serve(1433, files);
  try {
    mkdirSync(dir, { mode: 0o700 });
    try {
      copyFileSync(
        "artifacts/fixtures/manifest.json",
        join(dir, "manifest.json"),
      );
      const control = sessionControls(state, scenario);
      const ui = await panel(
        dir,
        true,
        (selected) => {
          assert.equal(selected, scenario);
          state.recovery = selected === "recovery";
        },
        (action) => control(dir, action),
      );
      try {
        const { drive } = await import("./panel-rehearsal.js");
        const name = scenario === "utility" ? "Utility" : "Score";
        const marker = join(dir, "Library", "." + name + ".state");
        await drive(ui.url + "?scenario=" + scenario, (signal) =>
          exercise(
            id,
            scenario === "gain" ? "walk" : scenario,
            async (step) => {
              if (
                step === "installed" &&
                ["score", "utility"].includes(scenario)
              ) {
                for (let i = 0; i < 150 && !existsSync(marker); i++)
                  await delay(30);
                assert.equal(readFileSync(marker, "utf8"), "1");
              }
              await signal(step);
            },
          ),
        );
        if (scenario === "recovery") {
          assert(
            state.interruptedScore && state.rejectedScore && state.ranges > 0,
          );
        } else if (scenario !== "gain") {
          assert.equal(readFileSync(marker, "utf8"), "1");
        }
        const text = readFileSync(join(dir, "smoke-tests.md"), "utf8");
        assert.match(text, /Rehearsal only/);
        assert(text.includes(scenarios[scenario].checks[0][0] + " | Yes | No"));
      } finally {
        ui.close();
      }
      console.log("Rehearsal only. Participant answers and scores pending.");
    } finally {
      rmSync(dir, { recursive: true, force: true, maxRetries: 5 });
    }
  } finally {
    server.closeAllConnections();
    server.close();
  }
}

export async function desktopTransfers() {
  execFileSync(
    "cargo",
    [
      "build",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "--features",
      "desktop-test,custom-protocol",
    ],
    {
      stdio: "inherit",
      env: {
        ...process.env,
        TAURI_CONFIG: readFileSync(
          "src-tauri/tauri.fixtures.conf.json",
          "utf8",
        ),
      },
    },
  );
  if (process.argv.includes("--rehearse")) {
    for (const scenario of Object.keys(scenarios) as Scenario[])
      await rehearse(scenario);
    return;
  }
  execFileSync(
    "cargo",
    [
      "build",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "publisher",
      "--example",
      "large_score",
      "--release",
    ],
    { stdio: "inherit" },
  );
  console.log("Desktop SHA-256", await digest(desktop));
  if (process.argv.includes("--network")) return exerciseTransfers(true);
  if (!process.argv.includes("--warm-only")) {
    await exerciseTransfers(false);
    await exerciseTransfers(true);
  }
  await warmStarts(process.argv.includes("--populated"));
}

if (import.meta.main && process.argv.includes("--rehearse"))
  await desktopTransfers();
