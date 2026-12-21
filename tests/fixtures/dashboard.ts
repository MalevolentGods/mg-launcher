import {
  existsSync,
  readFileSync,
  readdirSync,
  mkdirSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { spawnSync } from "node:child_process";
import assert from "node:assert/strict";
import { screens, gallery } from "./gallery.ts";

type Run = {
  os: string;
  started: string;
  mode: string;
  fixturesOnly: boolean;
  releaseQualified: boolean;
  passed: boolean;
  metrics: Record<string, number>;
  stages: { name: string; ms: number; passed: boolean }[];
  soak?: {
    cycle: number;
    residentBytes: number;
    diskBytes: number;
    peakDiskBytes: number;
    ms: number;
  }[];
};
const platforms = ["darwin", "win32"];
const text = (s: string) =>
  s
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
const ms = (n: number) =>
  Number.isFinite(n) ? n.toLocaleString("en-US") + " ms" : "—";
const mib = (n: number) =>
  Number.isFinite(n) ? (n / 1048576).toFixed(2) + " MiB" : "—";
function read(path: string): Run {
  return JSON.parse(readFileSync(path, "utf8"));
}
export function valid(r: Run, os: string) {
  return (
    r.os === os &&
    r.mode === "full" &&
    r.fixturesOnly === true &&
    r.releaseQualified === false &&
    r.passed === true &&
    r.stages.length === 14 &&
    new Set(r.stages.map((s) => s.name)).size === 14 &&
    r.stages.every((s) => s.passed) &&
    r.metrics.soakCycles === 24 &&
    r.metrics.screenshots === screens.length * 2 &&
    r.metrics.populatedP95ms > 0
  );
}
const table = (heads: string[], rows: string[][]) =>
  '<div class="scroll"><table><thead><tr>' +
  heads.map((h) => "<th>" + h + "</th>").join("") +
  "</tr></thead><tbody>" +
  rows
    .map(
      (row) => "<tr>" + row.map((v) => "<td>" + v + "</td>").join("") + "</tr>",
    )
    .join("") +
  "</tbody></table></div>";
function card(os: string, label: string, baseline?: Run) {
  const dir = join("artifacts", "regression", os);
  const file = join(dir, "full.json");
  const run = existsSync(file) ? read(file) : null;
  const running = existsSync(join(dir, "running"));
  const pass = !!run && !running && valid(run, os);
  let body =
    "<section><h2>" +
    label +
    ' <small class="' +
    (pass ? "ok" : "bad") +
    '">' +
    (running
      ? "RUNNING"
      : !run
        ? "MISSING"
        : pass
          ? "PASS"
          : "INCOMPLETE / FAILED") +
    "</small></h2>";
  if (!run) return { pass, body: body + "No full report yet.</section>" };
  const m = run.metrics;
  body +=
    '<p><a href="../regression/' +
    os +
    '/full.json">' +
    text(run.started) +
    "</a> · " +
    run.stages.filter((s) => s.passed).length +
    " of 14 stages</p>";
  const hist = join(dir, "history");
  const history = (
    existsSync(hist)
      ? readdirSync(hist)
          .filter((n) => n.endsWith(".json"))
          .sort()
          .reverse()
          .slice(0, 10)
          .reverse()
          .map((n) => read(join(hist, n)))
      : []
  ).filter((h) => h.started !== run.started && h.os === os && h.fixturesOnly);
  const trend = (name: string, h: Run) => [
    name,
    h.passed ? "Pass" : "Failed",
    ms(h.metrics.desktopP95ms),
    ms(h.metrics.populatedP95ms),
    mib(h.metrics.populatedPeakBytes),
  ];
  body +=
    "<h3>Startup · 20 launches per profile</h3>" +
    table(
      ["Run", "Result", "Details p95", "Library p95", "Library peak"],
      [
        ...(baseline
          ? [
              [
                "Baseline",
                "Pass",
                ms(baseline.metrics.desktopP95ms),
                ms(baseline.metrics.populatedP95ms),
                mib(baseline.metrics.populatedPeakBytes),
              ],
            ]
          : []),
        ...history.map((h) => trend(text(h.started.slice(0, 16)), h)),
        trend("Current", run),
      ],
    );
  if (m.populatedP95ms)
    body +=
      "<p>Installed actions · " +
      ms(m.populatedP95ms) +
      ' of 2,000 ms advisory target</p><meter aria-label="Populated Library p95 in milliseconds" min="0" max="2000" value="' +
      Number(m.populatedP95ms) +
      '"></meter>';
  body +=
    "<h3>Reliability</h3><p>" +
    Number(m.soakCycles || 0) +
    " cycles · " +
    mib(m.soakPeakResidentBytes) +
    " sampled worker peak · " +
    mib(m.soakPeakDiskBytes) +
    " sampled disk peak</p>";
  if (run.soak?.length)
    body +=
      "<details><summary>Memory and storage samples</summary>" +
      table(
        ["Cycle", "Worker", "After removal", "Elapsed"],
        run.soak.map((s) => [
          String(Number(s.cycle)),
          mib(s.residentBytes),
          mib(s.diskBytes),
          ms(s.ms),
        ]),
      ) +
      "</details>";
  body +=
    "<details " +
    (pass ? "" : "open") +
    "><summary>Stages and local logs</summary>" +
    table(
      ["Stage", "Result", "Duration"],
      run.stages.map((s) => [
        /^[a-z-]+$/.test(s.name)
          ? '<a href="../regression/' +
            os +
            "/full-" +
            s.name +
            '.log">' +
            s.name +
            "</a>"
          : text(s.name),
        s.passed ? "Pass" : '<b class="bad">Check log</b>',
        ms(s.ms),
      ]),
    ) +
    "</details>";
  return { pass, body: body + "</section>" };
}
export function dashboard(label?: string) {
  if (label) assert(/^[\w-]+$/.test(label), "Use a local baseline name");
  const base = label && join("artifacts", "baselines", label, "runs.json");
  const previous: Run[] =
    base && existsSync(base) ? JSON.parse(readFileSync(base, "utf8")) : [];
  const cards = platforms.map((os, i) =>
    card(
      os,
      ["macOS · Apple Silicon", "Windows · Zeus"][i],
      previous.find((s) => s.os === os),
    ),
  );
  const passed = cards.every((c) => c.pass);
  let comparison = false;
  let images = "Awaiting two complete runs and a named baseline.";
  if (passed && label) {
    const check = spawnSync(
      process.execPath,
      ["tests/fixtures/compare.ts", "compare", label],
      { stdio: "inherit" },
    );
    if (check.status === 0) {
      const data = JSON.parse(
        readFileSync(
          join("artifacts", "comparisons", label, "comparison.json"),
          "utf8",
        ),
      );
      const changed: { path: string; changed: number }[] = data.screenshots
        .filter((p: { changed: number }) => p.changed > 0)
        .sort(
          (a: { changed: number }, b: { changed: number }) =>
            b.changed - a.changed,
        );
      images =
        "<strong>" +
        changed.length +
        " of " +
        data.screenshots.length +
        " changed</strong> against " +
        label +
        ' · <a href="../comparisons/' +
        label +
        '/comparison.json">Raw comparison</a>';
      for (const entry of changed) {
        const p = entry.path;
        assert(/^(darwin|win32)\/review(-small)?\/[a-z]+\.png$/.test(p));
        images +=
          "<details><summary>" +
          p +
          " · " +
          Number(entry.changed).toLocaleString("en-US") +
          ' pixels</summary><div class="grid"><img loading="lazy" alt="Baseline" src="../baselines/' +
          label +
          "/" +
          p +
          '"><img loading="lazy" alt="Current" src="../review/' +
          p +
          '"></div></details>';
      }
      comparison = true;
    } else
      images =
        "Comparison failed. Check the baseline, captures and stage logs.";
  }
  if (existsSync("artifacts/review")) gallery();
  const out = "artifacts/dashboard";
  mkdirSync(out, { recursive: true });
  writeFileSync(
    join(out, "index.html"),
    '<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>MG Launcher · Fixture regression</title><style>body{background:#101416;color:#edf3f3;margin:4vw auto;padding:0 3vw;max-width:1440px;font:16px/1.5 system-ui}h1,h2,h3{line-height:1.25}header{color:#bde879;letter-spacing:.12em;font-weight:bold}small{font-size:13px}.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,490px),1fr));gap:20px}section{min-width:0;background:#1c2429;padding:12px 24px 24px;border-radius:14px;margin:12px 0}table,meter,img{width:100%}meter{accent-color:#d6ff73}table{border-collapse:collapse;font-size:14px;font-variant-numeric:tabular-nums}td,th{text-align:left;padding:9px 5px;border-bottom:1px solid #44515a}th,p{color:#c2cfd5}summary{cursor:pointer;padding:10px 0}a,.ok{color:#ddff85}.bad{color:#ffafa5}.scroll{overflow:auto}a:focus-visible,summary:focus-visible{outline:3px solid #ffda85}</style><header>MG LAUNCHER / ISOLATED FIXTURES</header><h1>Desktop regression</h1><p>Details measures an uninstalled catalog. Library measures installed actions with backups, history and a pin. Compare memory within each platform only. A dash means no measurement.</p><main><div class="grid">' +
      cards.map((c) => c.body).join("") +
      "</div><section><h2>Screenshot review</h2>" +
      images +
      '<p><a href="../review/index.html">Open the gallery</a></p></section></main><p>Local diagnostic evidence only. Native qualification and participant acceptance remain separate.</p></html>',
  );
  console.log("Dashboard", join(out, "index.html"));
  return passed && (!label || comparison);
}
if (import.meta.main && !dashboard(process.argv[2])) process.exitCode = 1;
