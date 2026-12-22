import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { packages } from "./portable.ts";
import { epoch, sha, vectors, type Packages } from "./catalog.ts";

const defaults = () => ({
  version: 1,
  now: epoch,
  offline: false,
  withdraw: false,
  status: 0,
  range: true,
  corrupt: false,
  corruptUtility: false,
  interrupt: false,
  recovery: false,
  interruptedScore: false,
  rejectedScore: false,
  slow: false,
  chunkDelay: 30,
  holdAtBytes: 0,
  ranges: 0,
  requests: 0,
  inflight: 0,
  maxInflight: 0,
  launcherChecks: 0,
  launcherDownloads: 0,
  corruptLauncher: false,
});
export async function serve(port = 1432, files: Packages = {}) {
  const state = defaults();
  const server = createServer((req, res) => {
    const fail = (code: number) => {
      res.writeHead(code, { "Retry-After": "60" });
      res.end();
    };
    if (req.headers.authorization || req.headers.cookie) return fail(403);
    if (req.method !== "GET") return fail(405);
    if (state.offline || state.status)
      return fail(state.offline ? 503 : state.status);
    if (req.url === "/launcher-v1.json") {
      state.launcherChecks++;
      const data = readFileSync("artifacts/fixtures/launcher-v1.json", "utf8");
      res.setHeader("Content-Type", "application/json");
      return res.end(
        data.replaceAll("https://fixtures.invalid/", "http://127.0.0.1:1432/"),
      );
    }
    if (
      req.url === "/darwin-aarch64.txt" ||
      req.url === "/windows-x86_64.txt"
    ) {
      state.launcherDownloads++;
      const body = readFileSync("artifacts/fixtures" + req.url);
      if (state.corruptLauncher) body[0] ^= 1;
      return res.end(body);
    }
    const { assets, valid } = vectors(
      state.version,
      state.now,
      state.withdraw,
      files,
    );
    const path = req.url?.slice(1) ?? "";
    const catalog = path === "catalog-v1.json";
    if (!catalog && !Object.hasOwn(assets, path)) return fail(404);
    if (!catalog) {
      state.requests++;
      state.inflight++;
      state.maxInflight = Math.max(state.maxInflight, state.inflight);
      res.once("close", () => {
        state.inflight--;
      });
      if (req.headers.range) state.ranges++;
    }
    let body = catalog ? Buffer.from(JSON.stringify(valid)) : assets[path];
    const etag = '"' + sha(body) + '"';
    res.setHeader("ETag", etag);
    if (req.headers["if-none-match"] === etag) return fail(304);
    // Fault only the first request for each Score version in a recovery session.
    const drop =
      state.recovery &&
      path.startsWith("fixture-score-1-portable-") &&
      !state.interruptedScore;
    if (
      state.recovery &&
      path.startsWith("fixture-score-2-portable-") &&
      !state.rejectedScore
    ) {
      state.rejectedScore = true;
      body = Buffer.from(body);
      body[0] ^= 1;
    }
    if (
      !catalog &&
      (state.corrupt ||
        (state.corruptUtility && path.startsWith("fixture-utility-")))
    ) {
      body = Buffer.from(body);
      body[0] ^= 1;
    }
    if (
      state.range &&
      req.headers.range &&
      (!req.headers["if-range"] || req.headers["if-range"] === etag)
    ) {
      const match = /^bytes=(\d+)-$/.exec(req.headers.range);
      if (!match || +match[1] >= body.length) return fail(416);
      const start = +match[1];
      res.statusCode = 206;
      res.setHeader(
        "Content-Range",
        `bytes ${start}-${body.length - 1}/${body.length}`,
      );
      body = body.subarray(start);
    }
    res.setHeader("Content-Length", body.length);
    if (drop) {
      state.interruptedScore = true;
      res.write(body.subarray(0, Math.floor(body.length / 2)));
      setTimeout(() => res.destroy(), 400);
      return;
    }
    if (!catalog && state.interrupt) {
      res.write(body.subarray(0, 2));
      res.destroy();
      return;
    }
    if (!catalog && state.slow) {
      let offset = 0;
      const timer = setInterval(() => {
        if (res.destroyed) {
          clearInterval(timer);
          return;
        }
        const limit = state.holdAtBytes || body.length;
        if (offset >= limit) return;
        const end = Math.min(offset + 8192, limit);
        res.write(body.subarray(offset, end));
        offset = end;
        if (offset >= body.length) {
          clearInterval(timer);
          res.end();
        }
      }, state.chunkDelay);
      res.on("close", () => clearInterval(timer));
      return;
    }
    res.end(body);
  });
  server.listen(port, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  if (!address || typeof address === "string")
    throw Error("Missing fixture address");
  return { server, state, url: "http://127.0.0.1:" + address.port };
}
if (import.meta.main) {
  const { state, url } = await serve(1432, packages());
  console.log(
    "Fixture only",
    url,
    "Enter 1/2/3, day, reset, status 429 (0 clears) or toggle offline, withdraw, corrupt, interrupt, slow, range",
  );
  createInterface({ input: process.stdin }).on("line", (line) => {
    if (line === "reset") Object.assign(state, defaults());
    else if (line === "day") state.now += 86400000;
    else if (/^[123]$/.test(line)) state.version = Number(line);
    else if (/^status (0|[45]\d\d)$/.test(line))
      state.status = Number(line.split(" ")[1]);
    else
      for (const flag of [
        "offline",
        "withdraw",
        "corrupt",
        "interrupt",
        "slow",
        "range",
      ] as const)
        if (line === flag) state[flag] = !state[flag];
    console.log(state);
  });
}
