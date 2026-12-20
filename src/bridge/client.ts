import { Channel, invoke } from "@tauri-apps/api/core";
export type Change =
  | { type: "favorite" | "automatic"; value: boolean }
  | { type: "pinCurrent" | "unpin" };
export type Selection = {
  components?: string[];
  rootId?: string;
  releaseId?: number;
  scope?: "user" | "system";
};
export type Action =
  "install" | "components" | "update" | "repair" | "restore" | "uninstall";
export type Request =
  | { command: "snapshot" | "openLibrary" | "refresh" | "checkLauncher" }
  | { command: "details" | "verify"; productId: string }
  | { command: "chooseRoot"; purpose: "default" | "product" }
  | { command: "setDefaultRoot"; rootId: string }
  | {
      command: "setPreference";
      productId: string;
      revision: number;
      change: Change;
    }
  | {
      command: "preview";
      productId: string;
      action: Action;
      selection: Selection;
    }
  | { command: "confirm"; quoteId: string; requestId: string }
  | {
      command: "control";
      operationId: string;
      action: "pause" | "resume" | "cancel" | "retry";
    }
  | { command: "launch" | "openFolder"; productId: string; componentId: string }
  | { command: "applyLauncher"; updateId: string };

export type Event = {
  kind:
    "libraryChanged" | "catalogStatus" | "operationChanged" | "launcherUpdate";
  sequence: number;
  revision: number;
  payload?: unknown;
};
export const request = <T>(request: Request) =>
  invoke<T>("dispatch", { request });
export function connect<T extends { revision: number }>(
  load: () => Promise<T>,
  replace: (s: T) => void,
  apply: (e: Event) => void,
) {
  let sequence = 0,
    revision = -1;
  let pending = Promise.resolve();
  function queue(work: () => Promise<void>) {
    const next = pending.then(work);
    pending = next.catch(() => {});
    return next;
  }
  async function reload() {
    const s = await load();
    revision = s.revision;
    replace(s);
  }
  return {
    reconnect: () =>
      queue(async () => {
        sequence = 0;
        await reload();
      }),
    event: (e: Event) =>
      queue(async () => {
        if (e.sequence <= sequence) return;
        if (e.sequence !== sequence + 1) await reload();
        else if (e.revision >= revision) {
          apply(e);
          revision = e.revision;
        }
        sequence = e.sequence;
      }),
  };
}
export async function subscribe(listener: (e: Event) => void) {
  const channel = new Channel<Event>();
  channel.onmessage = listener;
  await invoke("subscribe", { channel });
  return channel;
}
