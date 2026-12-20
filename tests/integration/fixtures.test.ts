import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { vectors } from "../fixtures/catalog.ts";
import { serve } from "../fixtures/server.ts";

describe("isolated fixtures", () => {
  it("repeats exact signed bytes", () => {
    const v = vectors();
    assert.deepEqual(v, vectors());
    assert.equal(v.root.products.length, 3);
    for (const p of v.root.products) assert.equal(p.releases.length, 3);
    assert.notEqual(v.catalogKey, v.root.products[0].keys[0].publicKey);
    assert.ok(v.invalid.length > 5);
  });
  it("controls clock, withdrawal, HTTP failures, ranges and interrupted assets", async (t) => {
    const { server, state, url } = await serve(0);
    t.after(() => server.close());
    const root = () => fetch(url + "/catalog-v1.json");
    const initial = await (await root()).text();
    state.version = 2;
    state.withdraw = true;
    state.now += 86400000;
    assert.notEqual(await (await root()).text(), initial);
    state.offline = true;
    assert.equal((await root()).status, 503);
    state.offline = false;
    state.status = 429;
    assert.equal((await root()).status, 429);
    state.status = 0;
    const asset = url + "/fixture-score-1-portable-darwin-aarch64.zip";
    const body = await (await fetch(asset)).text();
    const range = await fetch(asset, { headers: { Range: "bytes=2-" } });
    assert.equal(range.status, 206);
    assert.equal(await range.text(), body.slice(2));
    state.corrupt = true;
    assert.notEqual(await (await fetch(asset)).text(), body);
    state.interrupt = true;
    await assert.rejects(async () => (await fetch(asset)).text());
  });
});
