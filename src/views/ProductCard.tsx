import { ApplicationArtwork } from "./ApplicationArtwork";
import { useLayoutEffect, useRef, useState } from "react";
import {
  ArrowLeft,
  ChevronRight,
  Download,
  Play,
  AppWindow,
  Settings,
  Trash2,
} from "lucide-react";
import type { Account, Operation } from "../bridge/models";
import { canChangeRelease } from "../bridge/catalog";
import { Button } from "../components/ui/button";
import { Online } from "./Online";
import { GameArtwork } from "./GameArtwork";
import { PluginArtwork } from "./PluginArtwork";
import { useLiveActions } from "./LiveActions";
import {
  includesBeta,
  mb,
  PluginLocation,
  ReleaseReview,
  releases,
  saveBeta,
  VersionPicker,
  type LiveProduct,
  type Review,
  type Send,
} from "./ReleaseReview";

type Face = "front" | "settings" | "more";

function Preferences({
  product: p,
  send,
  disabled,
}: {
  product: LiveProduct;
  send: Send;
  disabled: boolean;
}) {
  const policy = p.source === "games" ? p.details.policy : p.details.state;
  const available = p.details.versions.some(
    (v) => !("compatible" in v) || v.compatible,
  );
  const save = (setting: "pin" | "auto", enabled: boolean) =>
    send(
      p.source === "games"
        ? { action: "gameSetting", id: p.details.id, setting, enabled }
        : { action: "pluginSetting", id: p.details.id, setting, enabled },
      "Saving preference…",
    );
  return (
    <fieldset className="card-preferences" disabled={disabled}>
      <legend className="sr-only">{p.name} update settings</legend>
      {available && (
        <label>
          <input
            type="checkbox"
            checked={!!includesBeta(p)}
            onChange={(e) => void saveBeta(p, e.currentTarget.checked, send)}
          />{" "}
          Include prereleases
        </label>
      )}
      {(available || p.source === "games") && (
        <>
          <label>
            <input
              type="checkbox"
              checked={!!policy?.auto}
              onChange={(e) => void save("auto", e.currentTarget.checked)}
            />{" "}
            Automatically update stable releases
          </label>
          <label>
            <input
              type="checkbox"
              checked={!!policy?.pin}
              onChange={(e) => void save("pin", e.currentTarget.checked)}
            />{" "}
            Pin installed version
          </label>
          {policy?.pin && <small>Unpin to resume updates.</small>}
          {p.source === "plugins" && policy?.auto && !policy.pin && (
            <small>Requires a stable build verified in {p.details.host}.</small>
          )}
        </>
      )}
    </fieldset>
  );
}

export function ProductCard({
  product: p,
  account,
  open,
  detail,
  busy,
  operation,
  downloads,
  send,
}: {
  product: LiveProduct;
  account?: Account;
  open: () => void;
  detail: boolean;
  busy: boolean;
  operation?: Operation;
  downloads: () => void;
  send: Send;
}) {
  const [face, setFace] = useState<Face>("front");
  const [choice, select] = useState("");
  const [review, ask] = useState<Review>();
  const stopOnline = useRef<() => void>(null);
  function playLocal() {
    stopOnline.current?.();
    return send(
      { action: "play", id: p.details.id },
      "Verifying and starting " + p.name + "…",
    );
  }
  const gear = useRef<HTMLButtonElement>(null);
  const done = useRef<HTMLButtonElement>(null);
  const more = useRef<HTMLButtonElement>(null);
  const back = useRef<HTMLButtonElement>(null);
  const primary = useRef<HTMLButtonElement>(null);
  const previous = useRef<Face>("front");
  const live = useLiveActions({
    product: p,
    operation,
    disabled: busy,
    downloads,
  });
  const block = busy || live.running;
  const application = p.category === "application";
  const plugin = p.source === "plugins" ? p.details : null;
  const installed = p.installed;
  const flipped = !!installed && face !== "front";
  const pinned =
    plugin?.state.pin || (p.source === "games" && p.details.policy?.pin);
  const versions = releases(p);
  const unavailable = !p.details.versions.some(
    (v) => !("compatible" in v) || v.compatible,
  );
  const first = versions[0];
  const adopt = plugin?.versions.find((v) => v.digest === plugin.adopt);
  const backup =
    plugin?.versions.find((v) => v.digest === plugin.state.backup) ??
    plugin?.offlineBackup;
  const blocked = block || !!operation || !!plugin?.conflict || !p.review;
  const canPlay =
    !block &&
    p.actions.includes("launch") &&
    (!operation ||
      ["queued", "downloading", "paused", "waiting", "failed"].includes(
        operation.phase,
      ));

  // The normal update is independent of the version selected on the back.
  const update =
    installed &&
    !pinned &&
    versions.find(
      (v) =>
        v.tag !== installed &&
        p.releases.some(
          (r) => r.version === v.tag && r.action === "update" && !r.reason,
        ),
    );
  const selected = versions.find(
    (v) => v.tag === choice && v.tag !== installed,
  );
  const action = p.releases.find(
    (r) => r.version === selected?.tag && r.action !== "restore",
  )?.action;

  function show(next: Face) {
    if (next === "front") select("");
    setFace(next);
  }
  useLayoutEffect(() => {
    if (!installed && face !== "front") {
      show("front");
      return;
    }
    if (previous.current === face) return;
    const focus =
      face === "front"
        ? (gear.current ?? primary.current)
        : face === "more"
          ? back.current
          : previous.current === "more"
            ? more.current
            : done.current;
    focus?.focus({ preventScroll: true });
    previous.current = face;
  }, [face, installed]);

  const status = live.message && (
    <div className="card-message">{live.message}</div>
  );
  return (
    <>
      <article
        className="preview-game"
        data-unavailable={unavailable}
        onKeyDown={(event) => {
          if (event.key === "Escape" && flipped && !event.defaultPrevented) {
            event.preventDefault();
            show(face === "more" ? "settings" : "front");
          }
        }}
      >
        <div className="card-turn">
          <div
            className="card-face card-front"
            inert={flipped}
            aria-hidden={flipped}
          >
            <div className="card-art">
              {plugin ? (
                <PluginArtwork id={plugin.id} />
              ) : application ? (
                <ApplicationArtwork id={p.details.id} />
              ) : (
                <GameArtwork id={p.details.id} />
              )}
              <div className="card-icons">
                {live.favorite}
                {installed && (
                  <Button
                    size="icon"
                    variant="ghost"
                    ref={gear}
                    aria-label={p.name + " settings"}
                    onClick={() => show("settings")}
                  >
                    <Settings size={19} />
                  </Button>
                )}
              </div>
            </div>
            <div
              className={
                detail && installed && !plugin
                  ? "card-copy self-stretch"
                  : "card-copy"
              }
            >
              <div className="eyebrow text-primary">
                {plugin && "VST3 · "}
                {application &&
                  (p.details.genre ? "Application · " : "Application")}
                {p.details.genre}
              </div>
              {detail ? (
                <h1>{p.name}</h1>
              ) : (
                <h2>
                  <button
                    className="hover:underline text-left"
                    data-details={p.id}
                    onClick={open}
                  >
                    {p.name}
                  </button>
                </h2>
              )}
              <p className="text-sm text-zinc-300 grow">
                {p.details.description}
              </p>
              {p.details.note && <p role="status">{p.details.note}</p>}
              {plugin?.conflict && (
                <p role="alert" className="text-amber-200">
                  {plugin.conflict}
                </p>
              )}
              {installed ? (
                <p className="card-meta installed">
                  Installed · {installed}
                  {pinned ? " · Pinned" : ""}
                </p>
              ) : adopt ? (
                <p className="card-meta">Verified local copy · {adopt.tag}</p>
              ) : (
                !unavailable && (
                  <p className="card-meta">
                    {first
                      ? mb(first.size) +
                        " download" +
                        (first.beta ? " · Prerelease" : "")
                      : "Prerelease only"}
                  </p>
                )
              )}
              {unavailable && (
                <div className="availability-message">
                  <p>No compatible version is available for {p.details.os}.</p>
                  {plugin?.versions[0] && (
                    <p>
                      {plugin.versions[0].hold ||
                        "Requires " +
                          plugin.os +
                          " " +
                          plugin.versions[0].minimum +
                          " or later."}
                    </p>
                  )}
                </div>
              )}
              {!flipped && status}
              {live.progress && (
                <div className="card-buttons">{live.progress}</div>
              )}
              {!flipped &&
                installed &&
                !operation &&
                p.source === "games" &&
                !application &&
                p.details.connect &&
                p.actions.includes("launch") && (
                  <fieldset disabled={!canPlay}>
                    <Online
                      ref={stopOnline}
                      key={installed}
                      game={p.details.id}
                      signed={
                        account?.status === "signedIn" ||
                        account?.status === "saved"
                      }
                    />
                  </fieldset>
                )}
              <div className="card-buttons">
                {installed && !plugin && (
                  <Button disabled={!canPlay} onClick={() => void playLocal()}>
                    {application ? <AppWindow size={16} /> : <Play size={16} />}
                    {application ? "Launch" : "Play"}
                  </Button>
                )}
                {update && update.digest !== p.declined && !operation && (
                  <Button
                    variant={plugin ? "default" : "outline"}
                    disabled={blocked}
                    onClick={() => ask({ action: "update", version: update })}
                  >
                    <Download size={16} />
                    Update
                  </Button>
                )}
                {adopt && !installed && (
                  <Button
                    ref={primary}
                    disabled={blocked || !adopt.compatible}
                    onClick={() => ask({ action: "adopt", version: adopt })}
                  >
                    Adopt {adopt.tag}
                  </Button>
                )}
                {!installed &&
                  !adopt &&
                  (!unavailable || !!plugin?.versions.length) &&
                  !operation && (
                    <Button
                      ref={primary}
                      disabled={blocked || unavailable}
                      onClick={() => ask({ action: "install" })}
                    >
                      <Download size={16} />
                      Install
                    </Button>
                  )}
              </div>
            </div>
          </div>
          {installed && (
            <section
              className="card-face card-back"
              inert={!flipped}
              aria-hidden={!flipped}
            >
              <div className="card-heading">
                <div>
                  <div className="eyebrow text-primary">Product settings</div>
                  <h2>{p.name}</h2>
                </div>
                <Button
                  variant="outline"
                  ref={done}
                  onClick={() => show("front")}
                >
                  Done
                </Button>
              </div>
              {face === "more" ? (
                <div className="card-more">
                  <Button
                    variant="ghost"
                    ref={back}
                    onClick={() => show("settings")}
                  >
                    <ArrowLeft size={16} />
                    Back to settings
                  </Button>
                  {plugin && <PluginLocation plugin={plugin} />}
                  {live.more}
                  {backup && (
                    <Button
                      variant="outline"
                      disabled={
                        blocked ||
                        !backup.compatible ||
                        !canChangeRelease(p, backup.tag, "restore")
                      }
                      onClick={() =>
                        ask({ action: "restore", version: backup })
                      }
                    >
                      Restore {backup.tag} offline
                    </Button>
                  )}
                </div>
              ) : (
                <>
                  <div className="card-options">
                    {!unavailable ? (
                      <VersionPicker
                        product={p}
                        value={selected?.tag ?? installed}
                        choose={select}
                        disabled={blocked || !!pinned}
                      />
                    ) : (
                      <p>Installed · {installed}</p>
                    )}
                    {selected &&
                      (action === "switch" ||
                        action === "rollback" ||
                        action === "update") && (
                        <Button
                          disabled={
                            blocked ||
                            !!pinned ||
                            !canChangeRelease(p, selected.tag, "install")
                          }
                          onClick={() => ask({ action, version: selected })}
                        >
                          {action === "rollback"
                            ? "Roll back"
                            : action === "switch"
                              ? "Switch version"
                              : "Update"}
                        </Button>
                      )}
                    <Preferences
                      product={p}
                      send={send}
                      disabled={block || !!operation}
                    />
                  </div>
                  <div className="card-maintenance">
                    {live.files && (
                      <div className="card-buttons">{live.files}</div>
                    )}
                    <div className="card-links">
                      {(live.more || plugin) && (
                        <Button
                          ref={more}
                          variant="ghost"
                          onClick={() => show("more")}
                        >
                          More options
                          <ChevronRight size={15} />
                        </Button>
                      )}
                      <Button
                        variant="ghost"
                        className="card-uninstall"
                        disabled={
                          blocked || !canChangeRelease(p, installed, "remove")
                        }
                        onClick={() => ask({ action: "remove" })}
                      >
                        <Trash2 size={15} />
                        Uninstall
                      </Button>
                    </div>
                  </div>
                </>
              )}
              {flipped && status}
            </section>
          )}
        </div>
      </article>
      {live.dialog}
      {review && (
        <ReleaseReview
          product={p}
          review={review}
          busy={block || !!operation}
          send={send}
          close={() => ask(undefined)}
        />
      )}
    </>
  );
}
