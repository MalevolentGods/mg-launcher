import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  Compass,
  LibraryBig,
  RefreshCw,
  Play,
  TriangleAlert,
  Download,
} from "lucide-react";
import mark from "./mark.svg";
import { Button } from "./components/ui/button";
import "./preview.css";
import { PluginCard, type Plugin, type PluginCommand } from "./PluginCard";
import { LauncherUpdates } from "./LauncherUpdates";

type Build = {
  tag: string;
  beta: boolean;
  digest: string;
  size: number;
  disk: number;
};
type Game = {
  os: string;
  id: string;
  title: string;
  genre: string;
  description: string;
  installed: string | null;
  versions: Build[];
  enabled: boolean;
};
type Snapshot = {
  games: Game[];
  sequence: number;
  connect?: boolean;
  signedIn?: boolean;
  sent?: boolean;
};
function Account({
  snapshot,
  update,
}: {
  snapshot: Snapshot;
  update: (s: Snapshot) => void;
}) {
  const [operation, mode] = useState("login");
  const [sent, stage] = useState(false);
  const [error, fail] = useState("");
  const [pending, wait] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const logout = snapshot.signedIn;
  const verify = operation !== "login" && !logout;
  const label = logout
    ? "Sign out"
    : operation === "login"
      ? "Sign in"
      : operation === "register"
        ? "Create account"
        : "Reset password";
  return (
    <>
      <button
        className="profile"
        onClick={() => {
          stage(false);
          mode("login");
          fail("");
          dialog.current?.showModal();
        }}
      >
        {logout ? "MG · Signed in" : "MG sign in"}
      </button>
      <dialog
        ref={dialog}
        aria-label="MG account"
        onCancel={(e) => {
          if (pending) e.preventDefault();
        }}
        onClose={() => dialog.current?.querySelector("form")?.reset()}
      >
        <form
          className="grid gap-4 p-5"
          onSubmit={async (e) => {
            e.preventDefault();
            const form = e.currentTarget;
            const data = new FormData(form);
            wait(true);
            fail("");
            try {
              const result = await invoke<Snapshot>("dispatch", {
                request: {
                  action: "account",
                  operation: logout ? "logout" : operation,
                  email: data.get("email") || "",
                  password: data.get("password") || "",
                  code: data.get("code") || "",
                },
              });
              update(result);
              if (result.sent) stage(true);
              else dialog.current?.close();
            } catch (err) {
              fail(String(err));
            } finally {
              wait(false);
            }
          }}
        >
          <h2>MG account · {label}</h2>
          {logout ? (
            <p>
              Sign out of this launcher session? Existing matches can continue.
            </p>
          ) : (
            <>
              <p>
                Sign in before launching Dan’s Grove to host online. Offline
                play stays available.
              </p>
              <input
                className="rounded bg-slate-800 p-3 text-white"
                aria-label="Email"
                name="email"
                type="email"
                autoComplete="email"
                required
                readOnly={sent}
                placeholder="Email address"
              />
              {sent && (
                <>
                  <p>
                    Check your email for an eight-digit code. It expires in ten
                    minutes.
                  </p>
                  <input
                    className="rounded bg-slate-800 p-3 text-white"
                    aria-label="Email code"
                    name="code"
                    required
                    autoComplete="one-time-code"
                    pattern="[0-9]{8}"
                    placeholder="Verification code"
                  />
                </>
              )}
              {(!verify || sent) && (
                <input
                  className="rounded bg-slate-800 p-3 text-white"
                  aria-label="Password"
                  name="password"
                  type="password"
                  minLength={15}
                  maxLength={256}
                  autoComplete={verify ? "new-password" : "current-password"}
                  required
                  placeholder={
                    verify ? "New password · 15+ characters" : "Password"
                  }
                />
              )}
            </>
          )}
          {error && <p role="alert">{error}</p>}
          <button
            disabled={pending}
            className="rounded bg-teal-700 p-3 text-white"
          >
            {pending ? "Working…" : verify && !sent ? "Email me a code" : label}
          </button>
          {!logout && (
            <div className="flex gap-4">
              {Object.entries({
                login: "Sign in",
                register: "Create account",
                reset: "Forgot password?",
              })
                .filter(([key]) => key !== operation)
                .map(([key, text]) => (
                  <button
                    type="button"
                    disabled={pending}
                    key={key}
                    onClick={() => {
                      mode(key);
                      stage(false);
                      fail("");
                    }}
                  >
                    {text}
                  </button>
                ))}
            </div>
          )}
          <button
            type="button"
            disabled={pending}
            onClick={() => dialog.current?.close()}
          >
            Cancel
          </button>
        </form>
      </dialog>
    </>
  );
}
type Prompt = { game: Game; target?: Build; label: string };
type Command =
  | { action: "refresh" | "snapshot" }
  | { action: "opt"; id: string; enabled: boolean }
  | { action: "play"; id: string }
  | {
      action: "install";
      id: string;
      tag: string;
      digest: string;
      consent: true;
    }
  | { action: "uninstall"; id: string; tag: string };
const mb = (size: number) => Math.ceil(size / 1048576) + " MB";

function Artwork({ id }: { id: string }) {
  const sea = id === "aegean-cities",
    tank = id === "heavy-ordnance",
    grove = id === "dans-grove";
  const [light, dark] = sea
    ? ["#85e5dd", "#114461"]
    : tank
      ? ["#ffac62", "#7c2830"]
      : grove
        ? ["#b9e993", "#125153"]
        : ["#ac88f3", "#262052"];
  return (
    <svg aria-hidden="true" viewBox="0 0 320 150" className="w-full">
      <defs>
        <linearGradient id={id} x2="0" y2="1">
          <stop stopColor={dark} />
          <stop offset="1" stopColor={light} />
        </linearGradient>
      </defs>
      <rect width="320" height="150" fill={`url(#${id})`} />
      <circle
        cx={grove ? 234 : sea ? 225 : 88}
        cy="70"
        r={sea || grove ? 37 : 49}
        fill={tank ? "#ffda8e" : sea || grove ? "#f9f0bd" : "#cfb1fc"}
      />
      {sea ? (
        <g fill="#103748">
          <path
            opacity=".5"
            d="M0 112L65 73 113 101 187 86 225 104 283 79 320 89V121H0Z"
          />
          <path d="M0 127L80 109 111 92 153 97 205 122 320 130V150H0Z" />
          <path
            fill="#ffefd4"
            d="M57 59l61-25 61 25zM62 62h112v6H62zM61 100h114v6H61zM56 108h124v6H56z"
          />
          {[68, 87, 106, 125, 144, 161].map((x) => (
            <rect key={x} x={x} y="69" width="8" height="31" fill="#ffe0b5" />
          ))}
          <path
            stroke="#73cacf"
            strokeWidth="3"
            d="M184 124h72m-45 10h78m-102 9h48M0 134h69"
          />
        </g>
      ) : grove ? (
        <g>
          <path
            fill="#458873"
            d="M0 88Q51 58 122 85T258 81Q298 64 320 68V150H0Z"
          />
          <path fill="#226158" d="M0 84Q53 78 144 107T320 82V150H0Z" />
          <path fill="#103e3e" d="M0 111Q70 94 168 118T320 105V150H0Z" />
          <path
            fill="#102e33"
            d="M48 118Q85 107 81 81L46 54L86 72L99 34L99 78L146 52L104 91Q100 108 134 119L96 113L85 126L82 113Z"
          />
          <path
            fill="#154b42"
            d="M16 57Q14 32 48 30Q58 4 95 10Q127 4 139 28Q176 26 177 53Q168 72 133 61Q116 74 88 59Q68 69 50 61Q22 72 16 57Z"
          />
          <path
            fill="#227058"
            d="M16 57Q14 32 48 30Q58 4 95 10Q127 4 139 28Q176 26 177 53Q156 37 131 45Q110 33 90 46Q63 36 49 50Q33 46 16 57Z"
          />
          <path
            fill="#8bc969"
            d="M48 30Q58 4 95 10Q127 4 139 28Q116 16 101 25Q72 16 48 30Z"
          />
          {[
            [43, 55],
            [72, 38],
            [116, 51],
            [150, 43],
          ].map(([x, y]) => (
            <circle key={x} cx={x} cy={y} r="4" fill="#ffad62" />
          ))}
          {[
            [154, 91],
            [197, 106],
            [242, 89],
          ].map(([x, y], i) => (
            <g
              key={x}
              transform={`translate(${x} ${y})`}
              fill={["#ffdc81", "#afffea", "#e0ff90"][i]}
            >
              <path d="M0-8Q-10-9-10-16Q-2-16 0-10Q2-19 10-19Q10-9 0-8M-10 1A10 10 0 1 1 10 1Q10 11-5 14L-2 10Q-10 9-10 1Z" />
              <path
                stroke="#103e3e"
                strokeWidth="2.5"
                strokeLinecap="round"
                d="M-3 0v2m6-2v2"
              />
            </g>
          ))}
          <path
            fill="#fffbb1"
            d="M191 48l2 6 5 2-5 2-2 6-2-6-5-2 5-2ZM277 78l2 5 4 2-4 1-2 5-1-5-5-1 5-2ZM127 88l1 4 4 1-4 1-1 4-1-4-4-1 4-1Z"
          />
        </g>
      ) : tank ? (
        <g fill="#321f29">
          <path
            opacity=".5"
            d="M0 90L60 59 117 94 184 79 217 91 320 64V150H0Z"
          />
          <path d="M0 93Q54 126 160 114T320 104V150H0Z" />
          <path d="M121 98h115l-16 18h-80zM134 87h86l16 9H122zM155 85l8-16h36l13 16zM165 72l-71-29-2 6 70 29z" />
          {[146, 168, 190, 212].map((x) => (
            <circle key={x} cx={x} cy="106" r="6" fill="#995443" />
          ))}
        </g>
      ) : (
        <g>
          {Array.from({ length: 42 }, (_, i) => (
            <circle
              key={i}
              cx={(i * 107) % 320}
              cy={(i * i * 31) % 147}
              r={i % 3 === 0 ? 1.4 : 0.7}
              fill="white"
            />
          ))}
          <ellipse
            cx="88"
            cy="70"
            rx="88"
            ry="11"
            fill="none"
            stroke="#f1cdfc"
            strokeWidth="5"
            transform="rotate(-21 88 70)"
          />
          <path d="M123 113l162-79-61 61-41-4-34 21 9-20z" fill="#f8ecfa" />
          <path d="M158 93L285 34 184 94l-36 19z" fill="#4d386e" />
          <path d="M134 108l-85 42h54l46-39z" fill="#9ef7ff" />
        </g>
      )}
    </svg>
  );
}

export function Preview() {
  const [snapshot, set] = useState<Snapshot>({ games: [], sequence: 0 });
  const [filter, filterBy] = useState("All");
  const [plugins, updatePlugins] = useState<Plugin[]>([]);
  const [warning, warn] = useState("");
  async function pluginRequest(request: PluginCommand, label: string) {
    working(label);
    try {
      const result = await invoke<{ plugins: Plugin[]; warning: string }>(
        "dispatch",
        { request },
      );
      updatePlugins(result.plugins ?? []);
      warn(result.warning ?? "");
    } catch (e) {
      warn(String(e));
    } finally {
      working("");
    }
  }
  async function refresh() {
    await send({ action: "refresh" }, "Checking games…");
    await pluginRequest({ action: "pluginRefresh" }, "Checking plugins…");
  }
  const [library, showLibrary] = useState(false);
  const [busy, working] = useState("Opening library…");
  const [error, fail] = useState("");
  const [prompt, ask] = useState<Prompt | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);
  const [choices, choose] = useState<Record<string, string>>({});
  async function send(request: Command, label: string) {
    working(label);
    fail("");
    try {
      set(await invoke<Snapshot>("dispatch", { request }));
      choose({});
    } catch (e) {
      fail(String(e));
    } finally {
      working("");
    }
  }
  useEffect(() => {
    let active = true;
    async function open() {
      try {
        const cached = await invoke<Snapshot>("dispatch", {
          request: { action: "snapshot" },
        });
        if (active) {
          set(cached);
          await pluginRequest(
            { action: "pluginSnapshot" },
            "Reading installed plugins…",
          );
          await refresh();
        }
      } catch (e) {
        working("");
        fail(String(e));
      }
    }
    void open();
    return () => {
      active = false;
    };
  }, []);
  useEffect(() => {
    if (prompt) dialog.current?.showModal();
  }, [prompt]);
  useEffect(() => {
    if (busy || prompt) return;
    const timer = window.setInterval(
      () =>
        void pluginRequest({ action: "pluginRefresh" }, "Checking plugins…"),
      86400000,
    );
    return () => window.clearInterval(timer);
  }, [busy, prompt]);
  const shown = plugins.filter(
    (p) => filter !== "Games" && (!library || p.state.active),
  );
  const games =
    filter === "Plugins"
      ? []
      : snapshot.games.filter((g) => !library || g.installed);
  function confirm() {
    if (!prompt) return;
    const { game, target } = prompt;
    dialog.current?.close();
    ask(null);
    if (target)
      void send(
        {
          action: "install",
          id: game.id,
          tag: target.tag,
          digest: target.digest,
          consent: true,
        },
        "Downloading and verifying " + game.title + "…",
      );
    else if (game.installed)
      void send(
        { action: "uninstall", id: game.id, tag: game.installed },
        "Removing " + game.title + "…",
      );
  }
  return (
    <>
      <header>
        <div className="frame bar">
          <div className="brand">
            <img src={mark} width="32" alt="" />
            MG Launcher
          </div>
          <nav>
            <button
              aria-current={!library ? "page" : undefined}
              onClick={() => showLibrary(false)}
            >
              <Compass size={17} />
              Discover
            </button>
            <button
              aria-current={library ? "page" : undefined}
              onClick={() => showLibrary(true)}
            >
              <LibraryBig size={17} />
              Library
            </button>
          </nav>
          {snapshot.connect ? (
            <Account snapshot={snapshot} update={set} />
          ) : (
            <span className="profile">Developer preview</span>
          )}
        </div>
      </header>
      <main className="frame">
        <div className="title">
          <h1>{library ? "My library" : "Discover"}</h1>
          <button disabled={!!busy} className="status" onClick={refresh}>
            <RefreshCw className={busy ? "animate-spin" : ""} size={15} />
            <span role="status">{busy || "Refresh catalog"}</span>
          </button>
        </div>
        <LauncherUpdates busy={!!busy || !!prompt} working={working} />
        {error && (
          <p role="alert" className="mb-5 text-amber-200">
            {error}.{" "}
            {snapshot.sequence > 0 ? "Showing your last verified library." : ""}
          </p>
        )}
        <div
          role="group"
          aria-label="Product type"
          className="preview-filters mb-5 flex gap-2"
        >
          {["All", "Games", "Plugins"].map((f) => (
            <Button
              key={f}
              aria-pressed={filter === f}
              variant={filter === f ? "default" : "outline"}
              onClick={() => filterBy(f)}
            >
              {f}
            </Button>
          ))}
        </div>
        {warning && (
          <p role="alert" className="mb-4 text-amber-200">
            {warning}{" "}
            <button
              className="underline"
              disabled={!!busy}
              onClick={() =>
                pluginRequest({ action: "pluginRefresh" }, "Checking plugins…")
              }
            >
              Retry
            </button>
          </p>
        )}
        {!busy && !games.length && !shown.length && (
          <p>
            {library
              ? "Install a product from Discover to see it here."
              : "No products available. Refresh to try again."}
          </p>
        )}
        <div className="preview-grid">
          {games.map((g) => {
            const unavailable = !g.versions.length;
            const available = g.versions.filter((v) => g.enabled || !v.beta);
            const target =
              available.find((v) => v.tag === choices[g.id]) ?? available[0];
            const index = g.versions.findIndex((v) => v.tag === g.installed);
            const older = index >= 0 && g.versions.indexOf(target) > index;
            const label = !g.installed
              ? "Install"
              : index < 0
                ? "Switch version"
                : older
                  ? "Roll back"
                  : "Update";
            const opt = (enabled: boolean) =>
              send({ action: "opt", id: g.id, enabled }, "Saving preference…");
            return (
              <article
                className="preview-game"
                key={g.id}
                data-unavailable={unavailable}
              >
                <Artwork id={g.id} />
                <div className="p-5 flex flex-col grow gap-3">
                  <div className="eyebrow text-primary">{g.genre}</div>
                  <h2 className="text-2xl font-bold">{g.title}</h2>
                  <p className="text-sm text-zinc-300 grow">{g.description}</p>
                  {(!unavailable || g.installed) && (
                    <div className="text-sm">
                      {g.installed
                        ? "Installed · " + g.installed
                        : g.versions.length && !target
                          ? "Prerelease only"
                          : target
                            ? mb(target.size) + " download"
                            : null}
                    </div>
                  )}
                  {unavailable && (
                    <p className="availability-message">
                      No compatible version is available for {g.os}.
                    </p>
                  )}
                  {(!unavailable || g.installed) && (
                    <fieldset disabled={!!busy} className="grid gap-3">
                      {target ? (
                        <select
                          className="rounded-md border border-zinc-600 p-2 w-full text-sm bg-zinc-900"
                          aria-label={g.title + " version"}
                          value={target.tag}
                          onChange={(e) =>
                            choose({
                              ...choices,
                              [g.id]: e.currentTarget.value,
                            })
                          }
                        >
                          {available.map((v) => (
                            <option value={v.tag} key={v.tag}>
                              {v.tag}
                              {v.beta ? " · Prerelease" : ""}
                              {v.tag === g.installed ? " · Installed" : ""}
                            </option>
                          ))}
                        </select>
                      ) : null}
                      {g.installed && (
                        <Button
                          onClick={() =>
                            send(
                              { action: "play", id: g.id },
                              "Verifying and starting " + g.title + "…",
                            )
                          }
                        >
                          <Play size={15} />
                          Play
                        </Button>
                      )}
                      {target &&
                        target.tag !== g.installed &&
                        (!older || choices[g.id] === target.tag) && (
                          <Button
                            variant={g.installed ? "outline" : "default"}
                            onClick={() => ask({ game: g, target, label })}
                          >
                            <Download size={16} />
                            {label}
                          </Button>
                        )}
                      {unavailable ? null : !target ? (
                        <Button onClick={() => opt(true)}>
                          Enable prereleases
                        </Button>
                      ) : (
                        <label className="flex items-center gap-2 text-sm">
                          <input
                            className="accent-primary"
                            type="checkbox"
                            checked={g.enabled}
                            onChange={(e) => opt(e.currentTarget.checked)}
                          />
                          Include prereleases
                        </label>
                      )}
                      {g.installed && (
                        <button
                          className="text-sm text-zinc-400 hover:text-white"
                          onClick={() => ask({ game: g, label: "Uninstall" })}
                        >
                          Uninstall
                        </button>
                      )}
                    </fieldset>
                  )}
                </div>
              </article>
            );
          })}
          {shown.map((p) => (
            <PluginCard
              key={p.id}
              plugin={p}
              busy={!!busy}
              send={pluginRequest}
            />
          ))}
        </div>
        {snapshot.sequence > 0 && (
          <p className="mt-5 text-xs text-zinc-400">
            Signed catalog ·{" "}
            {new Date(snapshot.sequence * 1000).toLocaleString()} · Unsigned
            preview builds
          </p>
        )}
      </main>
      <dialog
        ref={dialog}
        aria-labelledby="preview-title"
        onCancel={() => ask(null)}
      >
        {prompt && (
          <>
            <h2 id="preview-title">
              {prompt.label} {prompt.game.title}{" "}
              {prompt.target?.tag ?? prompt.game.installed}?
            </h2>
            {prompt.target ? (
              <>
                <p className="text-amber-200 flex gap-2 items-center">
                  <TriangleAlert size={18} />
                  Unsigned {prompt.target.beta ? "prerelease" : "game"}
                </p>
                <p>
                  The catalog verifies the download. The operating system may
                  warn or block launch. Only continue if you trust this build.
                </p>
                <p>
                  {mb(prompt.target.size)} download · {mb(prompt.target.disk)}{" "}
                  installed
                </p>
                {prompt.game.installed && (
                  <p>
                    Back up your saves before switching versions. They may be
                    incompatible.
                  </p>
                )}
              </>
            ) : (
              <p>
                Remove the installed game files from this library. Saves outside
                the game folder will stay on this device.
              </p>
            )}
            <div className="flex justify-end gap-3 mt-5">
              <Button
                variant="outline"
                onClick={() => {
                  dialog.current?.close();
                  ask(null);
                }}
              >
                Cancel
              </Button>
              <Button onClick={confirm}>
                {prompt.target ? "Accept and continue" : "Uninstall"}
              </Button>
            </div>
          </>
        )}
      </dialog>
    </>
  );
}
