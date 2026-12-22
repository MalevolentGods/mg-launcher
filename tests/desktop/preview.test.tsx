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
