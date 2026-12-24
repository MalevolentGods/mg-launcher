import { render, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import userEvent from "@testing-library/user-event";
import { FixtureLibrary } from "../../src/FixtureLibrary";
function fixture() {
  const send = vi.fn(async (r: { command: string }) =>
    r.command === "snapshot"
      ? {
          revision: 1,
          profile: "Isolated test profile",
          folder: "Library",
          status: "verified",
          products: [
            {
              id: "fixture-gain",
              name: "Gain",
              category: "plugin",
              description: "Test",
              revision: 5,
              installed: "2.0.0",
              version: "3.0.0",
              health: "ready",
              update: true,
              backup: "3.0.0",
              pin: "2.0.0",
              selected: ["vst3"],
              parts: [
                {
                  id: "vst3",
                  label: "VST3",
                  required: true,
                  requires: [],
                  selected: true,
                  bytes: 100,
                  location: "test/Plugins",
                },
                {
                  id: "docs",
                  label: "Docs",
                  required: false,
                  requires: [],
                  selected: false,
                  bytes: 10,
                  location: "test/Content",
                },
              ],
            },
          ],
          operations: [
            {
              id: "a",
              name: "Score",
              phase: "downloading",
              bytes: 25,
              speed: 5,
              total: 100,
              position: 1,
              actions: ["pause", "cancel"],
            },
            {
              id: "b",
              name: "Utility",
              phase: "recovering",
              position: 2,
              bytes: 0,
              total: 100,
              actions: ["retry"],
              guidance: "Reconnect the drive.",
            },
          ],
        }
      : r.command === "preview"
        ? {
            quoteId: "preview",
            destination: "test",
            components: ["vst3"],
            version: "3.0.0",
            bytes: 0,
            elevation: false,
            peak: 23,
          }
        : null,
  );
  render(<FixtureLibrary send={send} />);
  return { send, u: userEvent.setup() };
}
it("exposes recovery guidance and routes forward and backward keyboard navigation", async () => {
  const { send, u } = fixture();
  const tabTo = async (el: HTMLElement) => {
    for (let i = 0; i < 15 && document.activeElement !== el; i++) await u.tab();
    expect(el).toHaveFocus();
  };
  await tabTo(await screen.findByRole("button", { name: /Downloads/ }));
  await u.keyboard("{Enter}");
  expect(
    screen.getByRole("progressbar", { name: "Score transfer" }),
  ).toHaveAttribute("max", "100");
  const retry = screen.getByRole("button", { name: "Retry" });
  expect(retry).toHaveAccessibleDescription(
    /Recovery paused.*Reconnect the drive/,
  );
  await tabTo(retry);
  await u.tab({ shift: true });
  expect(screen.getByRole("button", { name: "Cancel" })).toHaveFocus();
  await u.tab();
  expect(retry).toHaveFocus();
  await u.keyboard(" ");
  expect(send).toHaveBeenCalledWith({
    command: "control",
    operationId: "b",
    action: "retry",
  });
});
it("routes independent controls by operation id and explains recovery", async () => {
  const { send, u } = fixture();
  await u.click(await screen.findByRole("button", { name: /Downloads/ }));
  const a = screen.getByRole("region", { name: "Score" });
  expect(within(a).getByRole("progressbar")).toHaveAttribute("value", "25");
  expect(a).toHaveTextContent("25% · 25 B / 100 B · 5 B/s · About 15s left");
  await u.click(within(a).getByText("Pause"));
  expect(send).toHaveBeenCalledWith({
    command: "control",
    operationId: "a",
    action: "pause",
  });
  expect(screen.getByText(/Recovery paused/)).toBeVisible();
  await u.click(screen.getByText("Retry"));
  expect(send).toHaveBeenCalledWith({
    command: "control",
    operationId: "b",
    action: "retry",
  });
});
it("manages optional parts, previews a newer local return and uses revisioned policies", async () => {
  const { send, u } = fixture();
  await u.click(await screen.findByText("Gain"));
  expect(screen.queryByText("Launch")).toBeNull();
  await u.click(screen.getByText("Manage"));
  await u.click(screen.getByLabelText("Docs"));
  await u.click(screen.getByText("Review changes"));
  expect(send).toHaveBeenCalledWith(
    expect.objectContaining({
      action: "components",
      selection: expect.objectContaining({ components: ["vst3", "docs"] }),
    }),
  );
  await u.click(screen.getByText("Cancel"));
  expect(screen.getByText("Review changes")).toHaveFocus();
  await u.click(screen.getByRole("button", { name: /Restore local backup/ }));
  expect(screen.getByRole("dialog")).toHaveTextContent(/pin/i);
  await u.click(screen.getByText("Cancel"));
  await u.click(screen.getByText("Unpin"));
  expect(send).toHaveBeenCalledWith({
    command: "setPreference",
    productId: "fixture-gain",
    revision: 5,
    change: { type: "unpin" },
  });
});

it("offers folder shortcuts only for installed components and sends IDs", async () => {
  const { u, send } = fixture();
  await u.click(await screen.findByRole("button", { name: "Settings" }));
  await u.click(
    screen.getByRole("button", { name: "Open default library folder" }),
  );
  expect(send).toHaveBeenCalledWith({ command: "openLibrary" });
  await u.click(screen.getByText("Gain locations"));
  expect(
    screen.queryByRole("button", { name: /Open folder.*Docs/ }),
  ).toBeNull();
  await u.click(
    screen.getByRole("button", { name: "Open folder for Gain VST3" }),
  );
  expect(send).toHaveBeenCalledWith({
    command: "openFolder",
    productId: "fixture-gain",
    componentId: "vst3",
  });
});
