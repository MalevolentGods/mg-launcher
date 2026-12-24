import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { vectors } from "./catalog.ts";
export const config = JSON.parse(
  readFileSync("src-tauri/tauri.fixtures.conf.json", "utf8"),
);
const { catalogKey, root } = vectors();
export const controls = [
  "MG_DESKTOP_TEST_ID",
  "MG_DESKTOP_PHASE",
  "MGTEST PASS",
  "MGSHOT ",
  "MGSTART ",
  "window.mgCaptured=true",
  "MG_PHASE",
];
export const markers = [
  config.identifier,
  catalogKey,
  "fixture_launcher",
  "127.0.0.1:1432",
];
export const blocked = [
  ...controls,
  ...markers,
  config.plugins.updater.pubkey,
  Buffer.from(config.plugins.updater.pubkey, "base64")
    .toString()
    .split("\n")[1],
  ...root.products.flatMap((p) => [p.id, ...p.keys.map((k) => k.publicKey)]),
  "4oqJcHUzMr1y/vQT5rCy7xtKrdp6osFB8jNxKmh2s1E=",
  "1O7Bhp+xuKToF1Fq1akxVXy1aAXD6xbo86gD1kffeGk=",
];
export function exclude(bytes: Buffer, values: string[]) {
  for (const value of values)
    assert.ok(
      !bytes.includes(value) && !bytes.includes(Buffer.from(value, "utf16le")),
      "found isolated marker " + value,
    );
}
