import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { Preview } from "../../src/Preview";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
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
  const snapshot = { sequence: 1, games: [game] };
  const call = vi.mocked(invoke);
  call.mockResolvedValue(snapshot);
  const { container } = render(<Preview />);
  // jsdom exposes the element but omits the native modal methods.
  const modal = container.querySelector("dialog")!;
  modal.showModal = () => {
    modal.open = true;
  };
  modal.close = () => {
    modal.open = false;
  };
  expect(await screen.findByText("Prerelease only")).toBeInTheDocument();
  expect(screen.queryByText("Install")).toBeNull();
  call.mockResolvedValueOnce({
    ...snapshot,
    games: [{ ...game, enabled: true }],
  });
  await user.click(screen.getByText("Enable prereleases"));
  expect(call).toHaveBeenLastCalledWith("dispatch", {
    request: { action: "opt", id: game.id, enabled: true },
  });
  await user.selectOptions(screen.getByRole("combobox"), "v1.1.1");
  await user.click(screen.getByText("Install"));
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.getByText(/Unsigned/)).toBeVisible();
  await user.click(dialog.getByText("Cancel"));
  expect(
    call.mock.calls.filter(
      ([, args]) =>
        (args as { request: { action: string } }).request.action === "install",
    ),
  ).toHaveLength(0);
  await user.click(screen.getByText("Install"));
  call.mockResolvedValueOnce({
    ...snapshot,
    games: [{ ...game, enabled: true, installed: "v1.1.1" }],
  });
  await user.click(screen.getByText("Accept and continue"));
  expect(call).toHaveBeenLastCalledWith("dispatch", {
    request: {
      action: "install",
      consent: true,
      id: game.id,
      tag: "v1.1.1",
      digest: "v1.1.1",
    },
  });
  expect(screen.getByText("Update")).toBeVisible();
  expect(screen.getByText("Play")).toBeVisible();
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
    minimum: "15.0",
  };
  const plugin = {
    id: "lattice",
    title: "Lattice",
    genre: "Instrument",
    description: "Drums",
    state: { active: "", beta: false },
    versions: [version],
    adopt: "known",
    path: "/test/Lattice.vst3",
  };
  const call = vi.mocked(invoke);
  call.mockReset();
  call.mockImplementation(async (_, args) => {
    const cmd = (args as { request: { action: string } }).request.action;
    if (cmd.startsWith("plugin"))
      return {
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
      };
    return {
      sequence: 1,
      games: [{ id: "game", title: "Test game", versions: [] }],
    };
  });
  const { container } = render(<Preview />);
  expect(await screen.findByText("Lattice")).toBeVisible();
  await user.click(screen.getByText("Plugins"));
  expect(screen.queryByText("Test game")).toBeNull();
  expect(screen.getByText("Editor crash")).toBeVisible();
  expect(screen.getByRole("button", { name: "Install" })).toBeDisabled();
  container.querySelectorAll("dialog").forEach((modal) => {
    modal.showModal = () => {
      modal.open = true;
    };
    modal.close = () => {
      modal.open = false;
    };
  });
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
    const call = vi.mocked(invoke);
    call.mockReset();
    call.mockImplementation(async (_, args) => {
      const cmd = (args as { request: { action: string } }).request.action;
      const versions = available
        ? [
            {
              tag: "v1.1.0",
              compatible: true,
              digest: "release",
              size: 400,
              results: [],
              minimum: "11.0",
            },
          ]
        : [];
      if (cmd.startsWith("plugin"))
        return {
          plugins: [
            {
              id: "lattice",
              title: "Lattice",
              os,
              versions,
              state: { active: "", beta: false },
            },
          ],
        };
      return {
        sequence: 1,
        games: [{ id: "game", title: "Test game", os, versions }],
      };
    });
    render(<Preview />);
    const message = "No compatible version is available for " + os + ".";
    expect(await screen.findAllByText(message)).toHaveLength(2);
    for (const card of screen.getAllByRole("article")) {
      expect(card).toHaveAttribute("data-unavailable", "true");
      expect(within(card).queryByRole("button")).toBeNull();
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
  call.mockReset();
  call.mockImplementation(async (_, args) => {
    const cmd = (args as { request: { action: string } }).request.action;
    if (cmd.startsWith("plugin"))
      return {
        plugins: [
          {
            ...shared,
            id: "lattice",
            title: "Lattice",
            state: { active: "old", beta: false },
          },
        ],
      };
    return { sequence: 2, games: [{ ...shared, id: "game", title: "Game" }] };
  });
  render(<Preview />);
  await user.click(await screen.findByText("Library"));
  expect(screen.getAllByText(/Installed · v1.0.0/)).toHaveLength(2);
  expect(screen.getAllByText(/No compatible version/)).toHaveLength(2);
  const play = screen.getByRole("button", { name: "Play" });
  play.focus();
  await user.keyboard("{Enter}");
  expect(call).toHaveBeenCalledWith("dispatch", {
    request: { action: "play", id: "game" },
  });
  await user.click(screen.getByRole("button", { name: "Manage" }));
  for (const action of screen.getAllByText("Uninstall"))
    expect(action).toBeEnabled();
  expect(screen.getAllByText("Uninstall")).toHaveLength(2);
  expect(screen.queryByRole("checkbox")).toBeNull();
  expect(
    screen.queryByRole("button", {
      name: /^Install$|Update|Restore|prereleases/,
    }),
  ).toBeNull();
});

it("distinguishes prerelease consent and a failed refresh from missing platform support", async () => {
  const user = userEvent.setup();
  const call = vi.mocked(invoke);
  call.mockReset();
  call.mockImplementation(async (_, args) => {
    const cmd = (args as { request: { action: string } }).request.action;
    if (cmd.startsWith("plugin"))
      return {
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
              },
            ],
            state: { active: "", beta: false },
          },
        ],
      };
    if (cmd === "refresh") throw new Error("Network unavailable");
    return {
      sequence: 1,
      games: [
        {
          id: "example",
          title: "Example",
          os: "Windows",
          versions: [{ tag: "v1.0.0", size: 1 }],
        },
      ],
    };
  });
  render(<Preview />);
  expect(
    await screen.findByText(/Showing your last verified library/),
  ).toBeVisible();
  expect(screen.queryByText(/No compatible version/)).toBeNull();
  expect(screen.getByRole("button", { name: "Install" })).toBeEnabled();
  await user.click(screen.getByText("Enable prereleases"));
  expect(call).toHaveBeenLastCalledWith("dispatch", {
    request: {
      action: "pluginSetting",
      id: "lattice",
      setting: "beta",
      enabled: true,
    },
  });
});
