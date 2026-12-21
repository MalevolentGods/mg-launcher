import assert from "node:assert/strict";

// Exclude the seed launch. Mac samples process RSS, Windows reports peak working set.
export function warmMemory(log: string, phase: "warm" | "populated" = "warm") {
  const launches = log.split("Desktop READY " + phase).slice(1);
  assert.equal(launches.length, 20);
  const values = launches.map((section) =>
    Number(section.match(/rss:\s*(\d+)/)?.[1]),
  );
  assert.ok(
    values.every((value) => Number.isSafeInteger(value) && value > 0),
    "Missing warm memory sample",
  );
  return Math.max(...values);
}

// The native monotonic clock begins inside run(). Do not mix its absolute
// values with Node's independent process-spawn clock.
export function warmStages(log: string) {
  const labels = [
    "entry",
    "setup",
    "profile",
    "window",
    "snapshot",
    "catalog",
    "items",
    "described",
    "ready",
  ];
  const samples = log.split("MGSTART entry ").slice(1);
  assert.equal(samples.length, 20, "Expected twenty instrumented launches");
  const rows = samples.map((sample) => {
    const marks = [
      ...("MGSTART entry " + sample).matchAll(/^MGSTART (\w+) (\d+)/gm),
    ];
    // Only the first snapshot contributes to launch. Ignore later refreshes.
    const times = labels.map((label) => {
      const value = marks.find((m) => m[1] === label)?.[2];
      assert.ok(value, "Missing startup milestone " + label);
      return Number(value);
    });
    const intervals = times
      .slice(1)
      .map((value, i) => (value - times[i]) / 1000);
    assert(
      intervals.every((ms) => ms >= 0),
      "Out-of-order startup milestones",
    );
    return [...intervals, (times.at(-1)! - times[0]) / 1000];
  });
  const names = [
    "appSetup",
    "openProfile",
    "createWindow",
    "toFirstSnapshot",
    "readCatalog",
    "listProducts",
    "describeProducts",
    "toDetailsSignal",
    "nativeTotal",
  ];
  return Object.fromEntries(
    names.map((name, index) => {
      const sorted = rows.map((row) => row[index]).sort((a, b) => a - b);
      return [name, { p50: sorted[9], p95: sorted[18] }];
    }),
  );
}
