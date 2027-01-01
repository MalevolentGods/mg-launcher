import { useEffect, useState } from "react";
import { TriangleAlert } from "lucide-react";
import { canChangeRelease } from "../bridge/catalog";
import type { GameCommand, PluginCommand } from "../bridge/live";
import type { Build, CatalogProduct, Plugin, Version } from "../bridge/models";
import { Button } from "../components/ui/button";
import { ReviewDialog } from "./Confirmation";

export type LiveProduct = Exclude<CatalogProduct, { source: "fixtures" }>;
export type Send = (
  request: GameCommand | PluginCommand,
  label: string,
) => Promise<boolean>;
type Release = Build | Version;
type Receipt = Pick<Build, "tag" | "digest">;
export type Review =
  | { action: "install" }
  | { action: "update" | "rollback" | "switch" | "adopt"; version: Release }
  | { action: "restore"; version: Receipt }
  | { action: "remove" };

export const mb = (size: number) => Math.ceil(size / 1048576) + " MB";
export function includesBeta(p: LiveProduct) {
  return p.source === "games" ? p.details.enabled : p.details.state.beta;
}
export function saveBeta(p: LiveProduct, enabled: boolean, send: Send) {
  return send(
    p.source === "games"
      ? { action: "opt", id: p.details.id, enabled }
      : { action: "pluginSetting", id: p.details.id, setting: "beta", enabled },
    "Saving prerelease preference…",
  );
}
export function releases(p: LiveProduct): Release[] {
  return p.details.versions.filter(
    (v) =>
      (!("compatible" in v) || v.compatible) &&
      (!v.beta || includesBeta(p) || v.tag === p.installed),
  );
}

export function VersionPicker({
  product,
  value,
  choose,
  disabled,
}: {
  product: LiveProduct;
  value: string;
  choose: (tag: string) => void;
  disabled: boolean;
}) {
  const list = releases(product);
  const missing =
    product.installed && !list.some((v) => v.tag === product.installed);
  return (
    <label className="version-picker">
      Version
      <select
        aria-label={product.name + " version"}
        value={value}
        disabled={disabled}
        onChange={(e) => choose(e.currentTarget.value)}
      >
        {missing && (
          <option value={product.installed!}>
            {product.installed} · Installed
          </option>
        )}
        {list.map((v) => (
          <option value={v.tag} key={v.digest}>
            {v.tag}
            {v.beta ? " · Prerelease" : ""}
            {v.tag === product.installed ? " · Installed" : ""}
          </option>
        ))}
      </select>
    </label>
  );
}

export function PluginLocation({ plugin }: { plugin: Plugin }) {
  return (
    <div className="plugin-location">
      <p className="eyebrow text-primary">Plugin location</p>
      <p className="break-all">{plugin.path}</p>
      <p>
        {plugin.os === "Windows"
          ? "In Live, open Settings → Plug-Ins. If needed, select the containing VST3 folder as the VST3 custom folder and rescan."
          : "Restart or rescan VST3 plugins in OpenStudio or REAPER after changes."}
      </p>
    </div>
  );
}

function BuildInfo({ version: v, os }: { version: Release; os: string }) {
  return (
    <>
      <p>
        {mb(v.size)} download · {mb(v.disk)} installed
      </p>
      {"results" in v && (
        <>
          <p>
            {os} {v.minimum}+ ·{" "}
            {v.results
              .map((r) =>
                [
                  r.host + " " + r.hostVersion,
                  r.scope,
                  r.outcome + " (" + r.os + ")",
                ].join(" · "),
              )
              .join(" / ") ||
              v.hold ||
              "DAW testing pending"}
          </p>
        </>
      )}
    </>
  );
}

const labels = {
  install: "Install",
  update: "Update",
  rollback: "Roll back",
  switch: "Switch version",
  adopt: "Adopt",
  restore: "Restore",
  remove: "Uninstall",
};

export function ReleaseReview({
  product: p,
  review,
  send,
  busy,
  close,
}: {
  product: LiveProduct;
  review: Review;
  send: Send;
  busy: boolean;
  close: () => void;
}) {
  // A review is bound to one catalog snapshot. Only a successful opt-in
  // change initiated here can start a fresh review inside the same dialog.
  const [snapshot, reset] = useState(p);
  const [choice, select] = useState(() => releases(p)[0]?.tag ?? "");
  const [waiting, waitFor] = useState<boolean>();
  const [failed, fail] = useState(false);
  const beta = includesBeta(p);
  const plugin = p.source === "plugins" ? p.details : null;
  const { action } = review;
  const first = action === "install";
  const adoption = action === "adopt";
  const uninstall = action === "remove";
  const list = releases(snapshot);
  const build = first
    ? (list.find((v) => v.tag === choice) ?? list[0])
    : uninstall || action === "restore"
      ? undefined
      : review.version;
  const target = action === "restore" ? review.version : build;
  const tag = target?.tag ?? snapshot.installed;
  const label = adoption ? "Adopt " + tag : labels[action];
  const operation =
    adoption || uninstall || action === "restore" ? action : "install";
  const hasBeta = p.details.versions.some(
    (v) => v.beta && (!("compatible" in v) || v.compatible),
  );
  const needsBeta = first
    ? !list.length
    : adoption && review.version.beta && !beta;
  const [expanded, setExpanded] = useState(needsBeta);
  const inventoryChanged =
    snapshot.details.versions.length !== p.details.versions.length ||
    snapshot.details.versions.some((v, i) => {
      const current = p.details.versions[i];
      return current?.tag !== v.tag || current.digest !== v.digest;
    });
  const changed =
    !p.review ||
    inventoryChanged ||
    snapshot.review !== p.review ||
    snapshot.installed !== p.installed ||
    snapshot.activeDigest !== p.activeDigest ||
    (action === "restore"
      ? plugin?.state.backup !== review.version.digest
      : !!target &&
        !p.details.versions.some(
          (v) => v.tag === target.tag && v.digest === target.digest,
        ));
  const valid =
    !changed &&
    !failed &&
    waiting === undefined &&
    !needsBeta &&
    !plugin?.conflict &&
    !!tag &&
    canChangeRelease(p, tag, operation);

  useEffect(() => {
    if (waiting === undefined || busy) return;
    if (
      inventoryChanged ||
      p.installed !== snapshot.installed ||
      p.activeDigest !== snapshot.activeDigest ||
      !p.review
    ) {
      waitFor(undefined);
    } else if (beta === waiting) {
      reset(p);
      waitFor(undefined);
    }
  }, [waiting, beta, p, busy, snapshot, inventoryChanged]);

  async function optIn(enabled: boolean) {
    fail(false);
    if (await saveBeta(p, enabled, send)) waitFor(enabled);
    else fail(true);
  }

  function confirm() {
    if (!valid || busy) return;
    const id = p.details.id;
    close();
    if (plugin) {
      void send(
        {
          action: "pluginChange",
          id,
          operation,
          digest: target?.digest ?? plugin.state.active,
        },
        "Verifying " + p.name + "…",
      );
    } else if (target) {
      void send(
        {
          action: "install",
          id,
          tag: target.tag,
          digest: target.digest,
          consent: true,
        },
        "Downloading and verifying " + p.name + "…",
      );
    } else if (uninstall && p.installed) {
      void send(
        { action: "uninstall", id, tag: p.installed },
        "Removing " + p.name + "…",
      );
    }
  }
  return (
    <ReviewDialog
      close={close}
      action={
        <Button disabled={busy || !valid} onClick={confirm}>
          {plugin
            ? "Confirm " + label.toLowerCase()
            : uninstall
              ? "Uninstall"
              : "Accept and continue"}
        </Button>
      }
    >
      <h2 id="install-title">
        {labels[action]} {p.name} {tag}?
      </h2>
      {(first || (adoption && review.version.beta)) && (
        <details
          className="version-options"
          open={expanded}
          onToggle={(e) => setExpanded(e.currentTarget.open)}
        >
          <summary>Version options</summary>
          {first && list.length > 0 && (
            <VersionPicker
              product={snapshot}
              value={
                choice && list.some((v) => v.tag === choice)
                  ? choice
                  : list[0].tag
              }
              choose={select}
              disabled={busy || changed || waiting !== undefined}
            />
          )}
          {hasBeta && (
            <>
              <label>
                <input
                  type="checkbox"
                  checked={beta}
                  disabled={busy || changed || waiting !== undefined}
                  onChange={(e) => void optIn(e.currentTarget.checked)}
                />{" "}
                Include prereleases
              </label>
              <small>
                This preference saves immediately, even if you cancel
                installation.
              </small>
            </>
          )}
        </details>
      )}
      {failed ? (
        <p role="alert">Could not save the preference. Try again or cancel.</p>
      ) : waiting !== undefined ? (
        <p role="status">Waiting for the updated catalog…</p>
      ) : changed ? (
        <p role="alert">This release changed. Cancel and review it again.</p>
      ) : needsBeta ? (
        <p role="status">Only a prerelease is available. Opt in to continue.</p>
      ) : (
        !valid && (
          <p role="alert">
            This action is no longer available. Cancel and review it again.
          </p>
        )
      )}
      {build && <BuildInfo version={build} os={p.details.os} />}
      {plugin ? (
        <>
          <PluginLocation plugin={plugin} />
          <p>
            {adoption
              ? "Let MG Launcher manage this existing copy, including updates and removal. The files will stay in place."
              : uninstall
                ? "Remove the verified plugin and its local backup. User presets stay in place."
                : "Unsigned build. Close your DAW and scanners before continuing. Back up projects and presets before switching versions."}
          </p>
          {(action === "restore" || action === "rollback") && (
            <p>The restored version will be pinned.</p>
          )}
        </>
      ) : uninstall ? (
        <p>
          {p.category === "application"
            ? "Remove the installed application files from this library. Documents outside the installation folder will stay on this device."
            : "Remove the installed game files from this library. Saves outside the game folder will stay on this device."}
        </p>
      ) : (
        build && (
          <>
            <p className="text-amber-200 flex gap-2 items-center">
              <TriangleAlert size={18} />
              Unsigned {build.beta ? "prerelease" : p.category}
            </p>
            <p>
              The catalog verifies the download. The operating system may warn
              or block launch. Only continue if you trust this build.
            </p>
            {p.installed && (
              <p>
                Back up your{" "}
                {p.category === "application" ? "projects" : "saves"} before
                switching versions. They may be incompatible.
              </p>
            )}
          </>
        )
      )}
    </ReviewDialog>
  );
}
