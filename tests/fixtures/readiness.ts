import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync, lstatSync } from "node:fs";

// Presence is only a prerequisite. A human still reviews signatures, provenance,
// uncoached answers and matching candidate revisions before any release.
const evidence = [
  "artifacts/story/upgrade-pair.json",
  "artifacts/story/candidate.json",
  "artifacts/story/usability.md",
  "artifacts/story/us2-hosts.md",
  "artifacts/story/us2-reaper.md",
  "artifacts/qualification/macos.md",
  "artifacts/qualification/windows.md",
];
const scopes = [
  "Mac native pilot",
  "Windows native pilot",
  "Game",
  "Utility",
  "Audio product",
  "Catalog registration and signing",
  "Launcher binary and updater signing",
];
// This checks the scope of the evidence register, never the quality of the evidence.
export function coverage(spec: string, review: string) {
  const scenarios: string[] = [];
  let story = "";
  for (const line of spec.split(/\r?\n/)) {
    if (line.startsWith("##"))
      story = line.match(/^### User Story (\d+) /)?.[1] ?? "";
    const number = line.match(/^(\d+)\. \*\*Given\*\*/)?.[1];
    if (story && number) scenarios.push(story + "." + number);
  }
  const definitions = [...spec.matchAll(/^- \*\*((?:FR|SC)-\d{3})\*\*/gm)].map(
    (m) => m[1],
  );
  const expected = [...scenarios, ...definitions];
  const rows = review
    .split(/\r?\n/)
    .filter((line) => /^\| (?:\d+\.|FR-|SC-)/.test(line));
  const actual = rows.flatMap((line) => {
    const cells = line
      .split("|")
      .slice(1, -1)
      .map((s) => s.trim());
    const columns = cells[0]?.startsWith("FR-")
      ? 4
      : cells[0]?.startsWith("SC-")
        ? 2
        : 3;
    return cells.length === columns && cells.every(Boolean)
      ? cells[0].split(/,\s*/)
      : [];
  });
  const blockers: string[] = [];
  if (
    scenarios.length !== 28 ||
    definitions.length !== 24 ||
    new Set(expected).size !== 52
  )
    blockers.push(
      "Check specification scope against the qualification register.",
    );
  for (const id of new Set([...expected, ...actual])) {
    if (
      !expected.includes(id) ||
      actual.filter((entry) => entry === id).length !== 1
    )
      blockers.push(
        "Check missing, duplicate or unexpected qualification entry " + id,
      );
  }
  return {
    scenarios: scenarios.length,
    definitions: definitions.length,
    blockers,
  };
}

export function assess(
  tasks: string,
  pilots: string,
  decision: string,
  present: (path: string) => boolean,
) {
  const rows = [...tasks.matchAll(/^- \[([ Xx])\] (T\d{3}) (.+)$/gm)];
  const blockers: string[] = [];
  const ids = new Set(rows.map((m) => m[2]));
  if (
    rows.length !== 131 ||
    ids.size !== 131 ||
    rows.some((m) => Number(m[2].slice(1)) < 1 || Number(m[2].slice(1)) > 131)
  )
    blockers.push(
      "Incomplete or inconsistent task register. Review the 131 planned IDs.",
    );
  const open = rows
    .filter((m) => m[1] === " ")
    .map((m) => ({
      id: m[2],
      task: m[3].replace(/^(\[[^\]]+\] )+/, "").trim(),
    }));
  if (open.length)
    blockers.push(
      open.length + " implementation or qualification tasks remain open.",
    );
  const approvals = pilots
    .split(/\r?\n/)
    .filter((line) => line.startsWith("|"))
    .map((line) => line.split("|").map((v) => v.trim()));
  for (const name of scopes) {
    const matching = approvals.filter((row) => row[1] === name);
    if (matching.length !== 1 || !/^approved$/i.test(matching[0][3] ?? ""))
      blockers.push(
        name +
          (name.endsWith("native pilot")
            ? " needs an approved signer, class ID, disposable user and allowed folders."
            : " requires documented approval."),
      );
  }
  for (const path of evidence)
    if (!present(path))
      blockers.push("Missing or unusable evidence at " + path);
  if (
    !/^\*\*Release approved\.\*\*/m.test(decision) ||
    /release blocked/i.test(decision)
  )
    blockers.push("The qualification review has no unambiguous approval.");
  return {
    status: blockers.length ? "BLOCKED" : "REVIEW REQUIRED",
    completed: rows.length - open.length,
    total: rows.length,
    open,
    blockers,
  };
}
function present(path: string) {
  try {
    const meta = lstatSync(path);
    if (!meta.isFile() || meta.size === 0 || meta.size > 8 * 1024 * 1024)
      return false;
    const raw = readFileSync(path, "utf8").trim();
    if (!raw) return false;
    if (!path.endsWith(".json")) return true;
    const obj = JSON.parse(raw);
    return (
      !!obj &&
      typeof obj === "object" &&
      !Array.isArray(obj) &&
      Object.keys(obj).length > 0 &&
      obj.releaseQualified !== false
    );
  } catch {
    return false;
  }
}
function read(path: string) {
  return present(path) ? readFileSync(path, "utf8") : "";
}
if (import.meta.main) {
  const git = (...args: string[]) =>
    execFileSync("git", args, { encoding: "utf8" }).trim();
  const review = read("docs/release/qualification.md");
  const scope = coverage(read("specs/001-mg-launcher/spec.md"), review);
  const report = {
    scope,
    revision: git("rev-parse", "HEAD"),
    dirty: !!git("status", "--porcelain"),
    ...assess(
      read("specs/001-mg-launcher/tasks.md"),
      read("docs/release/pilots.md"),
      review,
      present,
    ),
  };
  if (scope.blockers.length) {
    report.status = "BLOCKED";
    report.blockers.push(...scope.blockers);
  }
  if (report.dirty) {
    report.status = "BLOCKED";
    report.blockers.push(
      "The working tree differs from the recorded revision.",
    );
  }
  const out = "artifacts/story/readiness";
  mkdirSync("artifacts/story", { recursive: true });
  const summary = [
    "# MG Launcher release readiness",
    "",
    "**" +
      report.status +
      "** · " +
      report.completed +
      " of " +
      report.total +
      " tasks checked",
    "",
    "Revision " + report.revision + (report.dirty ? " with local changes" : ""),
    "",
    "This local inventory checks the registers and evidence files. It cannot certify signatures, match candidate builds or authorize publication.",
    "",
    `Specification inventory covers ${scope.scenarios} scenarios and ${scope.definitions} requirements and outcomes. ${scope.blockers.length} mapping issues.`,
    "",
    "## Blockers",
    "",
    ...report.blockers.map((item) => "- " + item),
    "",
    "## Open tasks",
    "",
    ...report.open.map((row) => "- **" + row.id + "** " + row.task),
    "",
  ].join("\n");
  writeFileSync(out + ".md", summary);
  writeFileSync(out + ".json", JSON.stringify(report, null, 2) + "\n");
  console.log(
    summary.split("## Open tasks")[0],
    "\nFull inventory in " + out + ".md and .json",
  );
  if (process.argv.includes("--check") && report.blockers.length)
    process.exitCode = 1;
}
