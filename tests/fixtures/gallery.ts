import { existsSync, writeFileSync } from "node:fs";
export const screens = [
  "discover",
  "library",
  "empty",
  "components",
  "install",
  "settings",
  "update",
  "active",
  "downloads",
  "failed",
  "installed",
  "locations",
  "updates",
  "batch",
  "recovery",
  "recovered",
  "history",
  "offline",
  "updated",
  "partial",
  "pinned",
  "rollback",
  "uninstall",
  "damaged",
  "repair",
  "repaired",
];
const captions: Record<string, string> = {
  install: "Install preview",
  update: "Launcher update",
  active: "Downloading",
  downloads: "Paused",
  failed: "Verification failed",
  locations: "Plugin folders",
  updates: "Product updates",
  recovery: "Recovery paused",
  recovered: "Rollback complete",
  offline: "Offline library",
  batch: "Update all",
  history: "Download history",
  updated: "Updates applied",
  empty: "Empty search",
  partial: "Partial update",
  pinned: "Pinned version",
  rollback: "Restore preview",
  uninstall: "Uninstall preview",
  damaged: "Damaged files",
  repair: "Repair preview",
  repaired: "Repair verified",
};
const title = (name: string) => captions[name] ?? name;
const sizes = [
  ["review-small", "800 × 560"],
  ["review", "1152 × 768"],
];
const platforms = [
  ["darwin", "macOS"],
  ["win32", "Windows"],
];
export function gallery() {
  const sections = screens.map((name) => {
    const panels = sizes
      .flatMap(([dir, size]) =>
        platforms.map(([os, label]) => {
          const path = os + "/" + dir + "/" + name + ".png";
          const caption = label + " · " + size;
          return existsSync("artifacts/review/" + path)
            ? "<figure><figcaption>" +
                caption +
                '</figcaption><a href="' +
                path +
                '"><img loading="lazy" alt="' +
                name +
                " on " +
                caption +
                '" src="' +
                path +
                '"></a></figure>'
            : "";
        }),
      )
      .join("");
    return (
      '<section id="' +
      name +
      '"><h2>' +
      title(name) +
      "</h2><div>" +
      panels +
      "</div></section>"
    );
  });
  const nav = screens
    .map((name) => '<a href="#' + name + '">' + title(name) + "</a>")
    .join("");
  writeFileSync(
    "artifacts/review/index.html",
    `<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>MG Launcher desktop review</title>
 <style>
 body{background:#111315;color:#f3f3f3;font:16px system-ui;margin:3vw auto;padding:0 4vw;max-width:1800px}p,figcaption{color:#bec5cc}h1{font-size:clamp(28px,4vw,54px);letter-spacing:-.045em;margin-bottom:.3em}nav{position:sticky;top:0;background:#111315;padding:18px 0;display:flex;gap:10px 16px;flex-wrap:wrap;border-bottom:1px solid #45494c}nav a,h2{text-transform:capitalize}a{color:#eaff6a;text-underline-offset:5px}section{scroll-margin-top:200px;margin:40px 0 64px}div{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,450px),1fr));gap:26px}figure{margin:0}figcaption{margin-bottom:10px}img{width:100%;border:1px solid #3b4045;border-radius:8px} @media(max-width:980px){nav{position:static}section{scroll-margin-top:10px}} @media(min-width:1000px){div{grid-template-columns:1fr 1fr}}
 </style><h1>MG Launcher desktop review</h1><p>Isolated fixtures · Open any image to inspect the captured WebView at full size.</p><nav>${nav}</nav>${sections.join("")}</html>`,
  );
}
if (import.meta.main) gallery();
