import { render, screen, fireEvent, act } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { GameCard } from "../../src/views/GameCard";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
function card(id = "dans-grove") {
  vi.mocked(invoke).mockReset();
  const send = vi.fn().mockResolvedValue(undefined);
  render(
    <GameCard
      game={{
        id,
        title: "Game",
        description: "",
        genre: "",
        os: "Windows",
        installed: "v0.6.0-alpha.3",
        enabled: true,
        versions: [],
        connect: true,
      }}
      busy={false}
      ask={vi.fn()}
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
