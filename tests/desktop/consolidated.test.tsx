import {
  render,
  screen,
  within,
  waitFor,
  act,
  fireEvent,
} from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { it, expect, vi, afterEach } from "vitest";
import { FixtureLibrary } from "../../src/FixtureLibrary";
import { App } from "../../src/App";

import examples from "../fixtures/catalog-parity.json";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: class {} }));
afterEach(() => {
  vi.useRealTimers();
  vi.resetAllMocks();
});

function backend(
  install?: Promise<void>,
  operations: unknown[] = [],
  retryAt?: number,
) {
  const commands: string[] = [];
  vi.mocked(invoke).mockImplementation(async (name, args) => {
    if (name === "subscribe") return;
    const { request } = args as {
      request: { action?: string; command?: string };
    };
    const command = request.action ?? request.command!;
    commands.push(command);
    if (command === "catalogSnapshot")
      return {
        ...examples.live,
        feeds: examples.live.feeds.map((f) => ({
          ...f,
          retryAt: retryAt ?? null,
        })),
        products: examples.live.products.map((p) => ({
          ...p,
          review: "review",
        })),
        operations,
        launcherVersion: "0.1.0-preview.7",
      };
    if (command === "checkLauncher")
      return {
        current: "0.1.0-preview.7",
        update: { version: "new", notes: "A new release", offer: "signed" },
      };
    if (command === "enqueue") {
      await install;
      return { operationId: "one" };
    }
    return {};
  });
  return commands;
}
it("keeps the same catalog and updater through detail, confirmation and a live transfer", async () => {
  const user = userEvent.setup();
  let finish!: () => void;
  const commands = backend(
    new Promise<void>((resolve) => {
      finish = resolve;
    }),
  );
  render(<App />);
  const pilot = await screen.findByRole("button", { name: "Pilot" });
  await user.click(pilot);
  expect(screen.getByText("Back")).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(screen.getByRole("button", { name: "Pilot" })).toHaveFocus();
  const update = screen.getByRole("button", { name: "Update" });
  update.focus();
  await user.keyboard("{Enter}");
  expect(screen.getByText("Cancel")).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(update).toHaveFocus();
  expect(commands).not.toContain("enqueue");
  await user.click(update);
  await user.click(screen.getByText("Accept and continue"));
  await user.click(screen.getByText("Downloads"));
  expect(screen.getByText("In progress")).toBeVisible();
  expect(screen.queryByRole("progressbar")).toBeNull();
  expect(screen.queryByText("Pause")).toBeNull();
  expect(screen.getByText("Update and restart")).toBeDisabled();
  await act(async () => finish());
  expect(commands.filter((c) => c === "enqueue")).toHaveLength(1);
  expect(screen.queryByText("Installation completed.")).toBeNull();
  await user.click(screen.getByText("Settings"));
  expect(screen.getByText("MG Launcher 0.1.0-preview.7")).toBeVisible();
  expect(screen.queryByText("Plugins/Filter.vst3")).toBeNull();
  expect(screen.queryByText(/Update all/)).toBeNull();
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(screen.getByRole("heading", { name: "Catalog" })).toBeVisible();
  await user.click(screen.getByText("Library"));
  expect(screen.queryByText("Filter")).toBeNull();
  expect(screen.getByRole("button", { name: "Archive" })).toBeVisible();
  expect(screen.getByText("A new release")).toBeVisible();
  expect(commands.filter((c) => c === "checkLauncher")).toHaveLength(1);
  expect(commands.filter((c) => c === "pluginSnapshot")).toHaveLength(1);
});
it("uses independent six-hour and daily timers without remounting across pages", async () => {
  vi.useFakeTimers();
  const commands = backend();
  const { unmount } = render(<App />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
  for (const name of ["Library", "Settings", "Downloads", "Discover"])
    fireEvent.click(screen.getByText(name));
  await act(async () => {
    await vi.advanceTimersByTimeAsync(86400000);
  });
  expect(commands.filter((c) => c === "checkLauncher")).toHaveLength(5);
  expect(commands.filter((c) => c === "pluginRefresh")).toHaveLength(2);
  expect(commands.filter((c) => c === "refresh")).toHaveLength(2);
  const n = commands.length;
  unmount();
  await vi.advanceTimersByTimeAsync(86400000);
  expect(commands).toHaveLength(n);
});
it("routes native fixture snapshots to the same four-page navigation and real controls", async () => {
  vi.mocked(invoke).mockImplementation(async (name) =>
    name === "subscribe" ? undefined : examples.fixture,
  );
  const user = userEvent.setup();
  render(<FixtureLibrary />);
  await screen.findByText("Score");
  const nav = within(screen.getByRole("navigation"));
  expect(nav.getAllByRole("button")).toHaveLength(4);
  await user.click(nav.getByText("Downloads"));
  await user.click(screen.getByText("Resume"));
  await waitFor(() =>
    expect(invoke).toHaveBeenCalledWith("dispatch", {
      request: { command: "control", operationId: "first", action: "resume" },
    }),
  );
});

it("invalidates consent when a catalog event replaces the selected archive", async () => {
  const user = userEvent.setup();
  const snapshot = {
    ...structuredClone(examples.live),
    products: structuredClone(examples.live.products).map((p) => ({
      ...p,
      review: "signed",
    })),
    launcherVersion: "0.1.0-preview.7",
  };
  let channel!: { onmessage: (event: unknown) => void };
  vi.mocked(invoke).mockImplementation(async (name, args) => {
    if (name === "subscribe") {
      channel = (args as { channel: typeof channel }).channel;
      return;
    }
    const { request } = args as {
      request: { command?: string; action?: string };
    };
    if (request.command === "catalogSnapshot") return structuredClone(snapshot);
    if (request.action === "checkLauncher") throw new Error("Offline");
    return {};
  });
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "Update" }));
  const accept = screen.getByText("Accept and continue");
  expect(accept).toBeEnabled();
  snapshot.revision++;
  snapshot.products[0].details.versions[1].digest = "changed";
  await act(async () =>
    channel.onmessage({
      kind: "libraryChanged",
      sequence: 1,
      revision: snapshot.revision,
    }),
  );
  expect(accept).toBeDisabled();
  expect(screen.getByText(/This release changed/)).toBeVisible();
  await user.click(screen.getByText("Cancel"));
  await user.click(screen.getByText("Settings"));
  expect(screen.getByText("MG Launcher 0.1.0-preview.7")).toBeVisible();
});

it("shows live history and unresolved recovery without offering transfer controls", async () => {
  const user = userEvent.setup();
  backend(undefined, [
    {
      id: "one",
      productId: "games:pilot",
      name: "Pilot",
      action: "install",
      phase: "complete",
      position: 1,
      actions: [],
    },
    {
      id: "two",
      productId: "plugins:filter",
      name: "Filter",
      action: "update",
      phase: "recovering",
      position: 2,
      guidance: "Close the host.",
      actions: [],
    },
  ]);
  render(<App />);
  await user.click(await screen.findByText("Downloads"));
  expect(await screen.findByText("Download history (1)")).toBeVisible();
  expect(screen.getByText("complete")).toBeVisible();
  expect(screen.getByText(/Recovery paused.*Close the host/)).toBeVisible();
  expect(screen.queryByText("Retry")).toBeNull();
});

it("routes a live pause to the operation ID and updates bytes without rescanning the catalog", async () => {
  const user = userEvent.setup();
  let channel!: { onmessage: (event: unknown) => void };
  let scans = 0;
  vi.mocked(invoke).mockImplementation(async (name, args) => {
    if (name === "subscribe") {
      channel = (args as { channel: typeof channel }).channel;
      return;
    }
    const { request } = args as { request: { command?: string } };
    if (request.command === "catalogSnapshot") {
      scans++;
      return examples.live;
    }
    return {};
  });
  render(<App />);
  await user.click(await screen.findByText("Downloads"));
  await act(async () =>
    channel.onmessage({
      kind: "operationChanged",
      sequence: 1,
      revision: 10,
      payload: [
        {
          id: "job-42",
          productId: "games:shared",
          name: "Pilot",
          position: 1,
          phase: "downloading",
          action: "install",
          bytes: 25,
          total: 100,
          actions: ["pause", "cancel"],
        },
      ],
    }),
  );
  expect(await screen.findByRole("progressbar")).toHaveAttribute("value", "25");
  await user.click(screen.getByRole("button", { name: "Pause" }));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: { command: "control", operationId: "job-42", action: "pause" },
  });
  expect(scans).toBe(1);
});

it("keeps paused jobs accessible in the packaged launcher", async () => {
  const user = userEvent.setup();
  backend(undefined, [
    {
      id: "paused-op",
      name: "Pilot",
      productId: "games:shared",
      action: "install",
      phase: "paused",
      position: 1,
      actions: ["resume", "cancel"],
      bytes: 20,
      total: 50,
    },
  ]);
  render(<App />);
  await user.click(await screen.findByText("Downloads"));
  await user.click(await screen.findByRole("button", { name: "Resume" }));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: { command: "control", operationId: "paused-op", action: "resume" },
  });
});

it("retries deferred feeds after the deadline and an open dialog", async () => {
  vi.useFakeTimers();
  const commands = backend(undefined, [], Math.floor(Date.now() / 1000) + 5);
  const { unmount } = render(<App />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
  expect(commands).not.toContain("refresh");
  expect(commands).not.toContain("pluginRefresh");
  const dialog = document.createElement("dialog");
  dialog.open = true;
  document.body.append(dialog);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(5000);
  });
  expect(commands).not.toContain("refresh");
  dialog.remove();
  await act(async () => {
    await vi.advanceTimersByTimeAsync(2500);
  });
  expect(commands.filter((c) => c === "refresh")).toHaveLength(1);
  expect(commands.filter((c) => c === "pluginRefresh")).toHaveLength(1);
  unmount();
});
it.each(["queued", "paused", "failed", "replacing"])(
  "keeps game mutation locked during %s",
  async (phase) => {
    const commands = backend(undefined, [
      {
        id: "op",
        name: "Pilot",
        productId: "games:shared",
        phase,
        actions: [],
        position: 1,
        bytes: 0,
        total: 1,
      },
    ]);
    render(<App />);
    const pilot = within(
      (await screen.findByRole("button", { name: "Pilot" })).closest(
        "article",
      )!,
    );
    expect(pilot.queryByRole("button", { name: "Update" })).toBeNull();
    expect(
      pilot.getByRole("button", { name: "Downloads · " + phase }),
    ).toBeEnabled();
    const user = userEvent.setup();
    await user.click(pilot.getByRole("button", { name: "Pilot settings" }));
    expect(pilot.getByRole("button", { name: "Uninstall" })).toBeDisabled();
    expect(pilot.getByRole("combobox")).toBeDisabled();
    await user.click(pilot.getByRole("button", { name: "Done" }));
    const play = pilot.getByText("Play");
    if (phase === "replacing") expect(play).toBeDisabled();
    else {
      expect(play).toBeEnabled();
      await userEvent.setup().click(play);
      expect(commands).toContain("play");
    }
  },
);
it("retries recovery by operation ID without a product card", async () => {
  backend(undefined, [
    {
      id: "cleanup",
      name: "Withdrawn",
      productId: "games:gone",
      phase: "recovering",
      actions: ["retry"],
      position: 1,
      bytes: 0,
      total: 0,
    },
  ]);
  render(<App />);
  const user = userEvent.setup();
  await user.click(await screen.findByText("Downloads"));
  await user.click(await screen.findByText("Retry recovery"));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: { command: "control", operationId: "cleanup", action: "retry" },
  });
});
