import { render, screen, within } from "@testing-library/react";
import { it, expect, vi } from "vitest";
import userEvent from "@testing-library/user-event";
import { FixtureLibrary } from "../../src/FixtureLibrary";
it("reviews and cancels by keyboard, restores focus and announces verification", async () => {
  const user = userEvent.setup();
  const product = {
    id: "fixture-score",
    name: "Score",
    category: "game",
    health: "ready",
    installed: "1.0.0",
    version: "2.0.0",
    revision: 0,
    update: true,
  };
  const send = vi.fn(async (r: { command: string }) => {
    if (r.command === "snapshot")
      return {
        revision: 1,
        products: [product],
        profile: "Test",
        status: "verified",
      };
    if (r.command === "preview")
      return {
        components: ["portable"],
        destination: "Library",
        version: "2.0.0",
        bytes: 25,
        elevation: false,
        peak: 50,
      };
    if (r.command === "verify")
      return {
        missing: [],
        modified: ["Score.app/Contents/MacOS/Score"],
        preserved: [],
      };
  });
  render(<FixtureLibrary send={send} />);
  const score = await screen.findByText("Score");
  score.focus();
  await user.keyboard("{Enter}");
  const update = screen.getByRole("button", { name: "Update" });
  update.focus();
  await user.keyboard("{Enter}");
  const dlg = await screen.findByRole("dialog");
  expect(dlg).toHaveAccessibleName("Update Score 2.0.0");
  within(dlg).getByText("Cancel").focus();
  await user.keyboard("{Enter}");
  expect(update).toHaveFocus();
  expect(send).not.toHaveBeenCalledWith(
    expect.objectContaining({ command: "confirm" }),
  );
  screen.getByText("Verify").focus();
  await user.keyboard("{Enter}");
  expect(
    await screen.findByRole("status", { name: "Verification result" }),
  ).toHaveTextContent("Modified · Score.app/Contents/MacOS/Score");
});
it("completes a keyboard-only install with a named result and usable focus", async () => {
  const user = userEvent.setup();
  let installed = false;
  const send = vi.fn(async (r: { command: string }) => {
    if (r.command === "snapshot")
      return {
        profile: "Test",
        revision: 1,
        status: "verified",
        products: [
          {
            id: "fixture-score",
            name: "Score",
            category: "game",
            version: "1.0.0",
            revision: 0,
            installed: installed ? "1.0.0" : undefined,
            health: installed ? "ready" : "absent",
          },
        ],
      };
    if (r.command === "preview")
      return {
        quoteId: "q",
        components: ["portable"],
        destination: "Library",
        bytes: 2 ** 31 + 1,
        elevation: false,
        peak: 2 ** 32 + 1,
      };
    if (r.command === "confirm") {
      installed = !installed;
      return "receipt";
    }
  });
  render(<FixtureLibrary send={send} />);
  const tile = await screen.findByRole("button", { name: "Score" });
  for (let i = 0; i < 12 && document.activeElement !== tile; i++)
    await user.tab();
  expect(tile).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(screen.getByRole("button", { name: "Back" })).toHaveFocus();
  await user.tab();
  expect(screen.getByRole("button", { name: "Install" })).toHaveFocus();
  await user.keyboard("{Enter}");
  const dialog = await screen.findByRole("dialog");
  expect(dialog).toHaveTextContent("2 GiB");
  expect(within(dialog).getByText("Cancel")).toHaveFocus();
  await user.tab();
  expect(within(dialog).getByText("Confirm install")).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("button", { name: "Play" })).toHaveFocus();
  expect(
    screen.getByRole("status", { name: "Installation status" }),
  ).toHaveTextContent("Installed 1.0.0");

  const remove = screen.getByRole("button", { name: "Uninstall" });
  for (let i = 0; i < 15 && document.activeElement !== remove; i++)
    await user.tab();
  expect(remove).toHaveFocus();
  await user.keyboard("{Enter}");
  const removal = await screen.findByRole("dialog");
  expect(removal).toHaveAccessibleName("Uninstall Score 1.0.0");
  expect(within(removal).getByText("Cancel")).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(remove).toHaveFocus();
  expect(installed).toBe(true);
  await user.keyboard("{Enter}");
  await screen.findByRole("dialog");
  await user.tab();
  expect(
    screen.getByRole("button", { name: "Confirm uninstall" }),
  ).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(await screen.findByRole("button", { name: "Install" })).toHaveFocus();
  expect(
    screen.getByRole("status", { name: "Installation status" }),
  ).toHaveTextContent("Available version 1.0.0");
});
