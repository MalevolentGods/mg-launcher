import { JSDOM } from "jsdom";
import assert from "node:assert/strict";
import { setTimeout as delay } from "node:timers/promises";

export async function drive(url, exercise) {
  const response = await fetch(url);
  assert.equal(response.status, 200);
  const dom = new JSDOM(await response.text(), {
    url,
    runScripts: "outside-only",
  });
  const { window } = dom;
  const doc = window.document;
  const click = async (id) => {
    const b = doc.getElementById(id);
    for (let i = 0; i < 150 && b.disabled; i++) await delay(20);
    assert(!b.disabled, id + " " + doc.querySelector("output").textContent);
    b.click();
    const next = {
      start: "hold",
      hold: doc.getElementById("clear").hidden ? "save" : "clear",
      clear: "save",
    }[id];
    if (next) {
      for (let i = 0; i < 150 && doc.getElementById(next).disabled; i++)
        await delay(20);
      assert(
        !doc.getElementById(next).disabled,
        doc.querySelector("output").textContent,
      );
    }
  };
  try {
    window.fetch = (target, options) =>
      fetch(target, {
        ...options,
        headers: { ...options.headers, Origin: new URL(url).origin },
      });
    window.eval(doc.querySelector("script").textContent);
    await click("start");
    await exercise(async (step) => {
      await click(step === "installed" ? "hold" : "clear");
    });
    doc.querySelector("[name=worked0][value=Yes]").click();
    doc.querySelector("[name=understood0][value=No]").click();
    await click("save");
    for (let i = 0; i < 150 && !doc.querySelector("form").hidden; i++)
      await delay(20);
    assert(
      doc.querySelector("form").hidden,
      doc.querySelector("output").textContent,
    );
  } finally {
    window.close();
  }
}
