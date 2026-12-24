import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, it, vi } from "vitest";
import { ProductCard } from "../../src/views/ProductCard";
import type { LiveProduct } from "../../src/views/ReleaseReview";
import type { Operation } from "../../src/bridge/models";
import examples from "../fixtures/catalog-parity.json";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
afterEach(() => vi.resetAllMocks());

function game() {
  const p = structuredClone(examples.live.products[0]) as LiveProduct;
  if (p.source !== "games") throw Error("Missing game");
  p.activeDigest = "old";
  p.review = "game-review";
  p.repairable = true;
  p.details.versions.push({
    ...p.details.versions[2],
    tag: "v0.9.0",
    digest: "prior",
  });
  p.releases.push({
    version: "v0.9.0",
    reference: "prior",
    action: "rollback",
    reason: null,
  });
  return p;
}
function plugin() {
  const p = structuredClone(
    examples.live.products.find((p) => p.source === "plugins"),
  ) as LiveProduct;
  if (p.source !== "plugins") throw Error("Missing plugin");
  const d = p.details;
  p.review = "plugin-review";
  p.installed = d.installed = "v1.0.0";
  p.activeDigest = d.state.active = "active";
  p.actions = ["uninstall", "prereleases", "automatic", "pin"];
  d.state.backup = "backup";
  d.offlineBackup = { tag: "v0.8.0", digest: "backup", compatible: true };
  d.conflict = "";
  d.adopt = null;
  p.reason = null;
  const v = {
    ...d.versions[0],
    compatible: true,
    approved: true,
    beta: false,
    hold: undefined,
    results: [],
    minimum: "14",
    disk: 200,
    size: 120,
  };
  d.versions = [
    { ...v, tag: "v1.1.0", digest: "new" },
    { ...v, tag: "v1.0.0", digest: "active" },
  ];
  p.releases = [
    { version: "v1.1.0", action: "update", reference: "new", reason: null },
    { version: "v1.0.0", action: null, reference: "active", reason: null },
    { version: "v0.8.0", action: "restore", reference: "backup", reason: null },
  ];
  return p;
}
function setup(p: LiveProduct, operation?: Operation) {
  const send = vi.fn().mockResolvedValue(true);
  const props = {
    busy: false,
    detail: false,
    open: vi.fn(),
    send,
    downloads: vi.fn(),
    operation,
  };
  const view = render(<ProductCard product={p} {...props} />);
  return {
    send,
    user: userEvent.setup(),
    update: (product: LiveProduct) =>
      view.rerender(<ProductCard product={product} {...props} />),
  };
}
const button = (name: string) => screen.getByRole("button", { name });

it("keeps keyboard focus on the visible face and separates rollback from the normal update", async () => {
  const { user, send } = setup(game());
  const gear = button("Pilot settings");
  expect(screen.queryByRole("combobox")).toBeNull();
  expect(screen.queryByRole("button", { name: "Verify" })).toBeNull();
  gear.focus();
  await user.keyboard("{Enter}");
  expect(button("Done")).toHaveFocus();
  expect(screen.queryByRole("button", { name: "Play" })).toBeNull();
  expect(screen.getAllByRole("checkbox")).toHaveLength(3);
  await user.selectOptions(screen.getByRole("combobox"), "v0.9.0");
  await user.click(button("Roll back"));
  expect(screen.getByRole("dialog")).toHaveAccessibleName(
    /Roll back Pilot v0.9.0/,
  );
  await user.click(button("Cancel"));
  expect(button("Roll back")).toHaveFocus();
  await user.click(button("More options"));
  expect(button("Back to settings")).toHaveFocus();
  expect(button("Repair")).toBeEnabled();
  await user.keyboard("{Escape}");
  expect(button("More options")).toHaveFocus();
  await user.keyboard("{Escape}");
  expect(gear).toHaveFocus();
  expect(send).not.toHaveBeenCalled();
  await user.click(button("Update"));
  expect(screen.getByRole("dialog")).toHaveAccessibleName(
    /Update Pilot v2.0.0/,
  );
  await user.click(button("Accept and continue"));
  expect(send).toHaveBeenCalledWith(
    expect.objectContaining({
      action: "install",
      tag: "v2.0.0",
      digest: "new",
    }),
    expect.any(String),
  );
});

it("keeps plugin maintenance, path, offline restore and settings on their own card", async () => {
  const p = plugin();
  const { user, send, update } = setup(p);
  expect(screen.queryByRole("button", { name: "Play" })).toBeNull();
  expect(button("Update")).toBeEnabled();
  await user.click(button(p.name + " settings"));
  await user.click(button("Verify"));
  expect(await screen.findByRole("status")).toHaveTextContent(
    "Installed files verified.",
  );
  await user.click(button("Show folder"));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: expect.objectContaining({
      command: "maintain",
      product: p.id,
      digest: "active",
      action: "reveal",
    }),
  });
  await user.click(screen.getByLabelText("Pin installed version"));
  expect(send).toHaveBeenCalledWith(
    {
      action: "pluginSetting",
      setting: "pin",
      enabled: true,
      id: p.details.id,
    },
    expect.any(String),
  );
  await user.click(button("More options"));
  expect(screen.getByText(p.details.path)).toBeVisible();
  await user.click(button("Restore v0.8.0 offline"));
  const dialog = within(screen.getByRole("dialog"));
  expect(dialog.getByText(/version will be pinned/)).toBeVisible();
  expect(dialog.getByText("Confirm restore")).toBeEnabled();
  const changed = structuredClone(p);
  changed.details.state.backup = "other";
  update(changed);
  expect(dialog.getByText("Confirm restore")).toBeDisabled();
  await user.click(button("Cancel"));
  await user.click(button("Done"));
  expect(button(p.name + " settings")).toHaveFocus();
});

it("keeps prerelease-only plugin installation blocked until the preference is confirmed by the catalog", async () => {
  const p = plugin();
  p.installed = p.details.installed = null;
  p.activeDigest = p.details.state.active = "";
  p.details.state.beta = false;
  p.details.versions = [{ ...p.details.versions[0], beta: true }];
  p.releases = [
    {
      ...p.releases[0],
      action: "install",
      reason: "Prerelease opt-in required",
    },
  ];
  const { user, send, update } = setup(p);
  expect(
    screen.queryByRole("button", { name: p.name + " settings" }),
  ).toBeNull();
  await user.click(button("Install"));
  const confirm = button("Confirm install");
  expect(confirm).toBeDisabled();
  await user.click(screen.getByLabelText("Include prereleases"));
  expect(confirm).toBeDisabled();
  expect(send).toHaveBeenCalledTimes(1);
  const next = structuredClone(p);
  next.review = "new review";
  next.details.state.beta = true;
  next.releases[0].reason = null;
  update(next);
  expect(confirm).toBeEnabled();
  expect(screen.getByRole("combobox")).toHaveValue("v1.1.0");
  await user.click(confirm);
  expect(send).toHaveBeenLastCalledWith(
    {
      action: "pluginChange",
      operation: "install",
      id: p.details.id,
      digest: "new",
    },
    expect.any(String),
  );
});

it("does not accept an install after a failed preference save or a changed review", async () => {
  const p = game();
  p.installed = p.details.installed = null;
  p.activeDigest = undefined;
  p.releases.forEach((r) => {
    r.action = "install";
  });
  const { user, send, update } = setup(p);
  send.mockResolvedValueOnce(false);
  await user.click(button("Install"));
  const confirm = button("Accept and continue");
  expect(confirm).toBeEnabled();
  await user.click(screen.getByText("Version options"));
  await user.click(screen.getByLabelText("Include prereleases"));
  expect(screen.getByRole("alert")).toHaveTextContent("Could not save");
  expect(confirm).toBeDisabled();
  await user.click(button("Cancel"));
  await user.click(button("Install"));
  update({ ...p, review: "different" });
  expect(button("Accept and continue")).toBeDisabled();
  expect(send).toHaveBeenCalledTimes(1);
});

it("leaves recovery accessible before installation and does not offer a second install", () => {
  const p = game();
  p.installed = p.details.installed = null;
  p.activeDigest = undefined;
  setup(p, {
    id: "op",
    name: p.name,
    productId: p.id,
    action: "install",
    phase: "recovering",
    bytes: 0,
    total: 1,
    position: 0,
    actions: ["retry"],
  });
  expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Pilot settings" })).toBeNull();
  fireEvent.click(button("Retry recovery"));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: expect.objectContaining({ action: "recover", product: p.id }),
  });
});

it("preserves the selected stable version and rejects replaced files during prerelease changes", async () => {
  const p = game();
  p.installed = p.details.installed = null;
  p.activeDigest = undefined;
  p.releases.forEach((r) => {
    r.action = "install";
  });
  const { user, update } = setup(p);
  await user.click(button("Install"));
  await user.click(screen.getByText("Version options"));
  await user.selectOptions(screen.getByRole("combobox"), "v1.0.0");
  await user.click(screen.getByLabelText("Include prereleases"));
  const next = structuredClone(p);
  next.details.enabled = true;
  next.review = "enabled";
  next.releases[0].reason = null;
  update(next);
  expect(screen.getByRole("combobox")).toHaveValue("v1.0.0");
  expect(button("Accept and continue")).toBeEnabled();
  await user.click(screen.getByLabelText("Include prereleases"));
  const replaced = structuredClone(p);
  replaced.details.versions[2].digest = "replaced";
  replaced.review = "changed";
  update(replaced);
  expect(screen.getByRole("alert")).toHaveTextContent("This release changed");
  expect(button("Accept and continue")).toBeDisabled();
});

it("honors pins and skipped updates while keeping manual maintenance available", async () => {
  const p = plugin();
  p.details.state.pin = true;
  const { user, update } = setup(p);
  expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
  await user.click(button(p.name + " settings"));
  expect(screen.getByRole("combobox")).toBeDisabled();
  expect(button("Verify")).toBeEnabled();
  await user.click(button("Done"));
  const next = structuredClone(p);
  next.details.state.pin = false;
  next.declined = "new";
  update(next);
  expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
  await user.click(button(p.name + " settings"));
  await user.click(button("More options"));
  expect(button("Allow v1.1.0")).toBeEnabled();
});
