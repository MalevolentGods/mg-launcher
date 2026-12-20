import assert from "node:assert/strict";

// Exclude the seed launch. Mac samples process RSS, Windows reports peak working set.
export function warmMemory(log: string) {
  const launches = log.split("Desktop READY warm").slice(1);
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
