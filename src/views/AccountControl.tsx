import { useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  ChevronDown,
  LoaderCircle,
  LogOut,
  Orbit,
  RefreshCw,
  UserRound,
  X,
} from "lucide-react";
import { online } from "../bridge/live";
import type { Account } from "../bridge/models";
import { Button } from "../components/ui/button";
import { Friends, useFriends, type Invitation } from "./Friends";
import "./connect.css";

const labels = {
  unconfigured: "Unavailable",
  checking: "Checking…",
  signedIn: "Signed in",
  saved: "Session saved",
  signedOut: "Sign in",
  expired: "Sign in again",
  unavailable: "Unavailable",
};

export function AccountControl({
  account,
  invitation = { reason: "Dan’s Grove is unavailable in the catalog." },
  opening,
  refresh,
}: {
  account?: Account;
  invitation?: Invitation;
  opening: boolean;
  refresh: () => Promise<void>;
}) {
  const [panel, show] = useState<"menu" | "login">();
  const [failure, fail] = useState("");
  const [waiting, wait] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);
  const status = account?.status ?? "unconfigured";
  const loading = status === "unconfigured" && opening;
  const form = status === "signedOut" || status === "expired";
  const expires = account?.expiresAt;
  const session =
    status === "signedIn" || status === "saved"
      ? JSON.stringify([account?.email, expires])
      : undefined;
  const friends = useFriends(session, panel === "menu");
  const hasNew =
    session &&
    friends.list?.friends.some((f) => f.invite || f.state === "incoming");
  const checking = useRef(false);
  async function check() {
    if (checking.current) return;
    checking.current = true;
    wait(true);
    fail("");
    try {
      await online("status", crypto.randomUUID());
    } catch {
      fail("Couldn’t check your session. Try again.");
    } finally {
      checking.current = false;
      wait(false);
    }
  }
  useEffect(() => {
    if (status === "checking") void check();
    if (!expires || status === "checking") return;
    // Browser timers cannot span 30 days in a single timeout.
    let timer: number;
    function schedule(deadline: number) {
      const remaining = deadline - Date.now();
      if (remaining <= 0) {
        void check();
        return;
      }
      timer = window.setTimeout(
        () => schedule(deadline),
        Math.min(remaining, 2147483647),
      );
    }
    schedule(expires);
    return () => window.clearTimeout(timer);
  }, [status, expires]);
  useEffect(() => {
    if (panel !== "menu") return;
    function outside(event: PointerEvent) {
      if (!box.current?.contains(event.target as Node)) show(undefined);
    }
    function escape(event: KeyboardEvent) {
      // A completed request can remove the focused button from the menu.
      if (event.key === "Escape") close();
    }
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", escape);
    return () => {
      document.removeEventListener("pointerdown", outside);
      document.removeEventListener("keydown", escape);
    };
  }, [panel]);
  function close() {
    show(undefined);
    trigger.current?.focus({ preventScroll: true });
  }
  async function signOut() {
    fail("");
    try {
      await online("logout", crypto.randomUUID());
      friends.clear();
      close();
    } catch {
      fail("Couldn’t sign out. Please retry.");
    }
  }
  const state =
    loading || (waiting && status === "unavailable") ? "checking" : status;
  const label =
    state === "signedIn" && account?.warning ? "This run only" : labels[state];
  const accountInfo = (
    <>
      {account?.email && <p>{account.email}</p>}
      {expires && (
        <p>
          {account?.legacy ? "12-hour session · " : ""}Expires{" "}
          {new Date(expires).toLocaleString()}
        </p>
      )}
    </>
  );
  return (
    <div
      className="connect"
      ref={box}
      onBlur={(e) => {
        if (
          panel === "menu" &&
          e.relatedTarget &&
          !e.currentTarget.contains(e.relatedTarget)
        )
          show(undefined);
      }}
    >
      <button
        className="connect-trigger"
        aria-label={"MG Connect " + label + (hasNew ? " · New" : "")}
        ref={trigger}
        data-state={account?.warning ? "warning" : state}
        aria-expanded={!!panel}
        onClick={() => {
          fail("");
          show(
            panel ? undefined : form && !account?.warning ? "login" : "menu",
          );
        }}
      >
        <span className="connect-avatar">
          {session && friends.list?.name ? (
            friends.list.name.slice(0, 1).toUpperCase()
          ) : (
            <UserRound size={16} />
          )}
        </span>
        <span>
          MG Connect<small aria-live="polite">{label}</small>
        </span>
        {hasNew && !panel && <span className="connect-new">New</span>}
        <ChevronDown size={14} />
      </button>
      {panel === "menu" && (
        <div
          className={session ? "connect-menu mg-friends" : "connect-menu"}
          role="group"
          aria-label="MG Connect account"
        >
          {session ? (
            <Friends
              key={session}
              friends={friends}
              invitation={invitation}
              close={close}
              signOut={signOut}
              accountInfo={accountInfo}
            />
          ) : (
            <>
              <strong>MG Connect</strong>
              {accountInfo}
            </>
          )}
          {state === "checking" && <p role="status">Checking MG Connect…</p>}
          {state === "unconfigured" && (
            <p>Refresh the games catalog to connect.</p>
          )}
          {state === "unavailable" && !account?.warning && (
            <p>
              Can’t verify your saved session. You can still play locally or
              join by invite.
            </p>
          )}
          {status === "saved" && <p>Hosting will confirm this session.</p>}
          {(failure || account?.warning) && (
            <p role="alert">{failure || account?.warning}</p>
          )}
          {state === "unconfigured" && (
            <Button variant="outline" onClick={refresh}>
              <RefreshCw size={15} />
              Refresh catalog
            </Button>
          )}
          {(state === "unavailable" || (failure && !session)) && (
            <Button variant="outline" disabled={waiting} onClick={check}>
              <RefreshCw size={15} />
              Retry
            </Button>
          )}
          {form && (
            <Button onClick={() => show("login")}>{labels[status]}</Button>
          )}
          {!session &&
            status !== "unconfigured" &&
            (!form || account?.warning) && (
              <Button variant="outline" onClick={signOut}>
                <LogOut size={15} />
                Sign out
              </Button>
            )}
        </div>
      )}
      {panel === "login" && form && (
        <Login expired={status === "expired"} close={close} />
      )}
    </div>
  );
}

type Mode = "login" | "register" | "reset";
const titles = {
  login: "Sign in",
  register: "Create account",
  reset: "Reset password",
};
function Login({ expired, close }: { expired: boolean; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const current = useRef("");
  const [mode, change] = useState<Mode>("login");
  const [sent, setSent] = useState(false);
  const [pending, wait] = useState(false);
  const [message, report] = useState("");
  const [remember, setRemember] = useState(true);
  useLayoutEffect(() => {
    const el = dialog.current!;
    el.showModal?.();
    return () => {
      el.close?.();
      const id = current.current;
      current.current = "";
      if (id) void online("cancel", id).catch(() => {});
    };
  }, []);
  useLayoutEffect(() => {
    dialog.current
      ?.querySelector<HTMLInputElement>(
        sent ? '[name="code"]' : '[name="email"]',
      )
      ?.focus();
  }, [mode, sent]);
  function switchTo(next: Mode) {
    change(next);
    setSent(false);
    report("");
  }
  async function submit(data: FormData) {
    if (current.current) return;
    const password = String(data.get("password") ?? "");
    if (
      sent &&
      ([...password].length < 8 ||
        !/[0-9]/.test(password) ||
        !/[\p{P}\p{S}]/u.test(password))
    ) {
      report(
        "Use 8 to 256 characters, including a number and a special character.",
      );
      return;
    }
    const id = (current.current = crypto.randomUUID());
    wait(true);
    report("");
    try {
      const result = await online(mode, id, {
        email: String(data.get("email") ?? ""),
        password,
        code: String(data.get("code") ?? ""),
        remember,
      });
      if (current.current !== id) return;
      if (result.status === "ready") {
        current.current = "";
        close();
      } else if (result.status === "sent") setSent(true);
      else report("Couldn’t complete sign-in. Please retry.");
    } catch (e) {
      if (current.current === id) report(String(e));
    } finally {
      if (current.current === id) {
        current.current = "";
        wait(false);
      }
    }
  }
  const login = mode === "login";
  const description = sent
    ? "Enter the eight-digit code from your email. It expires in ten minutes."
    : login
      ? expired
        ? "Your session expired. Sign in again to host, or join by invite without an account."
        : "Sign in to host online games. You can still join by invite without an account."
      : mode === "register"
        ? "Enter your email to create an account."
        : "We’ll send a reset code to your email.";
  return (
    <dialog
      ref={dialog}
      className="connect-dialog"
      aria-labelledby="connect-title"
      open={
        typeof HTMLDialogElement.prototype.showModal !== "function" || undefined
      }
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          close();
        }
      }}
    >
      <div className="connect-heading">
        <Orbit size={22} />
        MG Connect
      </div>
      <button className="connect-close" aria-label="Close" onClick={close}>
        <X size={18} />
      </button>
      <h2 id="connect-title">{sent ? "Check your email" : titles[mode]}</h2>
      <p>{description}</p>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void submit(new FormData(event.currentTarget));
        }}
      >
        <label>
          Email address
          <input
            name="email"
            type="email"
            required
            readOnly={sent || pending}
            autoComplete="email"
            maxLength={254}
          />
        </label>
        {sent && (
          <label>
            Verification code
            <input
              name="code"
              required
              inputMode="numeric"
              autoComplete="one-time-code"
              pattern="[0-9]{8}"
              maxLength={8}
              readOnly={pending}
            />
          </label>
        )}
        {(sent || login) && (
          <>
            <label>
              {sent ? "New password" : "Password"}
              <input
                name="password"
                type="password"
                required
                maxLength={256}
                readOnly={pending}
                aria-describedby={sent ? "password-help" : undefined}
                autoComplete={sent ? "new-password" : "current-password"}
              />
            </label>
            {sent && (
              <small id="password-help">
                8+ characters with a number and a special character (e.g. ! or
                #).
              </small>
            )}
            <div className="connect-options">
              <label>
                <input
                  type="checkbox"
                  checked={remember}
                  disabled={pending}
                  onChange={(e) => setRemember(e.target.checked)}
                />
                Keep me signed in
              </label>
              {login && (
                <button
                  type="button"
                  disabled={pending}
                  onClick={() => switchTo("reset")}
                >
                  Forgot password?
                </button>
              )}
            </div>
          </>
        )}
        {message && <p role="alert">{message}</p>}
        <Button type="submit" disabled={pending}>
          {pending ? (
            <>
              <LoaderCircle size={16} className="motion-safe:animate-spin" />
              Contacting MG Connect…
            </>
          ) : sent ? (
            "Verify and sign in"
          ) : login ? (
            "Sign in"
          ) : (
            "Email me a code"
          )}
        </Button>
        <button
          type="button"
          className="connect-link"
          disabled={pending}
          onClick={() => switchTo(login ? "register" : "login")}
        >
          {login ? "Create account" : "Back to sign in"}
        </button>
      </form>
    </dialog>
  );
}
