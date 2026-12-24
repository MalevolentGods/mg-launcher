import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { it, expect, vi } from "vitest";
import { FixtureLibrary } from "../../src/FixtureLibrary";
const products = ["Score", "Utility", "Gain"].map((name, i) => ({
  id: "fixture-" + name.toLowerCase(),
  name,
  category: ["game", "application", "plugin"][i],
  version: "1.0.0",
  notes: "Initial release",
  description: "About " + name,
  featuredRank: i + 1,
  favorite: false,
  revision: 0,
}));
function setup(unsupported = false, elevation: unknown = false) {
  const local = structuredClone(products);
  if (unsupported)
    Object.assign(local[0], {
      version: null,
      reason: "No compatible processor build",
    });
  const api = vi.fn(async (r: { command: string; productId?: string }) => {
    if (r.command === "snapshot")
      return {
        products: local.map((p) => ({ ...p })),
        status: "verified",
        revision: 0,
        operations: [],
        profile: "Test profile",
      };
    if (r.command === "setPreference")
      local.find((p) => p.id === r.productId)!.favorite = true;
    if (r.command === "preview")
      return {
        quoteId: "q",
        elevation,
        destination: "Test library",
        bytes: 123,
        peak: 456,
        components: ["portable"],
      };
  });
  render(<FixtureLibrary send={api} />);
  return { user: userEvent.setup(), api };
}
it("discovers, favorites and intersects library filters", async () => {
  const { user } = setup();
  expect(await screen.findByText("About Score")).toBeVisible();
  await user.click(screen.getByRole("button", { name: "Library" }));
  await user.click(screen.getByRole("button", { name: "Favorite Score" }));
  await user.click(screen.getByRole("button", { name: "Favorites" }));
  await user.type(screen.getByRole("searchbox"), "sc");
  expect(screen.getByText("Score")).toBeVisible();
  expect(screen.queryByText("Utility")).toBeNull();
  await user.selectOptions(screen.getByLabelText("Category"), "plugin");
  await user.click(screen.getByText("Clear filters"));
  expect(screen.getByText("Utility")).toBeVisible();
});
it("starts a default install in two keyboard actions from details", async () => {
  const { user, api } = setup();
  await user.click(await screen.findByText("Score"));
  screen.getByRole("button", { name: "Install" }).focus();
  await user.keyboard("{Enter}");
  expect(await screen.findByText("Test library")).toBeVisible();
  screen.getByRole("button", { name: "Confirm install" }).focus();
  await user.keyboard("{Enter}");
  expect(api.mock.calls.filter(([r]) => r.command === "confirm")).toHaveLength(
    1,
  );
});
it("explains an incompatible target without offering Install", async () => {
  const { user } = setup(true);
  await user.click(await screen.findByText("Score"));
  expect(screen.getByText("No compatible processor build")).toBeVisible();
  expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
});

it.each([true, null, "false"])(
  "blocks an unsupported or unknown permission requirement (%s)",
  async (elevation) => {
    const { user, api } = setup(false, elevation);
    await user.click(await screen.findByText("Score"));
    await user.click(screen.getByRole("button", { name: "Install" }));
    expect(await screen.findByRole("dialog")).toHaveTextContent(
      /cannot confirm/i,
    );
    expect(screen.queryByText("Confirm install")).toBeNull();
    expect(screen.queryByText(/No administrator access/)).toBeNull();
    expect(api.mock.calls.some(([r]) => r.command === "confirm")).toBe(false);
  },
);

it("keeps quick installs behind a focused preview and restores the trigger", async () => {
  const { user, api } = setup();
  const trigger = await screen.findByRole("button", { name: "Install Score" });
  await user.click(trigger);
  expect(screen.getByText("Cancel")).toHaveFocus();
  await user.click(screen.getByText("Cancel"));
  expect(trigger).toHaveFocus();
  expect(api.mock.calls.some(([r]) => r.command === "confirm")).toBe(false);
  await user.click(screen.getByRole("button", { name: "Library" }));
  await user.click(screen.getByRole("button", { name: "Install Utility" }));
  expect(api).toHaveBeenCalledWith({
    command: "preview",
    action: "install",
    productId: "fixture-utility",
    selection: {},
  });
  await user.click(screen.getByText("Confirm install"));
  expect(api).toHaveBeenCalledWith(
    expect.objectContaining({ command: "confirm", quoteId: "q" }),
  );
});

it("keeps keyboard focus through empty results and a round trip to details", async () => {
  const { user } = setup();
  await screen.findByText("About Score");
  async function tabTo(target: HTMLElement) {
    for (let i = 0; i < 15 && document.activeElement !== target; i++)
      await user.tab();
    expect(target).toHaveFocus();
  }
  await tabTo(screen.getByRole("button", { name: "Library" }));
  await user.keyboard("{Enter}");
  const search = screen.getByRole("searchbox");
  await tabTo(search);
  await user.keyboard("absent");
  expect(screen.getByText(/No results/)).toHaveAttribute("role", "status");
  const favorites = screen.getByRole("button", { name: "Favorites" });
  await tabTo(favorites);
  await user.keyboard(" ");
  expect(favorites).toHaveAttribute("aria-pressed", "true");
  await tabTo(screen.getByRole("button", { name: "Clear filters" }));
  await user.keyboard("{Enter}");
  expect(search).toHaveFocus();
  expect(favorites).toHaveAttribute("aria-pressed", "false");
  const score = () => screen.getByText("Score").closest("button")!;
  await tabTo(score());
  await user.keyboard("{Enter}");
  expect(screen.getByRole("button", { name: "Back" })).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(score()).toHaveFocus();
});
