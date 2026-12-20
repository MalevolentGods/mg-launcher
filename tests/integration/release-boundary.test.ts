import { test } from "node:test";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
import { vectors } from "../fixtures/catalog.ts";

test("fixture identity, public keys and local webview permissions stay separate", () => {
  const read = (name: string) => readFileSync("src-tauri/" + name, "utf8");
  const main = JSON.parse(read("tauri.conf.json"));
  const synthetic = JSON.parse(read("tauri.fixtures.conf.json"));
  assert.notEqual(main.identifier, synthetic.identifier);
  assert.equal(main.bundle.active, false);
  const permissions = JSON.parse(read("capabilities/main.json"));
  assert.deepEqual(permissions.permissions, [
    "allow-dispatch",
    "allow-subscribe",
  ]);
  assert.deepEqual(permissions.webviews, ["main"]);
  assert.equal(permissions.local, true);
  assert.equal(permissions.remote, undefined);
  const { root, catalogKey } = vectors();
  assert.equal(
    new Set([
      catalogKey,
      ...root.products.flatMap((p) => p.keys.map((k) => k.publicKey)),
    ]).size,
    4,
  );
  assert.ok(!JSON.stringify(main).includes(catalogKey));
  assert.match(
    read("src/fixtures.rs"),
    /cfg\(not\(debug_assertions\)\)[\s\S]*compile_error!/,
  );
  assert.match(
    read("src/lib.rs"),
    /cfg\(feature = "fixtures"\)\]\s+pub mod commands/,
  );
});
