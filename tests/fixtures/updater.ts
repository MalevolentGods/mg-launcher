// Test-only minisign vectors. The signed payloads are inert text, never installers.
import {
  createPrivateKey,
  createPublicKey,
  createHash,
  sign,
} from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
export function updater(dir: string, seed = 43) {
  mkdirSync(dir, { recursive: true });
  const key = createPrivateKey({
    format: "der",
    type: "pkcs8",
    key: Buffer.concat([
      Buffer.from("302e020100300506032b657004220420", "hex"),
      Buffer.alloc(32, seed),
    ]),
  });
  const raw = createPublicKey(key)
    .export({ type: "spki", format: "der" })
    .subarray(-32);
  const keyId = Buffer.from("MGUPDATE");
  const keyText =
    "untrusted comment: fixture only\n" +
    Buffer.concat([Buffer.from("Ed"), keyId, raw]).toString("base64");
  const version = "0.2.0";
  const platforms = Object.fromEntries(
    ["darwin-aarch64", "windows-x86_64"].map((target) => {
      const file = target + ".txt";
      const bytes = Buffer.from("Isolated launcher " + target + " " + version);
      writeFileSync(join(dir, file), bytes);
      const sig = sign(
        null,
        createHash("blake2b512").update(bytes).digest(),
        key,
      );
      const trusted =
        "timestamp:1797724800\tfile:" + file + "\tversion:" + version;
      const signature = Buffer.from(
        [
          "untrusted comment: fixture only",
          Buffer.concat([Buffer.from("ED"), keyId, sig]).toString("base64"),
          "trusted comment: " + trusted,
          sign(null, Buffer.concat([sig, Buffer.from(trusted)]), key).toString(
            "base64",
          ),
        ].join("\n"),
      ).toString("base64");
      return [target, { url: "https://fixtures.invalid/" + file, signature }];
    }),
  );
  writeFileSync(
    join(dir, "launcher-v1.json"),
    JSON.stringify({
      version,
      notes: "Isolated update rehearsal",
      pub_date: "2026-12-20T00:00:00Z",
      platforms,
    }),
  );
  return keyText;
}
if (import.meta.main) console.log(updater("artifacts/fixtures"));
