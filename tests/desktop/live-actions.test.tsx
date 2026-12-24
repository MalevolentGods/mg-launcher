import { render, screen, fireEvent } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { it, expect, vi, afterEach } from "vitest";
import type { CatalogSnapshot, CatalogProduct } from "../../src/bridge/models";
import {
  LiveBatch,
  useLiveActions,
  updateFor,
} from "../../src/views/LiveActions";
import examples from "../fixtures/catalog-parity.json";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => {
  vi.resetAllMocks();
});
function game(name: string): CatalogProduct {
  return {
    ...structuredClone(examples.live.products[0]),
    id: "games:" + name,
    name,
    review: "signed",
    activeDigest: "old",
    repairable: true,
  } as CatalogProduct;
}
const props = { downloads: vi.fn(), disabled: false };
it("requires every consent and invalidates an open review when a feed changes", () => {
  const a = game("alpha"),
    b = game("beta");
  const catalog = {
    revision: 1,
    folder: null,
    feeds: [],
    products: [a, b, { ...game("skip"), declined: "new" }],
    operations: [],
  } as CatalogSnapshot;
  const view = render(<LiveBatch {...props} catalog={catalog} />);
  fireEvent.click(screen.getByText("Update all (2)"));
  const accept = screen.getByText("Install reviewed updates");
  const checks = screen.getAllByRole("checkbox");
  fireEvent.click(checks[0]);
  expect(accept).toBeDisabled();
  fireEvent.click(checks[1]);
  expect(accept).toBeEnabled();
  view.rerender(
    <LiveBatch
      {...props}
      catalog={{ ...catalog, products: [a, { ...b, review: "changed" }] }}
    />,
  );
  expect(accept).toBeDisabled();
  expect(screen.getByRole("alert")).toHaveTextContent("Selection changed");
  expect(invoke).not.toHaveBeenCalled();
});
it("counts only the matching installed digest and operation", async () => {
  const a = game("alpha"),
    b = game("beta");
  const catalog: CatalogSnapshot = {
    revision: 1,
    folder: null,
    feeds: [],
    products: [a, b],
    operations: [],
  };
  vi.mocked(invoke).mockResolvedValue(
    catalog.products.map((p) => ({
      product: p.id,
      operationId: p.name,
      digest: "new",
    })),
  );
  const view = render(<LiveBatch {...props} catalog={catalog} />);
  fireEvent.click(screen.getByText("Update all (2)"));
  screen.getAllByRole("checkbox").forEach((c) => fireEvent.click(c));
  fireEvent.click(screen.getByText("Install reviewed updates"));
  await screen.findByText(/0 of 2 updates verified/);
  expect(screen.getByRole("status")).not.toHaveTextContent("Check");
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: {
      command: "batch",
      entries: catalog.products.map((p) =>
        expect.objectContaining({
          product: p.id,
          consent: true,
          review: "signed",
          digest: "new",
        }),
      ),
    },
  });
  view.rerender(
    <LiveBatch
      {...props}
      catalog={{
        ...catalog,
        products: [{ ...a, activeDigest: "new" }, b],
        operations: catalog.products.map((p) => ({
          id: p.name,
          productId: p.id,
          phase: "complete",
        })) as CatalogSnapshot["operations"],
      }}
    />,
  );
  expect(screen.getByRole("status")).toHaveTextContent(
    "1 of 2 updates verified. Check beta.",
  );
});
it("binds a repair to the reviewed installed package", () => {
  const product = game("alpha");
  function Maintenance() {
    const { more, dialog } = useLiveActions({ ...props, product });
    return (
      <>
        {more}
        {dialog}
      </>
    );
  }
  render(<Maintenance />);
  fireEvent.click(screen.getByText("Repair"));
  expect(invoke).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText("Confirm repair"));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: {
      command: "maintain",
      action: "repair",
      product: product.id,
      review: "signed",
      digest: "old",
    },
  });
});
it("excludes unapproved plugin updates", () => {
  const p = structuredClone(
    examples.live.products.find((p) => p.source === "plugins"),
  ) as CatalogProduct;
  if (p.source !== "plugins") throw new Error("Missing plugin");
  p.review = "signed";
  p.installed = "older";
  p.releases = [
    {
      reference: "ref",
      version: p.details.versions[0].tag,
      action: "update",
      reason: null,
    },
  ];
  expect(updateFor(p)).toBeUndefined();
});

it("verifies a batch larger than recent Downloads history", async () => {
  const products = Array.from({ length: 11 }, (_, i) => game("game" + i));
  const catalog: CatalogSnapshot = {
    revision: 1,
    folder: null,
    feeds: [],
    operations: [],
    products,
  };
  vi.mocked(invoke).mockResolvedValue(
    products.map((p) => ({
      operationId: p.name,
      product: p.id,
      digest: "new",
    })),
  );
  const view = render(<LiveBatch {...props} catalog={catalog} />);
  fireEvent.click(screen.getByText("Update all (11)"));
  screen.getAllByRole("checkbox").forEach((c) => fireEvent.click(c));
  fireEvent.click(screen.getByText("Install reviewed updates"));
  await screen.findByText(/0 of 11 updates verified/);
  view.rerender(
    <LiveBatch
      {...props}
      catalog={{
        ...catalog,
        products: products.map((p) => ({ ...p, activeDigest: "new" })),
        batchOutcomes: Object.fromEntries(
          products.map((p) => [p.name, "complete"]),
        ),
      }}
    />,
  );
  expect(screen.getByRole("status")).toHaveTextContent(
    "11 of 11 updates verified.",
  );
});
