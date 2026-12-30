import { useEffect, useRef, useState, useImperativeHandle } from "react";
import {
  ArrowUpRight,
  LoaderCircle,
  RadioTower,
  RotateCcw,
  Ticket,
  Users,
} from "lucide-react";
import { online } from "../bridge/live";
import { Button } from "../components/ui/button";

import { Friends } from "./Friends";
type Launch = "host" | "join";
export function Online({
  game,
  signed,
  ref,
}: {
  game: string;
  signed: boolean;
  ref: React.Ref<() => void>;
}) {
  const current = useRef("");
  const [pending, setPending] = useState(false);
  const [message, report] = useState("");
  const retryCode = useRef<string | undefined>(undefined);
  const [retry, setRetry] = useState<Launch>();
  function cancel() {
    const ticket = current.current;
    current.current = "";
    if (ticket) void online("cancel", ticket).catch(() => {});
  }
  function clear() {
    cancel();
    setPending(false);
    report("");
    setRetry(undefined);
  }
  useEffect(() => cancel, []);
  useImperativeHandle(ref, () => clear);

  async function run(op: Launch, code?: string) {
    clear();
    const id = (current.current = crypto.randomUUID());
    setPending(true);
    try {
      const result = await online(op, id, code ? { game, code } : { game });
      if (current.current !== id) return;
      if (result.status === "started") {
        report(
          game === "heavy-ordnance"
            ? op === "host"
              ? "Copy the invite from the Heavy Ordnance battle lobby."
              : "Enter your invite in Heavy Ordnance."
            : code
              ? "Load your Grove to join."
              : op === "host"
                ? "Load your Grove to host. Open Party (P) to invite friends."
                : "Open Party (P) in your Grove to join a friend or enter your invite code.",
        );
      } else if (result.status === "expired" || result.status === "login") {
        report("Sign in again from MG Connect to host.");
      }
    } catch (e) {
      if (current.current === id) {
        report(String(e));
        retryCode.current = code;
        setRetry(op);
      }
    } finally {
      if (current.current === id) {
        current.current = "";
        setPending(false);
      }
    }
  }
  return (
    <section aria-label="Optional online play" className="connect-actions">
      {pending ? (
        <div role="status">
          <LoaderCircle size={16} className="motion-safe:animate-spin" />
          Contacting MG Connect…<button onClick={clear}>Cancel</button>
        </div>
      ) : signed ? (
        <div>
          <Button variant="outline" onClick={() => run("host")}>
            <RadioTower size={16} />
            Host online
          </Button>
          <Button variant="outline" onClick={() => run("join")}>
            <Users size={16} />
            Play online
          </Button>
        </div>
      ) : (
        <div>
          <Button variant="outline" onClick={() => run("join")}>
            <Ticket size={16} />
            Join by invite
            <ArrowUpRight size={14} className="ml-auto" />
          </Button>
        </div>
      )}
      {signed && game === "dans-grove" && (
        <Friends join={(code) => run("join", code)} />
      )}
      {message && (
        <p role="status">
          {message}
          {retry && (retry === "join" || signed) && (
            <button onClick={() => run(retry, retryCode.current)}>
              <RotateCcw size={13} />
              Retry
            </button>
          )}
        </p>
      )}
    </section>
  );
}
