import { useState, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../components/ui/button";

type List = {
  id: string;
  name: string;
  hosting: boolean;
  friends: { id: string; name: string; state: string; invite?: string }[];
};
export function Friends({ join }: { join: (code: string) => void }) {
  const [open, toggle] = useState(false);
  const [list, set] = useState<List>();
  const [text, type] = useState("");
  const [message, say] = useState("");
  const seq = useRef(0);
  async function load(op = "list", target = "") {
    const n = ++seq.current;
    try {
      const result = await invoke<List>("dispatch", {
        request: {
          action: "connect",
          operation: "friends",
          ticket: crypto.randomUUID(),
          game: op,
          code: target,
        },
      });
      if (n !== seq.current) return;
      set(result);
      if (op !== "list") {
        say(
          op === "invite"
            ? "Invitation sent for five minutes."
            : "Friends updated.",
        );
        type("");
      }
    } catch {
      if (n === seq.current)
        say("Could not update friends. Check the friend ID and MG Connect.");
    }
  }
  useEffect(() => {
    if (open) void load();
    const timer = setInterval(
      () => {
        if (!document.hidden) void load();
      },
      open ? 20000 : 45000,
    );
    return () => {
      clearInterval(timer);
      seq.current++;
    };
  }, [open]);
  return (
    <details
      className="mg-friends"
      onToggle={(e) => toggle(e.currentTarget.open)}
    >
      <summary style={{ cursor: "pointer" }}>
        Friends &amp; invites
        {list?.friends.some((f) => f.invite || f.state === "incoming") && (
          <strong style={{ color: "#8ee0c1" }}> · New</strong>
        )}
      </summary>
      {list && (
        <>
          <p>
            {list.name} · {list.id}{" "}
            <button onClick={() => navigator.clipboard.writeText(list.id)}>
              Copy my ID
            </button>
          </p>
          <input
            aria-label="Friend ID or new name"
            style={{
              width: "100%",
              color: "inherit",
              background: "transparent",
              border: "1px solid currentColor",
              padding: 6,
            }}
            placeholder="Friend ID or new name"
            maxLength={18}
            value={text}
            onChange={(e) => type(e.target.value.trim())}
          />
          <Button
            variant="outline"
            disabled={!/^[0-9a-f]{12}$/i.test(text)}
            onClick={() => load("add", text)}
          >
            Add friend
          </Button>
          <Button
            variant="outline"
            disabled={!/^[a-z0-9_-]{1,18}$/i.test(text)}
            onClick={() => load("rename", text)}
          >
            Set name
          </Button>
          {!list.hosting && (
            <p>Host online and enter your Grove to send invites.</p>
          )}
          {list.friends.map((f) => (
            <section key={f.id} style={{ paddingBlock: 6 }}>
              <strong>{f.name}</strong> · {f.id}
              {f.state === "incoming" ? (
                <Button onClick={() => load("accept", f.id)}>
                  Accept friend
                </Button>
              ) : f.state === "sent" ? (
                " · Pending"
              ) : (
                <Button
                  disabled={!list.hosting}
                  onClick={() => load("invite", f.id)}
                >
                  Invite
                </Button>
              )}
              {f.invite && (
                <>
                  <Button onClick={() => join(f.invite!)}>Join Grove</Button>
                  <button onClick={() => load("dismiss", f.id)}>Dismiss</button>
                </>
              )}
              <button
                style={{ marginInline: 8 }}
                onClick={() => load("remove", f.id)}
              >
                {f.state === "incoming"
                  ? "Decline"
                  : f.state === "sent"
                    ? "Cancel"
                    : "Remove"}
              </button>
            </section>
          ))}
        </>
      )}
      <button onClick={() => load()}>Refresh friends</button>
      {message && <p role="status">{message}</p>}
    </details>
  );
}
