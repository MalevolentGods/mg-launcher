import { createServer } from "node:http";
import { once } from "node:events";
import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import {
  choices,
  scenarios,
  type Scenario,
  saveObservation,
} from "./observations.ts";

function page(rehearsal: boolean, nonce: string, scenario: Scenario) {
  const { title, checks } = scenarios[scenario];
  const gain = scenario === "gain";
  const rating = (key: string, label: string) =>
    `<fieldset><legend>${label}</legend>${choices.map((value) => `<label><input type="radio" name="${key}" value="${value}" ${value === "Skipped" ? "checked" : ""}><span>${value}</span></label>`).join("")}</fieldset>`;
  return `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>MG · Session controls</title>
<style nonce="${nonce}">
*{box-sizing:border-box}body{background:#111820;color:#edf3fd;font:16px/1.5 system-ui;margin:auto;max-width:760px;padding:18px}
nav:not([hidden]){display:flex;flex-wrap:wrap;gap:14px}a{color:#93e8d0}a[aria-current]{color:white;text-decoration:none;font-weight:700}h1{font-size:26px;margin:0}header{position:sticky;top:0;background:#111820;padding:12px 0;z-index:1}
article{padding:18px;background:#1c2938;border:1px solid #394959;border-radius:14px;margin:12px 0}
small,output{color:#93e8d0;font-weight:600}output{display:block;padding:6px 0}
button{border-radius:7px;font:inherit;padding:9px;border:1px solid #728194}
button{cursor:pointer;font-weight:650;background:#9be7ca;color:#10291f;margin:4px 4px 0 0}button:disabled{background:#24303c;color:#98a6b7;cursor:default}
fieldset{border:0;margin:0;padding:0;min-width:0}legend{padding:0;margin:10px 0 5px}
label{display:inline-block;position:relative}input{position:absolute;opacity:0;width:1px;height:1px}
label span{display:inline-block;background:#101923;padding:7px 12px;border:1px solid #455567;cursor:pointer}
input:checked+span{color:#101923;background:#ccd7e6;font-weight:bold}
input[value=Yes]:checked+span{background:#9be7ca}input[value=No]:checked+span{background:#ffb8ac}
input:focus-visible+span{outline:3px solid #ffd290;position:relative}
.ratings{display:grid;grid-template-columns:repeat(auto-fit,minmax(230px,1fr));gap:8px}
@media(max-height:550px){header{position:static}}
:focus-visible{outline:3px solid #ffd290}p{margin:6px 0}
</style>
<header><small>MG LAUNCHER · ${rehearsal ? "REHEARSAL ONLY" : "FACILITATOR ONLY"}</small>
<nav aria-label="Choose a smoke test">${Object.entries(scenarios)
    .map(
      ([id, item]) =>
        `<a href="?scenario=${id}" ${id === scenario ? 'aria-current="page"' : ""}>${item.title}</a>`,
    )
    .join("")}</nav>
<h1 data-scenario="${scenario}">${title} smoke test</h1>
<button id="start" disabled>Start launcher</button><button id="hold" disabled>${gain ? "Offer update + simulate busy host" : "Offer update"}</button><button id="clear" disabled ${gain ? "" : "hidden"}>Release host</button>
<output role="status">Keep this screen private. Check for the isolated test profile.</output></header>
<form autocomplete="off">
<p>Mark each result separately. Choose Skipped if you didn’t check it. Save even if a step fails.</p>
${checks.map(([title, question, expected], i) => `<article><small>0${i + 1} · ${title}</small><p><strong>${question}</strong></p><p>${expected}</p><div class="ratings">${rating("worked" + i, "Did it work?")}${rating("understood" + i, "Did they understand?")}</div></article>`).join("")}
<button id="save" disabled>Save smoke test</button></form>
<script nonce="${nonce}">${readFileSync(new URL("./panel-client.js", import.meta.url), "utf8")}</script></html>`;
}

export async function panel(
  dir: string,
  rehearsal: boolean,
  start: (scenario: Scenario) => void,
  control: (action: string) => string,
) {
  const token = "/" + randomUUID();
  const nonce = randomUUID();
  let selected: Scenario | undefined;
  const routes = new Map<string, Scenario>([[token, "gain"]]);
  for (const id of Object.keys(scenarios) as Scenario[])
    routes.set(token + "?scenario=" + id, id);
  let stage = "start";
  const server = createServer(async (req, res) => {
    const fail = (code: number) => res.writeHead(code).end();
    res.setHeader("Cache-Control", "no-store");
    res.setHeader("Referrer-Policy", "no-referrer");
    res.setHeader(
      "Content-Security-Policy",
      `default-src 'none'; script-src 'nonce-${nonce}'; style-src 'nonce-${nonce}'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'`,
    );
    const scenario = routes.get(req.url ?? "");
    if (req.headers.host !== host || !scenario) return fail(404);
    if (selected && scenario !== selected) return fail(409);
    if (req.method === "GET") {
      res
        .writeHead(200, { "Content-Type": "text/html; charset=utf-8" })
        .end(page(rehearsal, nonce, scenario));
      return;
    }
    if (
      req.method !== "POST" ||
      req.headers.origin !== "http://" + host ||
      req.headers["content-type"] !== "application/json"
    )
      return fail(403);
    try {
      let body = "";
      req.setEncoding("utf8");
      for await (const chunk of req) {
        body += chunk;
        if (body.length > 16000) return fail(413);
      }
      if (selected && selected !== scenario) return fail(409);
      const { action, data } = JSON.parse(body);
      if (action === "status") {
        res.end(stage);
        return;
      }
      if (action === "save" && ["hold", "clear", "save"].includes(stage)) {
        saveObservation(dir, rehearsal, data, scenario);
        stage = "done";
        res.end(stage);
        return;
      }
      if (action !== stage) return fail(409);
      if (stage === "start") {
        start(scenario);
        selected = scenario;
        stage = "hold";
      } else if (stage === "hold" && control("hold") === "held")
        stage = scenario === "gain" ? "clear" : "save";
      else if (stage === "clear" && control("clear") === "released")
        stage = "save";
      else return fail(409);
      res.end(stage);
    } catch {
      fail(400);
    }
  });
  server.listen(0, "127.0.0.1");
  await once(server, "listening");
  const addr = server.address();
  if (!addr || typeof addr === "string")
    throw Error("Missing loopback address");
  const host = "127.0.0.1:" + addr.port;
  return {
    url: "http://" + host + token,
    close() {
      server.closeAllConnections();
      server.close();
    },
  };
}
