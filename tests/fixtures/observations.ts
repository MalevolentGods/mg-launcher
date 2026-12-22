import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import {
  mkdirSync,
  readFileSync,
  readdirSync,
  writeFileSync,
  renameSync,
  unlinkSync,
} from "node:fs";
import { join } from "node:path";
import { release } from "node:os";

export const story = "artifacts/story";
export const checks = [
  [
    "Install Gain",
    "Can they find Gain and install it?",
    "Gain shows Installed · 1.0.0.",
  ],
  [
    "Find the update",
    "Can they find the new version?",
    "After you simulate the busy host, Update appears on Gain.",
  ],
  [
    "Understand the delay",
    "Do they know why the update stopped?",
    "They confirm the update. Downloads explains that a simulated music app is using Gain.",
  ],
  [
    "Retry the update",
    "Can they finish the update without help?",
    "After you release the host, Retry in Downloads installs Gain 2.0.0.",
  ],
];
function portableChecks(name: string, action: string, dialog: string) {
  return [
    [
      "Install " + name,
      "Can they install " + name + "?",
      "Library shows " + name + " 1.0.0.",
    ],
    [
      "Launch " + name,
      "Can they open it?",
      action + " opens a small " + dialog + " dialog. Ask them to close it.",
    ],
    [
      "Update " + name,
      "Can they find and install the update?",
      "Offer the update after the dialog closes. Library shows 2.0.0.",
    ],
    [
      "Uninstall " + name,
      "Can they remove it?",
      "After confirmation, Install becomes available again.",
    ],
  ];
}
export const scenarios = {
  gain: { title: "Gain", checks },
  score: { title: "Score", checks: portableChecks("Score", "Play", "points") },
  utility: {
    title: "Utility",
    checks: portableChecks("Utility", "Launch", "dark mode"),
  },
  recovery: {
    title: "Score recovery",
    checks: [
      [
        "Interrupted download",
        "Can they explain why Score did not install?",
        "The first Score transfer stops. Downloads explains the interruption.",
      ],
      [
        "Resume installation",
        "Can they finish installing Score?",
        "Retry finishes the download and installs 1.0.0.",
      ],
      [
        "Failed update",
        "Can they tell whether Score is still usable?",
        "Offer the update. Verification fails once. Score stays at 1.0.0.",
      ],
      [
        "Retry the update",
        "Can they complete the update?",
        "Retry in Downloads installs the clean version 2.0.0.",
      ],
      [
        "Roll back",
        "Can they return to version 1?",
        "Restore local backup returns Score to 1.0.0 and pins it.",
      ],
    ],
  },
};
export type Scenario = keyof typeof scenarios;
export function scenarioKey(value: unknown): Scenario {
  assert(typeof value === "string" && Object.hasOwn(scenarios, value));
  return value as Scenario;
}
export const choices = ["Yes", "No", "Skipped"];
type Answers = Record<string, string>;
export function validate(data: Answers, scenario: Scenario = "gain") {
  const result: Answers = {};
  for (const i of scenarios[scenario].checks.keys()) {
    for (const prefix of ["worked", "understood"]) {
      const key = prefix + i;
      assert(choices.includes(data[key]));
      result[key] = data[key];
    }
  }
  assert(Object.values(result).some((value) => value !== "Skipped"));
  return result;
}
export function saveObservation(
  dir: string,
  rehearsal: boolean,
  data: Answers,
  scenario: Scenario = "gain",
) {
  const entry = {
    mode: rehearsal ? "rehearsal" : "participant",
    platform: process.platform,
    os: release(),
    scenario,
    answers: validate(data, scenario),
  };
  const folder = join(dir, "smoke-tests");
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  const name = randomUUID() + ".json";
  writeFileSync(join(folder, name), JSON.stringify(entry, null, 2), {
    flag: "wx",
    mode: 0o600,
  });
  try {
    report(dir, rehearsal);
  } catch (error) {
    unlinkSync(join(folder, name));
    throw error;
  }
}
export function report(dir = story, rehearsal = false) {
  const folder = join(dir, "smoke-tests");
  const lines = [rehearsal ? "# Rehearsal only" : "# Launcher smoke tests", ""];
  mkdirSync(folder, { recursive: true, mode: 0o700 });
  for (const platform of ["darwin", "win32"]) {
    lines.push("## " + (platform === "darwin" ? "Mac" : "Windows"), "");
    let count = 0;
    for (const file of readdirSync(folder).sort()) {
      if (!/^[a-f0-9-]{36}\.json$/.test(file)) continue;
      const record = JSON.parse(readFileSync(join(folder, file), "utf8"));
      if (
        record.mode !== (rehearsal ? "rehearsal" : "participant") ||
        record.platform !== platform
      )
        continue;
      const key = scenarioKey(record.scenario ?? "gain");
      const scenario = scenarios[key];
      const a = validate(record.answers, key);
      assert(
        typeof record.os === "string" && /^[a-zA-Z0-9. -]+$/.test(record.os),
      );
      lines.push(
        "### " +
          scenario.title +
          " · Session " +
          ++count +
          " · OS " +
          record.os,
        "",
        "| Step | Worked | Understood |",
        "| --- | --- | --- |",
      );
      scenario.checks.forEach(([title], i) =>
        lines.push(
          "| " +
            title +
            " | " +
            a["worked" + i] +
            " | " +
            a["understood" + i] +
            " |",
        ),
      );
      lines.push("");
    }
    if (!count) lines.push("Pending", "");
  }
  const temp = join(dir, randomUUID() + ".tmp");
  writeFileSync(temp, lines.join("\n"), { mode: 0o600 });
  renameSync(temp, join(dir, "smoke-tests.md"));
}
if (import.meta.main) report();
