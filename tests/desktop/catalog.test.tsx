import userEvent from "@testing-library/user-event";
import { render, screen, within } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { connect, watchCatalog, type Event } from "../../src/bridge/client";
import { catalogPage } from "../../src/bridge/catalog";
import type { CatalogSnapshot } from "../../src/bridge/models";
import { App } from "../../src/App";
import { Library } from "../../src/views/Library";
import { Downloads } from "../../src/views/Downloads";
import examples from "../fixtures/catalog-parity.json";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {},
}));

it("subscribes before reading and never dispatches a refresh or a mutation", async () => {
  const call = vi.mocked(invoke).mockReset();
  let channel!: { onmessage: (e: Event) => void };
  call.mockImplementation(async (name, args) => {
    if (name === "subscribe") {
      channel = (args as { channel: typeof channel }).channel;
      return;
    }
    expect(args).toEqual({ request: { command: "catalogSnapshot" } });
    return examples.live;
  });
  const receive = vi.fn();
  const error = vi.fn();
  const close = await watchCatalog(receive, error);
  expect(call.mock.calls.map(([name]) => name)).toEqual([
    "subscribe",
    "dispatch",
  ]);
  const snapshot: CatalogSnapshot = receive.mock.calls[0][0];
  const page = catalogPage(snapshot, "Discover");
  expect(page.products.map((p) => p.id)).toEqual([
    "games:shared",
    "games:withdrawn",
    "plugins:shared",
  ]);
  expect(page.warnings).toEqual([
    { source: "plugins", message: examples.live.feeds[1].warning },
  ]);
  expect(catalogPage(snapshot, "Library").products.map((p) => p.name)).toEqual([
    "Pilot",
    "Archive",
  ]);
  channel.onmessage({
    kind: "operationChanged",
    revision: 4,
    sequence: 2,
    payload: [{ productId: "shared" }],
  });
  await vi.waitFor(() => expect(receive).toHaveBeenCalledTimes(2));
  expect(receive.mock.calls[1][0].operations).toEqual([]);
  close();
  channel.onmessage({ kind: "libraryChanged", revision: 5, sequence: 3 });
  expect(call).toHaveBeenCalledTimes(3);
  expect(error).not.toHaveBeenCalled();
});

it("rejects stale reads after a gap and recovers with a fresh snapshot", async () => {
  const load = vi
    .fn()
    .mockResolvedValueOnce({ revision: 5 })
    .mockResolvedValueOnce({ revision: 4 })
    .mockResolvedValue({ revision: 8 });
  const replace = vi.fn();
  const session = connect(load, replace);
  await session.reconnect();
  await session.event({ kind: "catalogStatus", sequence: 1, revision: 3 });
  await expect(
    session.event({ kind: "libraryChanged", sequence: 3, revision: 7 }),
  ).rejects.toThrow("Stale catalog snapshot");
  await session.reconnect();
  expect(replace.mock.calls.map(([s]) => s.revision)).toEqual([5, 8]);
});

it("matches the preview's game choices, held plugin, warning and withdrawn local actions", async () => {
  const { products, feeds } = examples.live;
  vi.mocked(invoke)
    .mockReset()
    .mockImplementation(async (name, args) => {
      if (name === "subscribe") return;
      const { request } = args as {
        request: { command?: string; action?: string };
      };
      if (request.action === "checkLauncher")
        return { current: "test", update: null };
      return request.command === "catalogSnapshot"
        ? {
            ...examples.live,
            products: products.map((p) => ({ ...p, review: "signed" })),
          }
        : {};
    });
  render(<App />);
  expect(await screen.findByRole("alert")).toHaveTextContent(feeds[1].warning!);
  const cards = screen.getAllByRole("article");
  expect(
    cards.map((card) => within(card).getByRole("heading").textContent),
  ).toEqual(products.map((p) => p.name));
  const user = userEvent.setup();
  expect(
    within(cards[0]).getByRole("button", { name: "Update" }),
  ).toBeEnabled();
  expect(within(cards[0]).queryByRole("combobox")).toBeNull();
  await user.click(screen.getByRole("button", { name: "Pilot settings" }));
  expect(
    within(cards[0])
      .getAllByRole("option")
      .map((o) => o.getAttribute("value")),
  ).toEqual(
    products[0].releases.filter((r) => !r.reason).map((r) => r.version),
  );

  expect(within(cards[1]).getByText("Play")).toBeEnabled();
  await user.click(screen.getByRole("button", { name: "Archive settings" }));
  expect(
    within(cards[1]).getByRole("button", { name: "Uninstall" }),
  ).toBeEnabled();
  expect(within(cards[2]).getByText("Host crash")).toBeVisible();
  expect(within(cards[2]).getByText("Install")).toBeDisabled();
});

it("preserves fixture library rows and operation controls offline", async () => {
  const { fixture } = examples;
  vi.mocked(invoke)
    .mockReset()
    .mockResolvedValueOnce(undefined)
    .mockResolvedValueOnce(fixture);
  const receive = vi.fn();
  const close = await watchCatalog(receive, vi.fn());
  const snapshot: CatalogSnapshot = receive.mock.calls[0][0];
  const products = catalogPage(snapshot, "Library").products.flatMap((p) =>
    p.source === "fixtures" ? [p.details] : [],
  );
  const run = vi.fn();
  render(
    <>
      <Library
        products={products}
        offline
        run={run}
        favorite={vi.fn()}
        open={vi.fn()}
      />
      <Downloads items={snapshot.operations} run={run} />
    </>,
  );
  expect(products.map((p) => p.name)).toEqual(["Score", "Utility"]);
  expect(screen.getByText("Utility")).toBeVisible();
  expect(snapshot.operations[0].productId).toBe(snapshot.products[0].id);
  expect(screen.getByText("Resume")).toBeEnabled();
  expect(screen.getByText("Cancel")).toBeEnabled();
  expect(run).not.toHaveBeenCalled();
  close();
});
