import { test } from "node:test";
import assert from "node:assert/strict";
import {
  mkdtempSync,
  rmSync,
  readFileSync,
  readdirSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { randomUUID } from "node:crypto";
import { panel } from "../fixtures/panel.ts";
import { checks, choices, report, validate } from "../fixtures/observations.ts";

function sample() {
  const data: Record<string, string> = {};
  for (const i of checks.keys()) {
    data["worked" + i] = choices[0];
    data["understood" + i] = choices[1];
  }
  return data;
}
test("smoke checks separate understanding from functionality and discard free text", () => {
  const data = sample();
  assert.throws(() => validate({ ...data, worked0: "maybe" }));
  assert.throws(() =>
    validate(Object.fromEntries(Object.keys(data).map((k) => [k, "Skipped"]))),
  );
  assert.deepEqual(validate({ ...data, name: "discard" }), data);
});
test("panel limits actions to the current local session and combines only real-mode records", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "mg-panel-test-"));
  const actions: string[] = [];
  const ui = await panel(
    dir,
    false,
    () => actions.push("start"),
    (cmd) => {
      actions.push(cmd);
      return cmd === "hold" ? "held" : "released";
    },
  );
  t.after(() => {
    ui.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const origin = new URL(ui.url).origin;
  const send = (action: string, data?: unknown, from = origin) =>
    fetch(ui.url, {
      method: "POST",
      headers: { "Content-Type": "application/json", Origin: from },
      body: JSON.stringify({ action, data }),
    });
  assert.equal((await fetch(origin)).status, 404);
  assert.equal(
    (await send("start", undefined, "https://example.invalid")).status,
    403,
  );
  assert.equal((await send("clear")).status, 409);
  assert.equal(await (await send("start")).text(), "hold");
  assert.equal((await send("save", {})).status, 400);
  assert.equal(await (await send("hold")).text(), "clear");
  assert.equal((await send("hold")).status, 409);
  assert.equal(await (await send("clear")).text(), "save");
  assert.deepEqual(actions, ["start", "hold", "clear"]);
  assert.equal((await send("save", {})).status, 400);
  assert.equal(await (await send("save", sample())).text(), "done");
  assert.equal((await send("save", sample())).status, 409);
  const folder = join(dir, "smoke-tests");
  assert.equal(readdirSync(folder).length, 1);
  const read = () => readFileSync(join(dir, "smoke-tests.md"), "utf8");
  assert.match(read(), /Pending/);
  for (const mode of ["participant", "rehearsal"])
    writeFileSync(
      join(folder, randomUUID() + ".json"),
      JSON.stringify({
        mode,
        platform: process.platform === "win32" ? "darwin" : "win32",
        os: "Test",
        answers: sample(),
      }),
    );
  report(dir);
  assert.doesNotMatch(read(), /Pending/);
  assert.equal(read().match(/Install Gain \| Yes \| No/g)?.length, 2);
});

test("an installation failure can be saved before offering the update", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "mg-smoke-"));
  const ui = await panel(
    dir,
    false,
    () => {},
    () => assert.fail("unexpected control"),
  );
  t.after(() => {
    ui.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const send = (action: string, data?: unknown) =>
    fetch(ui.url, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Origin: new URL(ui.url).origin,
      },
      body: JSON.stringify({ action, data }),
    });
  assert.equal(await (await send("start")).text(), "hold");
  const data = Object.fromEntries(
    Object.keys(sample()).map((k) => [k, "Skipped"]),
  );
  data.worked0 = "No";
  assert.equal(await (await send("save", data)).text(), "done");
  const report = readFileSync(join(dir, "smoke-tests.md"), "utf8");
  assert.match(report, /Install Gain \| No \| Skipped/);
  assert.match(report, /Retry the update \| Skipped \| Skipped/);
});

test("a recovery session locks its scenario and reports rollback separately from older Gain observations", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "mg-recovery-"));
  const ui = await panel(
    dir,
    false,
    (scenario) => assert.equal(scenario, "recovery"),
    (cmd) => {
      assert.equal(cmd, "hold");
      return "held";
    },
  );
  t.after(() => {
    ui.close();
    rmSync(dir, { recursive: true, force: true });
  });
  const recovery = ui.url + "?scenario=recovery";
  const send = (action: string, data?: unknown) =>
    fetch(recovery, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Origin: new URL(ui.url).origin,
      },
      body: JSON.stringify({ action, data }),
    });
  assert.equal((await fetch(ui.url + "?scenario=other")).status, 404);
  assert.match(await (await fetch(recovery)).text(), /Roll back/);
  assert.equal(await (await send("start")).text(), "hold");
  assert.equal((await fetch(ui.url + "?scenario=utility")).status, 409);
  assert.equal(await (await send("hold")).text(), "save");
  assert.equal((await send("clear")).status, 409);
  assert.equal((await send("save", sample())).status, 400);
  assert.equal(
    await (
      await send("save", { ...sample(), worked4: "No", understood4: "Skipped" })
    ).text(),
    "done",
  );
  const read = () => readFileSync(join(dir, "smoke-tests.md"), "utf8");
  assert.match(read(), /Roll back \| No \| Skipped/);
  assert.doesNotMatch(read(), /Install Gain/);
  writeFileSync(
    join(dir, "smoke-tests", randomUUID() + ".json"),
    JSON.stringify({
      mode: "participant",
      platform: "darwin",
      os: "Test",
      answers: sample(),
    }),
  );
  report(dir);
  assert.match(read(), /Install Gain/);
  assert.match(read(), /Score recovery/);
});
