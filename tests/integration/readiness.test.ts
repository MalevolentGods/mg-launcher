import { test } from "node:test";
import assert from "node:assert/strict";
import { assess, coverage } from "../fixtures/readiness.ts";
import { readFileSync } from "node:fs";
const tasks = readFileSync("specs/001-mg-launcher/tasks.md", "utf8");
const pilots = readFileSync("docs/release/pilots.md", "utf8");
const all = tasks.replaceAll("- [ ] T", "- [X] T");
test("missing, duplicated or incomplete task lists stay blocked", () => {
  for (const input of [
    "",
    all.replace("T001 ", "T002 "),
    all.replace("T001 ", ""),
  ]) {
    const result = assess(input, pilots, "", () => true);
    assert.ok(
      result.blockers.some((reason) => reason.includes("task register")),
    );
  }
});
test("task completion and synthetic evidence cannot authorize a release", () => {
  const result = assess(all, pilots, "**Release blocked.**", () => false);
  assert.equal(result.status, "BLOCKED");
  assert.ok(result.blockers.some((reason) => reason.includes("signer")));
  assert.ok(
    result.blockers.some((reason) => reason.includes("candidate.json")),
  );
  assert.ok(
    result.blockers.some((reason) => reason.includes("qualification review")),
  );
  assert.equal(assess(all, "", "", () => true).status, "BLOCKED");
});

test("ambiguous approval and a missing platform cannot clear the inventory", () => {
  const signed = pilots
    .replaceAll("Unapproved", "Approved")
    .replaceAll("Unassigned", "Approved");
  const decision = "**Release approved.**";
  assert.equal(
    assess(all, signed, decision, () => true).status,
    "REVIEW REQUIRED",
  );
  for (const incomplete of [
    signed.replace("Approved", "Approved pending verification"),
    signed.replace("Mac native pilot", "Other"),
    signed + "\n| Game | Another owner | Approved |",
  ]) {
    assert.equal(
      assess(all, incomplete, decision, () => true).status,
      "BLOCKED",
    );
  }
});

test("qualification maps every scenario, requirement and outcome exactly once", () => {
  const spec = readFileSync("specs/001-mg-launcher/spec.md", "utf8");
  const review = readFileSync("docs/release/qualification.md", "utf8");
  assert.deepEqual(coverage(spec, review).blockers, []);
  for (const broken of [
    review.replace("| 4.3 |", "| 4.2 |"),
    review.replace("FR-014 |", "FR-018 |"),
    review.replace("| SC-006 |", "| SC-006 | |"),
  ])
    assert.ok(coverage(spec, broken).blockers.length);
});
