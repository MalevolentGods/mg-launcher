import { useState, useEffect, useLayoutEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Copy, Ellipsis, LogOut, RefreshCw, UserPlus, X } from "lucide-react";
import { Button } from "../components/ui/button";
import { useOnlineLaunch } from "./Online";

type Friend = { id: string; name: string; state: string; invite?: string };
type List = { id: string; name: string; hosting: boolean; friends: Friend[] };
type Action =
  "list" | "add" | "accept" | "remove" | "rename" | "invite" | "dismiss";
export type Invitation =
  { join: true } | { viewGame: () => void } | { reason: string };

// Keep the badge up to date even when the dropdown or game card isn't visible.
export function useFriends(session: string | undefined, open: boolean) {
  const [list, setList] = useState<List>();
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const request = useRef<Action | null>(null);
  const seq = useRef(0);

  function clear() {
    seq.current++;
    request.current = null;
    setList(undefined);
    setError("");
    setSaving(false);
  }
  useLayoutEffect(() => {
    clear();
    return () => {
      seq.current++;
    };
  }, [session]);

  async function load(op: Action = "list", target = "") {
    // A mutation can supersede a pending refresh, never the other way around.
    if (request.current && (op === "list" || request.current !== "list"))
      return false;
    request.current = op;
    const n = ++seq.current;
    if (op !== "list") setSaving(true);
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
      if (n !== seq.current) return false;
      if (!Array.isArray(result?.friends))
        throw new Error("Invalid friends list");
      setList(result);
      setError("");
      return true;
    } catch {
      if (n === seq.current)
        setError(
          op === "list"
            ? "Couldn’t refresh friends. Try again."
            : "Couldn’t update friends. Check the friend ID and MG Connect.",
        );
      return false;
    } finally {
      if (n === seq.current) {
        request.current = null;
        setSaving(false);
      }
    }
  }

  useEffect(() => {
    if (!session) return;
    void load();
  }, [session]);
  useEffect(() => {
    if (!session) return;
    if (open) void load();
    const refresh = () => {
      if (!document.hidden) void load();
    };
    const timer = window.setInterval(refresh, open ? 20000 : 45000);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [session, open]);
  return { list, error, saving, load, clear };
}

function Avatar({ name }: { name: string }) {
  return (
    <span aria-hidden="true" className="friend-avatar">
      {name.slice(0, 1).toUpperCase()}
    </span>
  );
}

export function Friends({
  friends: { list, error, saving, load },
  invitation,
  close,
  signOut,
  accountInfo,
}: {
  friends: ReturnType<typeof useFriends>;
  invitation: Invitation;
  close: () => void;
  signOut: () => void;
  accountInfo: React.ReactNode;
}) {
  const [edit, setEdit] = useState<"add" | "rename">();
  const [text, setText] = useState("");
  const [message, say] = useState("");
  function changeForm(next?: "add" | "rename") {
    setEdit(next);
    setText(next === "rename" ? (list?.name ?? "") : "");
    say("");
  }
  const valid =
    edit === "add"
      ? /^[0-9a-f]{12}$/i.test(text)
      : /^[a-z0-9_-]{1,18}$/i.test(text);
  async function update(op: Action, id = "") {
    say("");
    if (!(await load(op, id))) return;
    if (op === "add" || op === "rename") changeForm();
    if (op !== "list")
      say(
        op === "invite"
          ? "Invitation sent for five minutes."
          : "Friends updated.",
      );
  }
  async function copyId() {
    if (!list) return;
    try {
      await navigator.clipboard.writeText(list.id);
      say("Friend ID copied.");
    } catch {
      say("Couldn’t copy. Select the ID to copy it manually.");
    }
  }
  return (
    <>
      <div className="friend-row friend-account">
        <Avatar name={list?.name || "MG"} />
        <div className="friend-label">
          <strong>{list?.name || "MG Connect"}</strong>
          {list && (
            <button
              className="friend-id"
              onClick={copyId}
              aria-label="Copy my ID"
              title="Copy my ID"
            >
              {list.id} <Copy size={13} />
            </button>
          )}
        </div>
        <Button variant="outline" onClick={signOut}>
          <LogOut size={15} /> Sign out
        </Button>
      </div>
      {edit === "rename" && accountInfo}
      {list && (
        <div className="friend-content">
          {edit !== "rename" && (
            <>
              <Invitations
                list={list}
                invitation={invitation}
                close={close}
                saving={saving}
                update={update}
              />
              <div className="friend-row friend-heading">
                <h2>Friends</h2>
                <button
                  onClick={() => changeForm(edit ? undefined : "add")}
                  aria-expanded={edit === "add"}
                >
                  <UserPlus size={16} /> Add friend
                </button>
              </div>
            </>
          )}
          {edit && (
            <form
              key={edit}
              onSubmit={(e) => {
                e.preventDefault();
                if (valid && !saving) void update(edit, text);
              }}
            >
              <label>
                {edit === "add" ? "Friend ID" : "Display name"}
                <input
                  autoFocus
                  value={text}
                  onChange={(e) => setText(e.currentTarget.value.trim())}
                  maxLength={edit === "add" ? 12 : 18}
                  placeholder={
                    edit === "add"
                      ? "12-character friend ID"
                      : "1–18 letters, numbers, _ or -"
                  }
                />
              </label>
              <Button
                variant="outline"
                type="button"
                onClick={() => changeForm()}
              >
                Cancel
              </Button>
              <Button type="submit" disabled={!valid || saving}>
                {edit === "add" ? "Send request" : "Save name"}
              </Button>
            </form>
          )}
          {edit !== "rename" && (
            <FriendList list={list} saving={saving} update={update} />
          )}
        </div>
      )}
      {!list && !error && <p role="status">Loading friends…</p>}
      {error && <p role="alert">{error}</p>}
      {message && <p role="status">{message}</p>}
      <div className="friend-row friend-footer">
        <button disabled={saving} onClick={() => void update("list")}>
          <RefreshCw size={14} /> Refresh friends
        </button>
        <button
          aria-expanded={edit === "rename"}
          onClick={() => changeForm(edit === "rename" ? undefined : "rename")}
        >
          {edit === "rename" ? "Back to friends" : "Manage profile"}
        </button>
      </div>
    </>
  );
}

type FriendActions = {
  list: List;
  saving: boolean;
  update: (op: Action, id: string) => void;
};

function Invitations({
  list,
  saving,
  update,
  invitation,
  close,
}: FriendActions & {
  invitation: Invitation;
  close: () => void;
}) {
  const launch = useOnlineLaunch("dans-grove");
  const invites = list.friends.filter((f) => f.invite);

  return (
    <>
      <h2>
        Invitations <span>{invites.length}</span>
      </h2>
      {!invites.length && <p>No pending invitations.</p>}
      {invites.map(({ id, name, invite }) => (
        <div className="friend-invitation" key={id}>
          <div className="friend-row">
            <Avatar name={name} />
            <div className="friend-label">
              <strong>{name}</strong>
              <small>
                Dan’s Grove{"viewGame" in invitation && " · Not installed"}
              </small>
            </div>
            {"join" in invitation && (
              <Button
                disabled={launch.pending || saving}
                onClick={() => void launch.run("join", invite)}
              >
                Join
              </Button>
            )}
            {"viewGame" in invitation && (
              <Button
                onClick={() => {
                  close();
                  invitation.viewGame();
                }}
              >
                View game
              </Button>
            )}
            <button
              className="friend-icon"
              disabled={saving || launch.pending}
              onClick={() => void update("dismiss", id)}
              aria-label={"Dismiss invitation from " + name}
            >
              <X size={16} />
            </button>
          </div>
          {"reason" in invitation && <p>{invitation.reason}</p>}
        </div>
      ))}
      {launch.pending && (
        <p role="status">
          Contacting MG Connect… <button onClick={launch.clear}>Cancel</button>
        </p>
      )}
      {launch.message && <p role="status">{launch.message}</p>}
    </>
  );
}

function FriendList({ list, saving, update }: FriendActions) {
  const [more, setMore] = useState("");
  const rows = list.friends.toSorted(
    (a, b) => Number(b.state === "incoming") - Number(a.state === "incoming"),
  );

  return (
    <div className="friend-list" role="group" aria-label="Friends">
      {!rows.length && <p>Add a friend using their friend ID.</p>}
      {rows.map(({ id, name, state }) => (
        <div key={id} className="friend-row">
          <Avatar name={name} />
          <div className="friend-label">
            <strong>{name}</strong>
            <small>
              {state === "incoming"
                ? "Friend request"
                : state === "sent"
                  ? "Request sent"
                  : id}
            </small>
          </div>
          {state === "incoming" ? (
            <>
              <Button
                variant="outline"
                disabled={saving}
                onClick={() => void update("accept", id)}
              >
                Accept
              </Button>
              <button
                className="friend-icon"
                disabled={saving}
                onClick={() => void update("remove", id)}
                aria-label={"Decline request from " + name}
              >
                <X size={16} />
              </button>
            </>
          ) : state === "sent" ? (
            <button disabled={saving} onClick={() => void update("remove", id)}>
              Cancel request
            </button>
          ) : (
            <>
              {more === id ? (
                <button
                  disabled={saving}
                  onClick={() => {
                    setMore("");
                    void update("remove", id);
                  }}
                >
                  Remove friend
                </button>
              ) : (
                list.hosting && (
                  <Button
                    variant="outline"
                    disabled={saving}
                    onClick={() => void update("invite", id)}
                  >
                    Invite
                  </Button>
                )
              )}
              <button
                className="friend-icon"
                aria-label={"More options for " + name}
                aria-expanded={more === id}
                onClick={() => setMore(more === id ? "" : id)}
              >
                <Ellipsis size={17} />
              </button>
            </>
          )}
        </div>
      ))}
    </div>
  );
}
