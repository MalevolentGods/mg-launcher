import { render, screen } from "@testing-library/react";
import { it, expect, vi } from "vitest";
import userEvent from "@testing-library/user-event";
import { Library } from "../../src/views/Library";
import { Downloads } from "../../src/views/Downloads";
import type { ProductData } from "../../src/bridge/models";
import type { Request } from "../../src/bridge/client";

const products: ProductData[] = [
  "Score",
  "Utility",
  "Pinned",
  "Review",
  "Busy",
].map((name, i) => ({
  id: name,
  name,
  category: i ? "application" : "game",
  installed: "1.0.0",
  version: "2.0.0",
  health: "ready",
  revision: 1,
  favorite: false,
  notes: "",
  description: "",
  update: true,
  updateBytes: 2048,
  pin: i === 2 ? "1.0.0" : undefined,
  approval:
    i === 3
      ? { id: "approval", reason: "Changed scope", version: "2.0.0" }
      : undefined,
}));
const op = {
  id: "op",
  name: "Busy",
  productId: "Busy",
  position: 1,
  phase: "downloading",
  action: "update",
  bytes: 2048,
  total: 2048,
  actions: [],
};
function setup(
  offline = false,
  elevated = false,
  failure?: string,
  stale = false,
) {
  const run = vi.fn(async (r: Request) =>
    r.command === "preview"
      ? {
          action: "update",
          elevation: elevated && r.productId === "Utility",
          quoteId: r.productId,
          components: ["portable"],
          version: "2.0.0",
          bytes: 2048,
          peak: 5000,
          destination: "Library",
        }
      : r.command === "snapshot"
        ? {
            products: products.map((p) => ({
              ...p,
              installed: stale ? "1.0.0" : "2.0.0",
            })),
            operations: products.map((p) => ({
              ...op,
              id: p.id,
              productId: p.id,
              phase: p.id === failure ? "failed" : "complete",
            })),
          }
        : r.command === "confirm"
          ? r.quoteId
          : "ok",
  );
  const view = render(
    <Library
      products={products}
      operations={[op]}
      run={run}
      offline={offline}
      open={vi.fn()}
      favorite={vi.fn()}
    />,
  );
  return { u: userEvent.setup(), run, view };
}
it("previews eligible updates across filters, preserves launch and confirms only reviewed IDs", async () => {
  const { u, run } = setup();
  await u.click(screen.getByRole("button", { name: "Play Score" }));
  expect(run).toHaveBeenCalledWith({
    command: "launch",
    productId: "Score",
    componentId: "portable",
  });
  await u.type(screen.getByRole("searchbox"), "Score");
  expect(screen.getByText(/1.0.0 → 2.0.0 · 2 KiB/)).toBeVisible();
  await u.click(screen.getByText("Update all"));
  expect(await screen.findByText("Review 2 updates")).toBeVisible();
  expect(screen.getByText("Cancel")).toHaveFocus();
  expect(screen.getByText(/4 KiB total/)).toBeVisible();
  await u.click(screen.getByText("Cancel"));
  expect(run.mock.calls.some(([r]) => r.command === "confirm")).toBe(false);
  await u.click(screen.getByText("Update all"));
  await u.click(await screen.findByText("Confirm updates"));
  expect(
    run.mock.calls.flatMap(([r]) =>
      r.command === "confirm" ? [r.quoteId] : [],
    ),
  ).toEqual(["Score", "Utility"]);
  expect(
    await screen.findByText("All 2 products updated successfully."),
  ).toBeVisible();
});
it("rejects the entire preview if a later quote requires elevation", async () => {
  const { u, run } = setup(false, true);
  await u.click(screen.getByText("Update all"));
  expect(await screen.findByText(/No updates started/)).toBeVisible();
  expect(run.mock.calls.every(([r]) => r.command === "preview")).toBe(true);
});
it("keeps installed apps launchable and disables updates offline", () => {
  setup(true);
  expect(screen.getByRole("button", { name: "Launch Utility" })).toBeEnabled();
  expect(screen.getAllByText(/Last known/)).toHaveLength(5);
  expect(screen.queryByRole("button", { name: /^Update / })).toBeNull();
});
it("distinguishes a restored version from a failed download and dismisses to history", async () => {
  const run = vi.fn(async () => undefined),
    u = userEvent.setup();
  const { rerender } = render(
    <Downloads
      run={run}
      items={[
        {
          ...op,
          phase: "failed",
          rolledBack: true,
          restoredVersion: "1.0.0",
          actions: ["retry", "cancel"],
        },
      ]}
    />,
  );
  expect(screen.getByRole("status")).toHaveTextContent("Busy 1.0.0 is ready");
  expect(screen.queryByRole("progressbar")).toBeNull();
  await u.click(screen.getByText("Dismiss"));
  expect(run).toHaveBeenCalledWith({
    command: "control",
    operationId: "op",
    action: "cancel",
  });
  rerender(<Downloads run={run} items={[{ ...op, phase: "cancelled" }]} />);
  expect(screen.getByText("cancelled")).not.toBeVisible();
  await u.click(screen.getByText(/Download history/));
  expect(screen.getByText("cancelled")).toBeVisible();
});

it("requires a new review when a product is pinned after preview", async () => {
  const { u, run, view } = setup();
  await u.click(screen.getByText("Update all"));
  await screen.findByText("Confirm updates");
  view.rerender(
    <Library
      products={products.map((p) =>
        p.name === "Score" ? { ...p, pin: p.installed, revision: 2 } : p,
      )}
      operations={[op]}
      run={run}
      offline={false}
      open={vi.fn()}
      favorite={vi.fn()}
    />,
  );
  expect(screen.queryByText("Confirm updates")).toBeNull();
  expect(screen.getByText(/library changed/)).toBeVisible();
  await u.click(screen.getByText("Cancel"));
  expect(run.mock.calls.every(([r]) => r.command === "preview")).toBe(true);
});
it("reports only the unsuccessful request when the other product succeeds", async () => {
  const { u } = setup(false, false, "Utility");
  await u.click(screen.getByText("Update all"));
  await u.click(await screen.findByText("Confirm updates"));
  expect(
    await screen.findByText(/1 of 2 updates verified. Check Utility/),
  ).toBeVisible();
});

it("does not report success for complete receipts with an older installed version", async () => {
  const { u } = setup(false, false, undefined, true);
  await u.click(screen.getByText("Update all"));
  await u.click(await screen.findByText("Confirm updates"));
  expect(await screen.findByText(/0 of 2 updates verified/)).toBeVisible();
  expect(screen.queryByText(/updated successfully/)).toBeNull();
});
