import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createPublicKey, verify } from "node:crypto";
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { once } from "node:events";
import { sha } from "./catalog.ts";

type Envelope = {
  kind: string;
  keyId: string;
  payload: string;
  signature: string;
};
type Listing = { descriptor: Envelope };
type Root = {
  sequence: number;
  products: { id: string; releases: Listing[] }[];
  historyPages: { productId: string; bytes: number; sha256: string }[];
};
function open(env: Envelope, kind: string, id: string, key: string) {
  assert.equal(env.kind, kind);
  assert.equal(env.keyId, id);
  const payload = Buffer.from(env.payload, "base64");
  const publicKey = createPublicKey({
    format: "der",
    type: "spki",
    key: Buffer.concat([
      Buffer.from("302a300506032b6570032100", "hex"),
      Buffer.from(key, "base64"),
    ]),
  });
  assert.ok(
    verify(
      null,
      Buffer.concat([Buffer.from(kind + "\0"), payload]),
      publicKey,
      Buffer.from(env.signature, "base64"),
    ),
    "bad signature",
  );
  return JSON.parse(payload.toString());
}
const { wire, pages }: { wire: string; pages: string[] } = JSON.parse(
  execFileSync(
    "cargo",
    [
      "run",
      "--locked",
      "--manifest-path",
      "src-tauri/Cargo.toml",
      "-p",
      "publisher",
      "--",
      "export-fixture",
    ],
    { encoding: "utf8" },
  ),
);
const registry: { id: string; keys: { publicKey: string }[] }[] = JSON.parse(
  readFileSync("distribution/templates/catalog/registry.json", "utf8"),
).products;
const keys = new Map<string, string>();
for (const product of registry) keys.set(product.id, product.keys[0].publicKey);
const readRoot = (raw: string): Root =>
  open(
    JSON.parse(raw),
    "mg.catalog.v1",
    "fixture-catalog",
    "4oqJcHUzMr1y/vQT5rCy7xtKrdp6osFB8jNxKmh2s1E=",
  );
const prior = readFileSync("artifacts/fixtures/catalog-3.json", "utf8");
const previous: Root = open(
  JSON.parse(prior),
  "mg.catalog.v1",
  "catalog",
  "SizEqR4/yrtyZGTGHvJoKQW5EsLFD42CKCBGVplP0r8=",
);
const live = "/catalog-v1.json";
const store = new Map([[live, prior]]);
const server = createServer((req, res) => {
  const body =
    req.method === "GET" &&
    !req.headers.authorization &&
    !req.headers.cookie &&
    store.get(req.url ?? "");
  if (!body) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, { "Content-Type": "application/json" }).end(body);
});
server.listen(0, "127.0.0.1");
await once(server, "listening");
try {
  const addr = server.address();
  assert.ok(addr && typeof addr === "object");
  const port = addr.port;
  async function get(path: string) {
    const response = await fetch("http://127.0.0.1:" + port + path, {
      redirect: "error",
      credentials: "omit",
      signal: AbortSignal.timeout(5000),
    });
    assert.equal(response.status, 200, "unavailable page");
    return response.text();
  }
  async function validate(candidate: string) {
    const root = readRoot(candidate);
    assert.equal(root.sequence, previous.sequence + 1);
    const seen = new Set<string>();
    function add(id: string, list: Listing[]) {
      const key = keys.get(id);
      assert.ok(key);
      for (const release of list) {
        const data = open(release.descriptor, "mg.release.v1", id, key);
        assert.equal(data.productId, id);
        const name = id + "@" + data.version;
        assert.ok(!seen.has(name) && name !== "fixture-score@3.0.0");
        seen.add(name);
      }
    }
    for (const p of root.products) add(p.id, p.releases);
    for (const ref of root.historyPages) {
      const bytes = await get("/history/" + ref.sha256 + ".json");
      assert.equal(sha(bytes), ref.sha256, "history digest");
      assert.equal(Buffer.byteLength(bytes), ref.bytes);
      const page = JSON.parse(bytes);
      assert.equal(page.productId, ref.productId);
      add(ref.productId, page.releases);
    }
    assert.equal(seen.size, 8);
  }
  async function switchRoot(candidate: string) {
    await validate(candidate);
    store.set(live, candidate);
  }
  assert.ok(pages.length);
  await assert.rejects(
    switchRoot(JSON.stringify({ ...JSON.parse(wire), signature: "AA==" })),
    /bad signature/,
  );
  await assert.rejects(switchRoot(wire), /unavailable page/);
  assert.equal(await get(live), prior);
  const history = pages.map((page) => "/history/" + sha(page) + ".json");
  pages.forEach((page, i) => store.set(history[i], page));
  store.set(history[0], pages[0] + " ");
  await assert.rejects(switchRoot(wire), /history digest/);
  assert.equal(await get(live), prior);
  store.set(history[0], pages[0]);
  await switchRoot(wire);
  await switchRoot(wire);
  await validate(await get(live));
  console.log(
    "Verified anonymous history, rollback on missing or altered pages, and repeat publication of 8 eligible fixture releases.",
  );
} finally {
  server.closeAllConnections();
  server.close();
}
