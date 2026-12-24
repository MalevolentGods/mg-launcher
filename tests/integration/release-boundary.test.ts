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
  assert.deepEqual(main.app.security, {
    capabilities: ["main"],
    csp: "default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost; base-uri 'none'; frame-src 'none'; object-src 'none'; form-action 'none'",
  });
  assert.equal(main.plugins, undefined);
  assert.equal(synthetic.app, undefined);
  assert.equal(synthetic.bundle.active, false);
  const updater = synthetic.plugins.updater;
  assert.deepEqual(synthetic.plugins, {
    updater: { pubkey: updater.pubkey, requireSignedVersion: true },
  });
  const armored = Buffer.from(updater.pubkey, "base64").toString();
  assert.ok(read("src/updater.rs").includes(JSON.stringify(armored)));
  const updaterKey = Buffer.from(armored.split("\n")[1], "base64")
    .subarray(-32)
    .toString("base64");
  const { root, catalogKey } = vectors();
  assert.equal(
    new Set([
      catalogKey,
      updaterKey,
      "4oqJcHUzMr1y/vQT5rCy7xtKrdp6osFB8jNxKmh2s1E=",
      "1O7Bhp+xuKToF1Fq1akxVXy1aAXD6xbo86gD1kffeGk=",

      ...root.products.flatMap((p) => p.keys.map((k) => k.publicKey)),
    ]).size,
    7,
  );
  assert.ok(!JSON.stringify(main).includes(catalogKey));
  const live = JSON.parse(read("tauri.preview.conf.json"));
  assert.equal(live.identifier, "com.malevolentgods.launcher.preview");
  assert.equal(live.productName, "MG Launcher Preview");
  assert.equal(live.app, undefined);
  assert.equal(live.bundle.active, true);
  assert.equal(live.bundle.windows.nsis.installMode, "currentUser");
  assert.equal(live.plugins.updater.requireSignedVersion, true);
  assert.notEqual(live.plugins.updater.pubkey, updater.pubkey);
  assert.notEqual(live.identifier, synthetic.identifier);
  assert.notEqual(live.identifier, main.identifier);
  assert.equal(live.build, undefined);
  assert.equal(main.build.frontendDist, "../dist");
  assert.equal(synthetic.build.frontendDist, "../artifacts/fixture-ui");
  const config = readFileSync(".cz.toml", "utf8");
  assert.match(config, /^tag_format = "v\$version"$/m);
  const version = config.match(
    /^version = "(\d+\.\d+\.\d+)"$/m,
  )!;
  // Only the initial release boundary on main uses the historical tag.
  assert.equal(
    live.version,
    version[1] === "0.1.0" ? "0.1.0-preview.7" : version[1],
  );
});

test("distribution rehearsals are read-only and tied to one checkout", () => {
  for (const file of [
    "catalog/.github/workflows/catalog.yml",
    "product/.github/workflows/release.yml",
  ]) {
    const workflow = readFileSync("distribution/templates/" + file, "utf8");
    assert.match(workflow, /permissions:\s+contents: read\s+jobs:/);
    assert.doesNotMatch(
      workflow,
      /secrets\.|write|publish-to|upload-artifact|deployment|id-token|pull_request_target/i,
    );
    assert.match(workflow, /needs: validate/);
    assert.equal(workflow.match(/persist-credentials: false/g)?.length, 2);
    assert.equal(workflow.match(/ref: \$\{\{ github\.sha \}\}/g)?.length, 2);
    for (const action of workflow.matchAll(/uses: (\S+)/g))
      assert.match(action[1], /^actions\/(checkout|setup-node)@[0-9a-f]{40}$/);
    if (file.startsWith("catalog")) {
      for (const token of [
        "workflow_dispatch",
        "cron:",
        "registry.json",
        "withdrawals.json",
        "cancel-in-progress: false",
        "npm run test:distribution",
      ])
        assert.ok(workflow.includes(token));
    } else assert.match(workflow, /npm run test:product-release/);
  }
});
