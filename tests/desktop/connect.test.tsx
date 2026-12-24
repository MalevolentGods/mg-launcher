import { render, screen, fireEvent, act } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { ProductCard } from "../../src/views/ProductCard";
import type { LiveProduct } from "../../src/views/ReleaseReview";
import examples from "../fixtures/catalog-parity.json";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
function card(id = "dans-grove", signed = false, enabled = true) {
  vi.mocked(invoke).mockReset();
  const send = vi.fn().mockResolvedValue(true);
  const p = structuredClone(examples.live.products[0]) as LiveProduct;
  if (p.source !== "games") throw Error("Missing game");
  p.id = `games:${id}`;
  p.details.id = id;
  p.installed = p.details.installed = "v0.6.0-alpha.3";
  p.details.connect = enabled;
  p.details.connectSignedIn = signed;
  render(
    <ProductCard
      product={p}
      busy={false}
      detail={false}
      open={vi.fn()}
      downloads={vi.fn()}
      send={send}
    />,
  );
  return send;
}
const click = (name: string) =>
  fireEvent.click(screen.getByRole("button", { name }));
it("does not contact Connect for local play or other games", () => {
  const send = card("other");
  expect(screen.queryByText("Host online")).toBeNull();
  click("Play");
  expect(send).toHaveBeenCalled();
  expect(invoke).not.toHaveBeenCalled();
});
it("launches locally even with a stalled host request and ignores its late response", async () => {
  const send = card();
  let finish!: (v: unknown) => void;
  vi.mocked(invoke)
    .mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          finish = resolve;
        }),
    )
    .mockResolvedValue({});
  click("Host online");
  expect(screen.getByRole("status").textContent).toContain(
    "Contacting MG Connect",
  );
  click("Play");
  expect(send).toHaveBeenCalledWith(
    { action: "play", id: "dans-grove" },
    expect.any(String),
  );
  expect(invoke).toHaveBeenLastCalledWith("dispatch", {
    request: expect.objectContaining({ operation: "cancel" }),
  });
  await act(async () => finish({ status: "login" }));
  expect(screen.queryByLabelText("Email")).toBeNull();
});
it("distinguishes service failure from expired sign-in and offers local launch", async () => {
  const send = card();
  vi.mocked(invoke)
    .mockRejectedValueOnce("MG Connect is unavailable.")
    .mockResolvedValueOnce({ status: "expired" });
  click("Host online");
  await screen.findByText("Retry");
  expect(screen.getByRole("status").textContent).toContain(
    "MG Connect is unavailable.",
  );
  click("Retry");
  await screen.findByText(/session has expired/);
  click("Play locally");
  expect(send).toHaveBeenCalled();
});
it("keeps guest joins separate from sign-in and normal play", async () => {
  card();
  vi.mocked(invoke).mockResolvedValueOnce({ status: "started" });
  click("Join online");
  await screen.findByText(/enter your invite/);
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: {
      action: "connect",
      operation: "join",
      ticket: expect.any(String),
    },
  });
});

it("offers only local play without a configured service", () => {
  const send = card("dans-grove", false, false);
  expect(screen.queryByText("Join online")).toBeNull();
  expect(screen.queryByText("Host online")).toBeNull();
  click("Play");
  expect(send).toHaveBeenCalled();
  expect(invoke).not.toHaveBeenCalled();
});
it("restores sign-out from native session state after a card remount", async () => {
  const send = card("dans-grove", true);
  expect(screen.getByText("Signed in to MG Connect")).toBeTruthy();
  expect(
    screen.getByRole("button", { name: "Sign out of MG Connect" }).textContent,
  ).toContain("Sign out");
  click("Pilot settings");
  expect(
    screen.queryByRole("button", { name: "Sign out of MG Connect" }),
  ).toBeNull();
  click("Done");
  click("Play");
  expect(send).toHaveBeenCalled();
  expect(invoke).not.toHaveBeenCalled();
  vi.mocked(invoke).mockResolvedValueOnce({ status: "signedOut" });
  await act(async () => click("Sign out of MG Connect"));
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: expect.objectContaining({ operation: "logout" }),
  });
});
it("cancels an in-flight host request when leaving the front of the card", async () => {
  card("dans-grove", true);
  vi.mocked(invoke)
    .mockImplementationOnce(() => new Promise(() => {}))
    .mockResolvedValue({});
  click("Host online");
  const first = vi.mocked(invoke).mock.calls[0][1] as {
    request: { ticket: string };
  };
  click("Pilot settings");
  expect(invoke).toHaveBeenLastCalledWith("dispatch", {
    request: {
      action: "connect",
      operation: "cancel",
      ticket: first.request.ticket,
    },
  });
});

it.each([
  ["Create account", "register"],
  ["Forgot password?", "reset"],
])(
  "keeps %s keyboard accessible through verification and Escape",
  async (link, operation) => {
    card();
    vi.mocked(invoke)
      .mockResolvedValueOnce({ status: "login" })
      .mockResolvedValueOnce({ status: "sent" });
    click("Host online");
    expect(await screen.findByLabelText("Email")).toBe(document.activeElement);
    click(link);
    const email = screen.getByLabelText("Email");
    expect(document.activeElement).toBe(email);
    fireEvent.change(email, { target: { value: "player@example.com" } });
    click("Email me a code");
    const code = await screen.findByLabelText("Verification code");
    expect(document.activeElement).toBe(code);
    expect(vi.mocked(invoke)).toHaveBeenLastCalledWith("dispatch", {
      request: expect.objectContaining({
        operation,
        email: "player@example.com",
      }),
    });
    expect(email.hasAttribute("readonly")).toBe(true);
    expect(screen.getByLabelText("New password")).toBeTruthy();
    fireEvent.keyDown(code, { key: "Escape" });
    expect(screen.queryByLabelText("Email")).toBeNull();
    expect(screen.getByRole("button", { name: "Host online" })).toBeTruthy();
  },
);
