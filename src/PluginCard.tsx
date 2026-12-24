import { canChangeRelease } from "./bridge/catalog";
import type { CatalogProduct } from "./bridge/models";
import { useState } from "react";
import { Button } from "./components/ui/button";
import { SlidersHorizontal } from "lucide-react";

import type { Plugin, Version } from "./bridge/models";
export type { Plugin } from "./bridge/models";
import type { PluginCommand } from "./bridge/live";
import { ReviewDialog } from "./views/Confirmation";
function Signal({ id }: { id: string }) {
  const colors: Record<string, string> = {
    lattice: "#c3fb64",
    marbls: "#ffac67",
    polyhedra: "#a39aff",
    cumulus: "#77e9df",
  };
  return (
    <svg
      aria-hidden="true"
      className="w-full"
      viewBox="0 0 320 120"
      style={{ background: "#101417", color: colors[id] }}
    >
      {Array.from({ length: 23 }, (_, i) => {
        const x = 17 + i * 13;
        if (id === "lattice")
          return (
            <g key={i}>
              {[0, 1, 2, 3, 4, 5, 6].map((j) => (
                <rect
                  key={j}
                  x={x - 5}
                  y={16 + j * 13}
                  width="10"
                  height="10"
                  rx="2"
                  fill="currentColor"
                  opacity={(i * 3 + j * 7) % 11 < 3 ? 0.9 : 0.13}
                />
              ))}
            </g>
          );
        if (id === "marbls")
          return (
            <circle
              key={i}
              cx={x}
              cy={60 + 29 * Math.sin(i * 0.84)}
              r={3 + (i % 6) * 1.8}
              fill="currentColor"
              opacity={0.35 + (i % 5) * 0.15}
            />
          );
        if (id === "polyhedra")
          return (
            <path
              key={i}
              d="M160 8 232 82 114 102 99 40Z"
              fill="none"
              stroke="currentColor"
              opacity=".65"
              transform={`translate(${(i - 11) * 7} 0) rotate(${i * 3} 160 60)`}
            />
          );
        return (
          <path
            key={i}
            d={`M0 ${32 + i * 2.4} Q65 ${-36 + i * 8} 160 ${80 - i * 2} T320 ${42 + i * 2}`}
            fill="none"
            stroke="currentColor"
            opacity=".65"
          />
        );
      })}
    </svg>
  );
}

export function PluginCard({
  plugin: p,
  busy,
  open,
  product,
  detail = false,
  actions,
  send,
}: {
  plugin: Plugin;
  busy: boolean;
  open?: () => void;
  product?: CatalogProduct;
  detail?: boolean;
  actions?: React.ReactNode;
  send: (cmd: PluginCommand, label: string) => Promise<void>;
}) {
  const [expanded, expand] = useState(detail);
  const [choice, select] = useState("");
  const [prompt, ask] = useState<{
    operation: string;
    review?: string;
    label: string;
    v: Pick<Version, "digest" | "tag">;
  }>();

  const s = p.state;
  const byDigest = (key: string | null) =>
    p.versions.find((v) => v.digest === key);
  const unavailable = !p.versions.some((v) => v.compatible);
  const installed = byDigest(s.active),
    backup = byDigest(s.backup) ?? p.offlineBackup,
    adopt = byDigest(p.adopt);
  const managed =
    installed ?? (p.installed ? { tag: p.installed, digest: s.active } : null);
  const available = p.versions.filter(
    (v) => !v.beta || s.beta || v === installed,
  );
  const target =
    available.find((v) => v.digest === choice && v.compatible) ??
    available.find((v) => v.compatible) ??
    available[0];
  const older =
    installed && p.versions.indexOf(installed) < p.versions.indexOf(target);
  const enabled = !p.conflict && !busy;
  function toggle(setting: "beta" | "pin" | "auto", label: string) {
    return (
      <label className="flex gap-2 text-sm items-center">
        <input
          type="checkbox"
          className="accent-primary"
          disabled={busy}
          checked={s[setting]}
          onChange={(e) =>
            void send(
              {
                action: "pluginSetting",
                id: p.id,
                setting,
                enabled: e.currentTarget.checked,
              },
              "Saving plugin settings…",
            )
          }
        />
        {label}
      </label>
    );
  }
  function change(
    operation: string,
    label: string,
    v: Pick<Version, "digest" | "tag">,
    disabled = false,
  ) {
    return (
      <Button
        variant={
          operation === "remove"
            ? "ghost"
            : operation === "restore"
              ? "outline"
              : "default"
        }
        disabled={
          !enabled || disabled || !canChangeRelease(product, v.tag, operation)
        }
        onClick={() => {
          ask({ operation, label, v, review: product?.review });
        }}
      >
        {label}
      </Button>
    );
  }
  const windows = p.os === "Windows";
  return (
    <article className="preview-game" data-unavailable={unavailable}>
      <Signal id={p.id} />
      <div className="p-5 flex flex-col grow gap-3">
        <div className="eyebrow text-primary">VST3 · {p.genre}</div>
        {detail ? (
          <h1>{p.title}</h1>
        ) : (
          <h2 className="text-2xl font-bold">
            {open ? (
              <button
                className="hover:underline text-left"
                data-details={"plugins:" + p.id}
                onClick={open}
              >
                {p.title}
              </button>
            ) : (
              p.title
            )}
          </h2>
        )}
        <p className="text-sm text-zinc-300 grow">{p.description}</p>
        {managed && (
          <p className="text-sm">
            Installed · {managed.tag}
            {s.pin ? " · Pinned" : ""}
          </p>
        )}
        {unavailable && (
          <p className="availability-message">
            No compatible version is available for {p.os}.
          </p>
        )}
        {p.conflict && (
          <p role="alert" className="text-sm text-amber-200 break-words">
            {p.conflict}
          </p>
        )}
        {p.note && <p role="status">{p.note}</p>}
        {target && (
          <>
            {!unavailable && (
              <select
                aria-label={p.title + " version"}
                disabled={busy}
                className="rounded-md border border-zinc-600 p-2 w-full text-sm bg-zinc-900"
                value={target.digest}
                onChange={(e) => select(e.target.value)}
              >
                {available.map((v) => (
                  <option value={v.digest} key={v.tag} disabled={!v.compatible}>
                    {v.tag}
                    {v.beta ? " · Prerelease" : ""}
                    {installed === v ? " · Installed" : ""}
                  </option>
                ))}
              </select>
            )}
            <p className="text-sm text-zinc-300">
              {p.os} {target.minimum}+ · {Math.ceil(target.size / 1048576)} MB
            </p>
            {!target.compatible && (
              <p className="text-amber-200 text-sm">
                {target.hold || "Requires a newer operating system."}
              </p>
            )}
            <p className="text-sm text-zinc-300">
              {target.results
                .map(
                  (r) =>
                    r.host +
                    " " +
                    r.hostVersion +
                    " · " +
                    r.scope +
                    " · " +
                    r.outcome +
                    " (" +
                    r.os +
                    ")",
                )
                .join(" / ") ||
                (target.hold ? "Build on hold" : "DAW testing pending")}
            </p>
            {!p.adopt &&
              target !== installed &&
              (!older || choice === target.digest) &&
              change(
                "install",
                older
                  ? "Roll back"
                  : installed
                    ? "Update"
                    : managed
                      ? "Switch version"
                      : "Install",
                target,
                !target.compatible || s.pin,
              )}
          </>
        )}
        {adopt && (
          <>
            <p className="text-sm">Verified local copy · {adopt.tag}</p>
            {change(
              "adopt",
              "Adopt " + adopt.tag,
              adopt,
              !adopt.compatible || (adopt.beta && !s.beta),
            )}
          </>
        )}
        {!unavailable && !available.length && (
          <Button
            disabled={busy}
            onClick={() =>
              void send(
                {
                  action: "pluginSetting",
                  id: p.id,
                  setting: "beta",
                  enabled: true,
                },
                "Enabling prereleases…",
              )
            }
          >
            Enable prereleases
          </Button>
        )}
        {!unavailable &&
          available.length > 0 &&
          toggle("beta", "Include prereleases")}
        {(!unavailable || managed) && (
          <Button
            variant="outline"
            aria-expanded={expanded}
            onClick={() => expand(!expanded)}
          >
            <SlidersHorizontal size={16} />
            {expanded
              ? "Hide details"
              : managed
                ? "Manage"
                : "Installation details"}
          </Button>
        )}
        {expanded && (!unavailable || managed) && (
          <>
            <p className="break-all text-xs text-zinc-300">{p.path}</p>
            <p className="text-sm">
              {windows
                ? "In Live, open Settings → Plug-Ins. If needed, select the containing VST3 folder as the VST3 custom folder and rescan."
                : "Restart or rescan VST3 plugins in OpenStudio or REAPER after changes."}
            </p>
            {managed && (
              <>
                {!unavailable && (
                  <>
                    {toggle("pin", "Pin " + managed.tag)}
                    {toggle("auto", "Automatic updates")}
                    <p className="text-xs text-zinc-400">
                      Automatic updates require a stable build verified in{" "}
                      {p.host}. Pins pause updates.
                    </p>
                  </>
                )}
                {backup &&
                  change(
                    "restore",
                    "Restore " + backup.tag + " offline",
                    backup,
                    !backup.compatible,
                  )}
              </>
            )}
            {managed && change("remove", "Uninstall", managed)}
          </>
        )}
      </div>
      {prompt && (
        <ReviewDialog
          close={() => ask(undefined)}
          action={
            <Button
              disabled={
                !enabled ||
                prompt.review !== product?.review ||
                !canChangeRelease(product, prompt.v.tag, prompt.operation) ||
                ![
                  ...p.versions.map((v) => v.digest),
                  s.active,
                  s.backup,
                ].includes(prompt.v.digest)
              }
              onClick={() => {
                ask(undefined);
                select("");
                void send(
                  {
                    action: "pluginChange",
                    id: p.id,
                    operation: prompt.operation,
                    digest: prompt.v.digest,
                  },
                  "Verifying " + p.title + "…",
                );
              }}
            >
              Confirm {prompt.label.toLowerCase()}
            </Button>
          }
        >
          <h2 id="install-title" className="text-xl font-bold">
            {prompt.label} · {p.title} {prompt.v.tag}
          </h2>
          <p className="mt-3 break-all text-sm">{p.path}</p>
          <p className="mt-3">
            {prompt.operation === "adopt"
              ? "Let MG Launcher manage this existing copy, including updates and removal. The files will stay in place."
              : prompt.operation === "remove"
                ? "Remove the verified plugin and its local backup. User presets stay in place."
                : "Unsigned build. Close your DAW and scanners before continuing. Back up projects and presets before switching versions."}
          </p>
          {(prompt.operation === "restore" || prompt.label === "Roll back") && (
            <p>The restored version will be pinned.</p>
          )}
        </ReviewDialog>
      )}
      {actions && <div className="px-5 pb-4">{actions}</div>}
    </article>
  );
}
