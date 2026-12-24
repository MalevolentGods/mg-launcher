import { canChangeRelease } from "../bridge/catalog";
import { Online } from "./Online";
import type { CatalogProduct } from "../bridge/models";
import { useRef, useState } from "react";
import { Play, Download } from "lucide-react";
import { Button } from "../components/ui/button";
import type { Game, Build } from "../bridge/models";
import type { GameCommand } from "../bridge/live";
export type GamePrompt = { game: Game; target?: Build; label: string };
export const mb = (size: number) => Math.ceil(size / 1048576) + " MB";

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

export function GameSettings({
  game,
  send,
  disabled,
}: {
  game: Game;
  send: (r: GameCommand, label: string) => Promise<void>;
  disabled: boolean;
}) {
  return (
    <fieldset disabled={disabled} className="grid gap-2 text-sm">
      <legend className="sr-only">{game.title} update settings</legend>
      {(["auto", "pin"] as const).map((setting) => (
        <label key={setting} className="flex items-center gap-2">
          <input
            className="accent-primary"
            type="checkbox"
            checked={!!game.policy?.[setting]}
            onChange={(e) =>
              void send(
                {
                  action: "gameSetting",
                  id: game.id,
                  setting,
                  enabled: e.currentTarget.checked,
                },
                "Saving preference…",
              )
            }
          />
          {setting === "pin"
            ? "Pin installed version"
            : "Automatically update stable releases"}
        </label>
      ))}
      {game.policy?.pin && <p>Unpin to resume updates.</p>}
    </fieldset>
  );
}

export function GameCard({
  game: g,
  send,
  busy,
  pending,
  open,
  product,
  detail = false,
  actions,
  ask,
}: {
  game: Game;
  send: (r: GameCommand, label: string) => Promise<void>;
  busy: boolean;
  pending?: string;
  open?: () => void;
  product?: CatalogProduct;
  detail?: boolean;
  actions?: React.ReactNode;
  ask: (prompt: GamePrompt) => void;
}) {
  const [selection, choose] = useState<{
    installed: Game["installed"];
    tag: string;
  }>();
  const stopOnline = useRef<() => void>(null);
  const choice =
    selection?.installed === g.installed ? selection?.tag : undefined;
  const unavailable = !g.versions.length;
  const available = g.versions.filter((v) => g.enabled || !v.beta);
  const target = available.find((v) => v.tag === choice) ?? available[0];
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

      data-unavailable={unavailable}
    >
      <Artwork id={g.id} />
      <div className="p-5 flex flex-col grow gap-3">
        <div className="eyebrow text-primary">{g.genre}</div>
        {detail ? (
          <h1>{g.title}</h1>
        ) : (
          <h2 className="text-2xl font-bold">
            {open ? (
              <button
                className="hover:underline text-left"
                data-details={"games:" + g.id}
                onClick={open}
              >
                {g.title}
              </button>
            ) : (
              g.title
            )}
          </h2>
        )}
        <p className="text-sm text-zinc-300 grow">{g.description}</p>
        {g.note && <p role="status">{g.note}</p>}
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
                disabled={!!pending}
                aria-label={g.title + " version"}
                value={target.tag}
                onChange={(e) =>
                  choose({ installed: g.installed, tag: e.currentTarget.value })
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
                disabled={
                  (pending &&
                    ![
                      "queued",
                      "downloading",
                      "paused",
                      "waiting",
                      "failed",
                    ].includes(pending)) ||
                  (product && !product.actions.includes("launch"))
                }
                onClick={() => {
                  stopOnline.current?.();
                  send(
                    { action: "play", id: g.id },
                    "Verifying and starting " + g.title + "…",
                  );
                }}
              >
                <Play size={15} />
                Play
              </Button>
            )}
            {g.connect &&
              g.id === "dans-grove" &&
              g.installed &&
              !pending &&
              (!product || product.actions.includes("launch")) && (
                <Online
                  ref={stopOnline}
                  key={g.installed}
                  local={() =>
                    send(
                      { action: "play", id: g.id },
                      "Verifying and starting " + g.title + "…",
                    )
                  }
                />
              )}
            {target &&
              target.tag !== g.installed &&
              (!older || choice === target.tag) && (
                <Button
                  disabled={
                    !!pending ||
                    !canChangeRelease(product, target.tag, "install")
                  }
                  variant={g.installed ? "outline" : "default"}
                  onClick={() => ask({ game: g, target, label })}
                >
                  <Download size={16} />
                  {label}
                </Button>
              )}
            {unavailable ? null : !target ? (
              <Button disabled={!!pending} onClick={() => opt(true)}>
                Enable prereleases
              </Button>
            ) : (
              <label className="flex items-center gap-2 text-sm">
                <input
                  className="accent-primary"
                  type="checkbox"
                  disabled={!!pending}
                  checked={g.enabled}
                  onChange={(e) => opt(e.currentTarget.checked)}
                />
                Include prereleases
              </label>
            )}
            {g.installed && (
              <GameSettings
                game={g}
                send={send}
                disabled={pending === "replacing"}
              />
            )}
            {g.installed && (
              <button
                className="text-sm text-zinc-400 hover:text-white"
                disabled={
                  !!pending ||
                  (product && !product.actions.includes("uninstall"))
                }
                onClick={() => ask({ game: g, label: "Uninstall" })}
              >
                Uninstall
              </button>
            )}
          </fieldset>
        )}
      </div>
      {actions && <div className="px-5 pb-4">{actions}</div>}
    </article>
  );
}
