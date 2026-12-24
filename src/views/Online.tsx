import { useEffect, useRef, useState, useImperativeHandle } from "react";
import { online, type OnlineAction } from "../bridge/live";
import { Button } from "../components/ui/button";

export function Online({
  local,
  ref,
}: {
  local: () => Promise<void>;
  ref: React.Ref<() => void>;
}) {
  const current = useRef("");
  const [mode, setMode] = useState<"login" | "register" | "reset" | null>(null);
  const [sent, setSent] = useState(false);
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState("");
  const [retry, setRetry] = useState<"host" | "join" | null>(null);
  const [signed, setSigned] = useState(false);
  function cancel() {
    const ticket = current.current;
    current.current = "";
    if (ticket) void online("cancel", ticket).catch(() => {});
  }
  function close() {
    cancel();
    setMode(null);
    setSent(false);
    setPending(false);
    setMessage("");
    setRetry(null);
  }
  useEffect(() => {
    return cancel;
  }, []);
  useImperativeHandle(ref, () => close);
  async function run(op: OnlineAction, form?: FormData) {
    cancel();
    const id = (current.current = crypto.randomUUID());
    setMessage("");
    setRetry(null);
    setPending(true);
    try {
      const result = await online(
        op,
        id,
        form
          ? {
              email: String(form.get("email") ?? ""),
              password: String(form.get("password") ?? ""),
              code: String(form.get("code") ?? ""),
            }
          : undefined,
      );
      if (current.current !== id) return;
      switch (result.status) {
        case "expired":
        case "login":
          setSigned(false);
          setMode("login");
          setSent(false);
          if (result.status === "expired")
            setMessage("Your session has expired. Sign in again to host.");
          break;
        case "sent":
          setSent(true);
          break;
        case "ready":
          setSigned(true);
          setMode(null);
          setSent(false);
          setMessage("Signed in. Select Host online to start.");
          break;
        case "started":
          if (op === "host") setSigned(true);
          setMessage(
            "Open Party (P) in your grove to " +
              (op === "host"
                ? "host and copy your invite."
                : "enter your invite code."),
          );
          break;
      }
    } catch (e) {
      if (current.current !== id) return;
      setMessage(String(e));
      if (op === "host" || op === "join") setRetry(op);
    } finally {
      if (current.current === id) {
        current.current = "";
        setPending(false);
      }
    }
  }
  return (
    <section
      aria-label="Optional online play"
      className="grid gap-2 text-sm"
      onKeyDown={(e) => {
        if (e.key === "Escape") close();
      }}
    >
      {!mode && !pending && (
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={() => run("host")}>
            Host online
          </Button>
          <Button variant="outline" onClick={() => run("join")}>
            Join online
          </Button>
        </div>
      )}
      {mode && (
        <form
          key={mode}
          className="grid gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            void run(mode, new FormData(e.currentTarget));
          }}
        >
          <p>
            Sign in to host a Dan’s Grove match. Local play and joining by
            invite need no account.
          </p>
          <input
            className="rounded bg-zinc-800 p-2"
            name="email"
            type="email"
            aria-label="Email"
            placeholder="Email address"
            required
            readOnly={sent}
            autoComplete="email"
          />
          {sent && (
            <>
              <p>
                Check your email for an eight-digit code. It expires in ten
                minutes.
              </p>
              <input
                className="rounded bg-zinc-800 p-2"
                name="code"
                aria-label="Verification code"
                pattern="[0-9]{8}"
                placeholder="Email code"
                required
              />
            </>
          )}
          {(sent || mode === "login") && (
            <input
              className="rounded bg-zinc-800 p-2"
              name="password"
              type="password"
              required
              minLength={15}
              maxLength={256}
              autoComplete={sent ? "new-password" : "current-password"}
              aria-label="Password"
              placeholder={sent ? "New password · 15+ characters" : "Password"}
            />
          )}
          <Button type="submit" disabled={pending}>
            {mode === "login"
              ? "Sign in"
              : sent
                ? "Verify and sign in"
                : "Email me a code"}
          </Button>
          {!pending && (
            <div className="flex flex-wrap gap-3">
              {(["login", "register", "reset"] as const)
                .filter((k) => k !== mode)
                .map((k) => (
                  <button
                    type="button"
                    key={k}
                    onClick={() => {
                      close();
                      setMode(k);
                    }}
                  >
                    {k === "login"
                      ? "Sign in"
                      : k === "register"
                        ? "Create account"
                        : "Forgot password?"}
                  </button>
                ))}
            </div>
          )}
        </form>
      )}
      {pending && <p role="status">Contacting MG Connect…</p>}
      {message && <p role="status">{message}</p>}
      {retry && (
        <Button variant="outline" onClick={() => run(retry)}>
          Retry
        </Button>
      )}
      {(mode || pending || retry) && (
        <div className="flex gap-3">
          <button onClick={close}>Cancel</button>
          <button
            onClick={() => {
              close();
              void local();
            }}
          >
            Play locally
          </button>
        </div>
      )}
      {signed && (
        <button
          onClick={() => {
            close();
            setSigned(false);
            void online("logout", crypto.randomUUID()).catch(() => {});
          }}
        >
          Sign out of MG Connect
        </button>
      )}
    </section>
  );
}
