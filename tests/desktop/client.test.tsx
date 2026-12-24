import { it, expect, vi } from "vitest";
import { connect } from "../../src/bridge/client";
it("reloads snapshots on subscription, gaps and reconnect", async () => {
  const load = vi.fn(async () => ({
    revision: 0,
    products: [],
    operations: [],
  }));
  const delta = vi.fn();
  const session = connect(load, vi.fn(), delta);
  await session.reconnect();
  await session.event({ kind: "libraryChanged", sequence: 1, revision: 1 });
  load.mockResolvedValue({ revision: 3, products: [], operations: [] });
  await session.event({ kind: "libraryChanged", sequence: 3, revision: 3 });
  await session.event({ kind: "libraryChanged", sequence: 3, revision: 3 });
  expect(delta).toHaveBeenCalledTimes(1);
  await session.reconnect();
  expect(load).toHaveBeenCalledTimes(3);
});
