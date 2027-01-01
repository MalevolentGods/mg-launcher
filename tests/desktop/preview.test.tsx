import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { Game, Plugin } from "../../src/bridge/models";
import type { Event } from "../../src/bridge/client";
import { App } from "../../src/App";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: class {} }));
function backend(
  data: () => {
    games?: (Partial<Game> & { category?: "application" | "game" })[];
    plugins?: Partial<Plugin>[];
  },
  offline = false,
) {
  let channel: { onmessage: (event: Event) => void };
  let revision = 0;
  vi.mocked(invoke)
    .mockReset()
    .mockImplementation(async (name, args) => {
      if (name === "subscribe") {
        channel = (args as { channel: typeof channel }).channel;
        return;
      }
      const { request: r } = args as {
        request: { action?: string; command?: string };
      };
      if (r.action === "checkLauncher")
        return { current: "test", update: null };
      if (r.action === "refresh" && offline)
        throw new Error("Network unavailable");
      if (r.command === "catalogSnapshot") {
        const { games = [], plugins = [] } = data();
        return {
          revision,
          feeds: [{ source: "games", status: "cached", sequence: "1" }],
          operations: [],
          products: [...games, ...plugins].map((details) => {
            const plugin = "state" in details,
              source = plugin ? "plugins" : "games";
            return {
              source,
              category: plugin
                ? "plugin"
                : "category" in details
                  ? details.category
                  : "game",
              id: source + ":" + details.id,
              review: "signed",
              name: details.title,
              installed: details.installed ?? null,
              details,
              actions: details.installed ? ["launch", "uninstall"] : [],
              releases: details.versions?.map((v) => ({
                version: v.tag,
                action:
                  plugin && details.adopt === v.digest
                    ? "adopt"
                    : details.installed
                      ? "update"
                      : "install",
                reason: null,
              })),
            };
          }),
        };
      }
      if (
        r.action === "refresh" ||
        r.action === "opt" ||
        r.action === "uninstall" ||
        r.command === "enqueue"
      ) {
        revision++;
        channel.onmessage({
          kind: "libraryChanged",
          sequence: revision,
          revision,
        });
      }
      return {};
    });
}
it("shows an automatic update error on its game until the next successful check", async () => {
  const user = userEvent.setup();
  const message = "Automatic update deferred. Destination occupied.";
  let note: string | undefined = message;
  backend(() => ({
    games: [
      {
        id: "heavy-ordnance",
        title: "Heavy Ordnance",
        installed: "v0.2.0",
        versions: [],
        policy: { auto: true, pin: false },
        note,
      },
    ],
  }));
  render(<App />);
  expect(await screen.findByText(message)).toBeVisible();
  note = undefined;
  await user.click(screen.getByText("Refresh catalog"));
  expect(screen.queryByText(message)).toBeNull();
});

it("keeps prerelease choice separate from install consent and version selection", async () => {
  const user = userEvent.setup();
  const game = {
    id: "aegean-cities",
    title: "Aegean Cities",
    installed: null,
    enabled: false,
    versions: ["v1.1.2", "v1.1.1"].map((tag) => ({
      tag,
      beta: true,
      digest: tag,
      size: 100,
      disk: 500,
    })),
  };
  const call = vi.mocked(invoke);
  let installed: string | null = null,
    enabled = false;
  backend(() => ({ games: [{ ...game, enabled, installed }] }));
  render(<App />);
  expect(await screen.findByText("Prerelease only")).toBeInTheDocument();
  expect(screen.queryByRole("combobox", { name: /Cities version/ })).toBeNull();
  await user.click(screen.getByText("Install"));
  expect(screen.getByText("Accept and continue")).toBeDisabled();
  enabled = true;
  await user.click(screen.getByLabelText("Include prereleases"));
  expect(call).toHaveBeenCalledWith("dispatch", {
    request: { action: "opt", id: game.id, enabled: true },
  });
  const dialog = within(screen.getByRole("dialog"));
  // The picker appears after the catalog confirms the opt-in.
  const picker = await dialog.findByRole("combobox", {
    name: /Cities version/,
  });
  await user.selectOptions(picker, "v1.1.1");
  expect(picker).toHaveValue("v1.1.1");
  expect(dialog.getByText(/Unsigned/)).toBeVisible();
  await user.click(dialog.getByText("Cancel"));
  expect(call).not.toHaveBeenCalledWith("dispatch", {
    request: expect.objectContaining({ command: "enqueue" }),
  });
  await user.click(screen.getByText("Install"));
  await user.click(screen.getByText("Version options"));
  await user.selectOptions(
    screen.getByLabelText("Aegean Cities version"),
    "v1.1.1",
  );
  installed = "v1.1.1";
  await user.click(screen.getByText("Accept and continue"));
  expect(call).toHaveBeenCalledWith("dispatch", {
    request: {
      command: "enqueue",
      requestId: expect.any(String),
      review: "signed",
      consent: true,
      product: "games:" + game.id,
      tag: "v1.1.1",
      digest: "v1.1.1",
    },
  });
  await user.selectOptions(screen.getByLabelText("Library filter"), "Updates");
  expect(await screen.findByText("Update")).toBeVisible();
  expect(screen.getByText("Play")).toBeVisible();
  await user.click(
    screen.getByRole("button", { name: "Aegean Cities settings" }),
  );
  await user.click(screen.getByLabelText("Pin installed version"));
  expect(call).toHaveBeenCalledWith("dispatch", {
    request: {
      action: "gameSetting",
      id: game.id,
      setting: "pin",
      enabled: true,
    },
  });
  await user.click(screen.getByText("Done"));
  await user.click(screen.getByText("Library"));
  await user.click(screen.getByRole("button", { name: game.title }));
  await user.click(
    screen.getByRole("button", { name: "Aegean Cities settings" }),
  );
  await user.click(screen.getByRole("button", { name: "Uninstall" }));
  installed = null;
  await user.click(
    within(screen.getByRole("dialog")).getByRole("button", {
      name: /Uninstall|Accept and continue/,
    }),
  );
  expect(await screen.findByText("Install")).toBeVisible();
});

it("filters the shared catalog, explains a hold and requests consent before adoption", async () => {
  const user = userEvent.setup();
  const version = {
    tag: "v0.1.5",
    digest: "known",
    beta: false,
    compatible: true,
    results: [],
    size: 1024,
    disk: 2048,
    approved: false,
    minimum: "15.0",
  };
  const plugin = {
    id: "lattice",
    title: "Lattice",
    genre: "Instrument",
    description: "Drums",
    state: { active: "", beta: false, auto: false, pin: false, backup: "" },
    versions: [version],
    adopt: "known",
    path: "/test/Lattice.vst3",
  };
  const call = vi.mocked(invoke);
  backend(() => ({
    games: [{ id: "game", title: "Test game", versions: [] }],
    plugins: [
      plugin,
      {
        ...plugin,
        id: "marbls",
        title: "MARBLS",
        adopt: null,
        versions: [{ ...version, compatible: false, hold: "Editor crash" }],
      },
    ],
  }));
  render(<App />);
  expect(await screen.findByText("Lattice")).toBeVisible();
  await user.click(screen.getByText("Plugins"));
  expect(screen.queryByText("Test game")).toBeNull();
  expect(screen.getByText("Editor crash")).toBeVisible();
  expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
  await user.click(screen.getByText("Adopt v0.1.5"));
  expect(screen.getByText(/Let MG Launcher manage/)).toBeVisible();
  await user.click(screen.getByText("Confirm adopt v0.1.5"));
  expect(call).toHaveBeenCalledWith("dispatch", {
    request: {
      action: "pluginChange",
      operation: "adopt",
      id: "lattice",
      digest: "known",
    },
  });
  await user.click(screen.getByText("Games"));
  expect(screen.queryByText("Lattice")).toBeNull();
  expect(screen.getByText("Test game")).toBeVisible();
});

it.each(["Windows", "macOS"])(
  "keeps games and plugins visible without a build for %s",
  async (os) => {
    const user = userEvent.setup();
    let available = false;
    backend(() => {
      const versions = available
        ? [
            {
              tag: "v1.1.0",
              compatible: true,
              digest: "release",
              size: 400,
              disk: 500,
              beta: false,
              approved: false,
              results: [],
              minimum: "11.0",
            },
          ]
        : [];
      return {
        plugins: [
          {
            id: "lattice",
            title: "Lattice",
            os,
            versions,
            state: {
              active: "",
              beta: false,
              pin: false,
              auto: false,
              backup: "",
            },
          },
        ],
        games: [{ id: "game", title: "Test game", os, versions }],
      };
    });
    render(<App />);
    const message = "No compatible version is available for " + os + ".";
    expect(await screen.findAllByText(message)).toHaveLength(2);
    for (const card of screen.getAllByRole("article")) {
      expect(card).toHaveAttribute("data-unavailable", "true");
      expect(
        within(card).queryByRole("button", {
          name: /^Install$|Update|Restore|prereleases/,
        }),
      ).toBeNull();
      expect(within(card).queryByRole("checkbox")).toBeNull();
      expect(within(card).queryByRole("combobox")).toBeNull();
    }
    available = true;
    await user.click(screen.getByText("Refresh catalog"));
    expect(screen.queryByText(message)).toBeNull();
    expect(screen.getAllByRole("button", { name: "Install" })).toHaveLength(2);
  },
);

it("keeps local actions accessible after the last release disappears", async () => {
  const user = userEvent.setup();
  const shared = { os: "macOS", installed: "v1.0.0", versions: [] };
  const call = vi.mocked(invoke);
  backend(() => ({
    games: [{ ...shared, id: "game", title: "Game" }],
    plugins: [
      {
        ...shared,
        id: "lattice",
        title: "Lattice",
        state: {
          active: "old",
          beta: false,
          auto: false,
          pin: false,
          backup: "",
        },
      },
    ],
  }));
  render(<App />);
  await user.click(await screen.findByText("Library"));
  for (const card of screen.getAllByRole("article"))
    expect(card.querySelector(".card-front")).toHaveTextContent(
      "Installed · v1.0.0",
    );
  expect(screen.getAllByText(/No compatible version/)).toHaveLength(2);
  const play = screen.getByRole("button", { name: "Play" });
  play.focus();
  await user.keyboard("{Enter}");
  expect(call).toHaveBeenCalledWith("dispatch", {
    request: { action: "play", id: "game" },
  });
  await user.click(screen.getByRole("button", { name: "Game settings" }));
  await user.click(screen.getByRole("button", { name: "Lattice settings" }));
  for (const action of screen.getAllByText("Uninstall"))
    expect(action).toBeEnabled();
  expect(screen.getAllByText("Uninstall")).toHaveLength(2);
  expect(
    screen.queryByRole("checkbox", { name: "Include prereleases" }),
  ).toBeNull();
  expect(
    screen.getByRole("checkbox", { name: "Pin installed version" }),
  ).toBeEnabled();
  expect(
    screen.queryByRole("button", {
      name: /^Install$|Update|Restore|prereleases/,
    }),
  ).toBeNull();
});

it("distinguishes prerelease consent and a failed refresh from missing platform support", async () => {
  const user = userEvent.setup();
  const call = vi.mocked(invoke);
  backend(
    () => ({
      plugins: [
        {
          id: "lattice",
          title: "Lattice",
          os: "Windows",
          versions: [
            {
              tag: "v1.0.0-beta",
              compatible: true,
              beta: true,
              digest: "beta",
              size: 1,
              disk: 1,
              approved: false,
              minimum: "11",
              results: [],
            },
          ],
          state: {
            active: "",
            beta: false,
            auto: false,
            pin: false,
            backup: "",
          },
        },
      ],
      games: [
        {
          id: "example",
          title: "Example",
          os: "Windows",
          versions: [
            { tag: "v1.0.0", size: 1, disk: 1, digest: "x", beta: false },
          ],
        },
      ],
    }),
    true,
  );
  render(<App />);
  expect(
    await screen.findByText(/Showing your last verified library/),
  ).toBeVisible();
  expect(screen.queryByText(/No compatible version/)).toBeNull();
  expect(screen.getAllByRole("button", { name: "Install" })).toHaveLength(2);
  const card = screen.getByText("Lattice").closest("article")!;
  await user.click(within(card).getByText("Install"));
  expect(screen.getByText("Confirm install")).toBeDisabled();
  await user.click(screen.getByLabelText("Include prereleases"));
  expect(call).toHaveBeenCalledWith("dispatch", {
    request: {
      action: "pluginSetting",
      id: "lattice",
      setting: "beta",
      enabled: true,
    },
  });
});

it("filters, installs and launches a standalone application from the portable feed", async () => {
  const user = userEvent.setup();
  let installed: string | null = null;
  backend(() => ({
    games: [
      { id: "pilot", title: "Pilot", versions: [] },
      {
        id: "malevolent-mucs",
        title: "Malevolent Mucs",
        category: "application",
        genre: "Audio",
        installed,
        connect: true,
        versions: [
          {
            tag: "v1.0.0",
            beta: false,
            digest: "app-build",
            size: 100,
            disk: 200,
          },
        ],
      },
    ],
  }));
  render(<App />);
  expect(await screen.findByText("Malevolent Mucs")).toBeVisible();
  expect(
    screen.getByTitle("Malevolent Mucs stem splitter"),
  ).toBeInTheDocument();
  await user.click(screen.getByText("Games"));
  expect(screen.queryByText("Malevolent Mucs")).toBeNull();
  expect(screen.getByText("Pilot")).toBeVisible();
  await user.click(screen.getByText("Applications"));
  expect(screen.queryByText("Pilot")).toBeNull();
  await user.click(screen.getByText("Install"));
  expect(screen.getByText("Unsigned application")).toBeVisible();
  installed = "v1.0.0";
  await user.click(screen.getByText("Accept and continue"));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: expect.objectContaining({
      command: "enqueue",
      product: "games:malevolent-mucs",
      digest: "app-build",
      consent: true,
    }),
  });
  await user.click(screen.getByText("Library"));
  await user.click(await screen.findByRole("button", { name: "Launch" }));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: { action: "play", id: "malevolent-mucs" },
  });
  expect(screen.queryByText("Play")).toBeNull();
  expect(screen.queryByText("Join by invite")).toBeNull();
});
