import { test } from "node:test";
import assert from "node:assert/strict";
import { serve } from "../fixtures/server.ts";
import { execFileSync } from "node:child_process";

test("range recovery, changed validators, end of file and throttling", async (t) => {
  const { url, server, state } = await serve(0);
  t.after(() => server.close());
  const name = url + "/fixture-score-1-portable-darwin-aarch64.zip";
  const whole = await fetch(name);
  const tag = whole.headers.get("etag")!;
  const body = await whole.text();
  const get = (from: number, validator = tag) =>
    fetch(name, {
      headers: { Range: "bytes=" + from + "-", "If-Range": validator },
    });
  const resumed = await get(4);
  assert.equal(resumed.status, 206);
  assert.equal(
    resumed.headers.get("content-range"),
    "bytes 4-" + (body.length - 1) + "/" + body.length,
  );
  assert.equal(await resumed.text(), body.slice(4));
  assert.equal((await get(body.length)).status, 416);
  assert.equal((await get(2, '"old"')).status, 200);
  state.range = false;
  assert.equal(await (await get(2)).text(), body);
  state.status = 429;
  const throttled = await get(2);
  assert.equal(throttled.status, 429);
  assert.equal(throttled.headers.get("retry-after"), "60");
  state.status = 0;
  state.interrupt = true;
  await assert.rejects(async () => await (await get(2)).text());
});
test("manager rejects corrupt checkpoints and provider rejects unsafe append", () => {
  for (const [pkg, filter] of [
    ["manager", "checkpoint_reopens_at_verified_part"],
    ["provider", "requires_exact_range"],
  ]) {
    const result = execFileSync(
      "cargo",
      [
        "test",
        "--manifest-path",
        "src-tauri/Cargo.toml",
        "--locked",
        "-p",
        pkg,
        ...(pkg === "manager" ? ["--test", "streaming"] : ["--lib"]),
        filter,
      ],
      { encoding: "utf8" },
    );
    assert.match(result, /1 passed/);
  }
});
