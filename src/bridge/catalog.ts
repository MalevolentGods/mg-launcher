import type { CatalogSnapshot, Snapshot } from "./models";

// Product availability and local ownership are independent. A withdrawn
// release can still have a playable installation or a managed plugin.
export function catalogPage(
  snapshot: CatalogSnapshot,
  page: "Discover" | "Library",
) {
  const products = snapshot.products.filter(
    (p) =>
      page === "Discover" ||
      p.installed !== null ||
      (p.source === "plugins" && !!p.details.state.active),
  );
  return {
    products,
    warnings: snapshot.feeds.flatMap((feed) =>
      feed.warning ? [{ source: feed.source, message: feed.warning }] : [],
    ),
  };
}

// Older detail and operation views still dispatch local IDs.
export function fixtureSnapshot(snapshot: CatalogSnapshot): Snapshot {
  const feed = snapshot.feeds.find((f) => f.source === "fixtures");
  if (!feed) throw new Error("Fixture catalog unavailable");
  return {
    profile: "Isolated test profile",
    launcherVersion: snapshot.launcherVersion,
    revision: snapshot.revision,
    status: feed.status,
    folder: snapshot.folder ?? undefined,
    lastSuccess: feed.lastSuccess ?? undefined,
    retryAt: feed.retryAt ?? undefined,
    products: snapshot.products.flatMap((p) =>
      p.source === "fixtures" ? [p.details] : [],
    ),
    operations: snapshot.operations.map((op) => ({
      ...op,
      productId: op.productId.replace(/^fixtures:/, ""),
    })),
  };
}

// A legacy card may narrow an action further (e.g. require explicit selection
// for a downgrade). It cannot enable a release the native projection blocked.
export function canChangeRelease(
  product: import("./models").CatalogProduct | undefined,
  version: string,
  operation: string,
) {
  if (!product) return true;
  if (operation === "remove")
    return (
      product.actions.includes("uninstall") && product.installed === version
    );
  return product.releases.some(
    (r) =>
      r.version === version &&
      !r.reason &&
      (operation === "install"
        ? ["install", "switch", "update", "rollback"].includes(r.action ?? "")
        : r.action === operation),
  );
}
