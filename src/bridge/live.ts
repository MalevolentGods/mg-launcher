import { invoke } from "@tauri-apps/api/core";
export type OnlineAction =
  | "host"
  | "join"
  | "login"
  | "register"
  | "reset"
  | "cancel"
  | "logout"
  | "status";
export function online(
  operation: OnlineAction,
  ticket: string,
  fields?:
    | { email: string; password: string; code: string; remember: boolean }
    | { game: string; code?: string },
) {
  return invoke<{
    status?:
      | "ready"
      | "sent"
      | "login"
      | "expired"
      | "started"
      | "signedOut"
      | "unavailable";
  }>("dispatch", {
    request: { action: "connect", operation, ticket, ...fields },
  });
}
export type GameCommand =
  | { action: "refresh" }
  | {
      action: "gameSetting";
      id: string;
      setting: "auto" | "pin";
      enabled: boolean;
    }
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
export type PluginCommand =
  | { action: "pluginSnapshot" | "pluginRefresh" }
  | { action: "pluginSetting"; id: string; setting: string; enabled: boolean }
  | { action: "pluginChange"; id: string; operation: string; digest: string };

type LauncherCommand =
  { action: "checkLauncher" } | { action: "updateLauncher"; offer: string };
export function dispatchLive<T>(
  request: GameCommand | PluginCommand | LauncherCommand,
) {
  return invoke<T>("dispatch", { request });
}

export function enqueue(
  product: string,
  tag: string,
  digest: string,
  review: string,
  requestId = crypto.randomUUID(),
) {
  return invoke<{ operationId: string }>("dispatch", {
    request: {
      command: "enqueue",
      requestId,
      product,
      tag,
      digest,
      review,
      consent: true,
    },
  });
}
