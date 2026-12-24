import { useEffect, useRef, useState, useImperativeHandle } from "react";
import {
  Check,
  CircleCheck,
  Info,
  LoaderCircle,
  LogIn,
  LogOut,
  Mail,
  MailCheck,
  Play,
  RadioTower,
  RotateCcw,
  TriangleAlert,
  UserRound,
  Users,
  X,
} from "lucide-react";
import { online, type OnlineAction } from "../bridge/live";
import { Button } from "../components/ui/button";

const fieldStyle =
  "min-w-0 rounded-lg border border-white/20 bg-black/25 px-3 py-2.5 text-left text-[13px] placeholder:text-slate-400 read-only:bg-white/5 read-only:text-slate-300";
const secondaryStyle = "h-9 gap-1.5 bg-white/5 px-3 text-[13px]";
const footer =
  "mt-0.5 flex flex-wrap items-center justify-center gap-2 border-t border-white/10 pt-3";
type Notice = { text: string; warning: boolean };

export function Online({
  local,
  signed,
  ref,
}: {
  local: () => Promise<boolean>;
  signed: boolean;
  ref: React.Ref<() => void>;
}) {
  const current = useRef("");
  const [mode, setMode] = useState<"login" | "register" | "reset" | null>(null);
  const [sent, setSent] = useState(false);
  const [pending, setPending] = useState(false);
  const [message, setMessage] = useState<Notice | null>(null);
  const [retry, setRetry] = useState<"host" | "join" | null>(null);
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
    setMessage(null);
    setRetry(null);
  }
  useEffect(() => {
    return cancel;
  }, []);
  useImperativeHandle(ref, () => close);
  async function run(op: OnlineAction, form?: FormData) {
    cancel();
    const id = (current.current = crypto.randomUUID());
    setMessage(null);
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
          setMode("login");
          setSent(false);
          if (result.status === "expired")
            setMessage({
              text: "Your session has expired. Sign in again to host.",
              warning: true,
            });
          break;
        case "sent":
          setSent(true);
          break;
        case "ready":
          setMode(null);
          setSent(false);
          break;
        case "started":
          setMessage({
            warning: false,
            text:
              "Open Party (P) in your grove to " +
              (op === "host"
                ? "host and copy your invite."
                : "enter your invite code."),
          });
          break;
      }
    } catch (e) {
      if (current.current !== id) return;
      setMessage({ text: String(e), warning: true });
      if (op === "host" || op === "join") setRetry(op);
    } finally {
      if (current.current === id) {
        current.current = "";
        setPending(false);
      }
    }
  }
  const HeadingIcon = sent ? MailCheck : UserRound;
  const SubmitIcon = mode === "login" ? LogIn : sent ? Check : Mail;
  const MessageIcon = message?.warning ? TriangleAlert : Info;
  return (
    <section
      aria-label="Optional online play"
      className="grid grid-cols-1 gap-2.5 text-center text-sm"
      onKeyDown={(e) => {
        if (e.key === "Escape") close();
      }}
    >
      {!mode && !pending && (
        <div className="flex flex-wrap justify-center gap-2">
          <Button
            variant="outline"
            className="gap-1.5 px-3.5"
            onClick={() => run("host")}
          >
            <RadioTower size={16} />
            Host online
          </Button>
          <Button
            variant="outline"
            className="gap-1.5 px-3.5"
            onClick={() => run("join")}
          >
            <Users size={16} />
            Join online
          </Button>
        </div>
      )}
      {mode && (
        <form
          key={mode}
          className="grid grid-cols-1 gap-2.5"
          onSubmit={(e) => {
            e.preventDefault();
            void run(mode, new FormData(e.currentTarget));
          }}
        >
          <div className="flex items-center justify-center gap-2 text-[15px] font-bold">
            <HeadingIcon size={18} className="text-primary" /> MG Connect
          </div>
          <p className="text-[13px] text-balance text-slate-300">
            {sent
              ? "Enter the eight-digit code from your email. It expires in ten minutes."
              : mode === "login"
                ? "Sign in to host a match. You can play locally or join by invite without an account."
                : mode === "register"
                  ? "Enter your email to create an account."
                  : "Enter your email to reset your password."}
          </p>
          <input
            className={fieldStyle}
            autoFocus
            name="email"
            type="email"
            aria-label="Email"
            placeholder="Email address"
            required
            readOnly={sent}
            autoComplete="email"
          />
          {sent && (
            <input
              className={fieldStyle}
              autoFocus
              inputMode="numeric"
              autoComplete="one-time-code"
              name="code"
              aria-label="Verification code"
              pattern="[0-9]{8}"
              placeholder="Email code"
              required
            />
          )}
          {(sent || mode === "login") && (
            <input
              className={fieldStyle}
              name="password"
              type="password"
              required
              minLength={15}
              maxLength={256}
              autoComplete={sent ? "new-password" : "current-password"}
              aria-label={sent ? "New password" : "Password"}
              placeholder={sent ? "New password · 15+ characters" : "Password"}
            />
          )}
          <Button type="submit" disabled={pending}>
            <SubmitIcon size={16} />
            {mode === "login"
              ? "Sign in"
              : sent
                ? "Verify and sign in"
                : "Email me a code"}
          </Button>
          {!pending && (
            <div className="flex flex-wrap justify-center gap-x-4 gap-y-1">
              {(["login", "register", "reset"] as const)
                .filter((k) => k !== mode)
                .map((k) => (
                  <button
                    type="button"
                    className="py-1 text-xs font-semibold text-primary underline underline-offset-3 hover:text-white"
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
      {pending && (
        <p
          role="status"
          className="flex items-center justify-center gap-2 text-[13px] text-slate-300"
        >
          <LoaderCircle size={16} className="motion-safe:animate-spin" />
          Contacting MG Connect…
        </p>
      )}
      {message && (
        <p
          role="status"
          className={`flex items-center justify-center gap-2 rounded-lg border p-2.5 text-[13px] wrap-anywhere ${message.warning ? "border-amber-300/20 bg-amber-500/10 text-amber-200" : "border-white/10 bg-white/5 text-slate-200"}`}
        >
          <MessageIcon size={16} className="shrink-0" />
          {message.text}
        </p>
      )}
      {retry && (
        <Button
          variant="outline"
          className="justify-self-center"
          onClick={() => run(retry)}
        >
          <RotateCcw size={16} />
          Retry
        </Button>
      )}
      {(mode || pending || retry) && (
        <div className={footer}>
          <Button variant="outline" className={secondaryStyle} onClick={close}>
            <X size={14} /> Cancel
          </Button>
          <Button
            variant="outline"
            className={secondaryStyle}
            onClick={() => {
              void local();
            }}
          >
            <Play size={14} /> Play locally
          </Button>
        </div>
      )}
      {signed && !mode && (
        <div className={footer}>
          <p className="flex items-center gap-1.5 text-[12.5px] font-semibold text-slate-300">
            <CircleCheck size={16} className="text-primary" /> Signed in to MG
            Connect
          </p>
          <Button
            variant="outline"
            className="h-8 gap-1.5 bg-white/5 px-2 text-xs"
            aria-label="Sign out of MG Connect"
            onClick={() => {
              close();
              void run("logout");
            }}
          >
            <LogOut size={14} /> Sign out
          </Button>
        </div>
      )}
    </section>
  );
}
