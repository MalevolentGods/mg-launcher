import {
  render,
  screen,
  fireEvent,
  act,
  waitFor,
} from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { App } from "../../src/App";
import { AccountControl } from "../../src/views/AccountControl";
import { ProductCard } from "../../src/views/ProductCard";
import type { LiveProduct } from "../../src/views/ReleaseReview";
import examples from "../fixtures/catalog-parity.json";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: class {} }));
function card(id = "dans-grove", signed = false, enabled = true) {
  vi.mocked(invoke).mockReset();
  const send = vi.fn().mockResolvedValue(true);
  const p = structuredClone(examples.live.products[0]) as LiveProduct;
  if (p.source !== "games") throw Error("Missing game");
  p.id = `games:${id}`;
  p.details.id = id;
  p.installed = p.details.installed = "v0.6.0-alpha.3";
  p.details.connect = enabled && ["dans-grove", "heavy-ordnance"].includes(id);
  render(
    <ProductCard
      product={p}
      account={{ status: signed ? "signedIn" : "signedOut" }}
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
  const send = card("dans-grove", true);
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
  const send = card("dans-grove", true);
  vi.mocked(invoke)
    .mockRejectedValueOnce("MG Connect is unavailable.")
    .mockResolvedValueOnce({ status: "expired" });
  click("Host online");
  await screen.findByText("Retry");
  expect(screen.getByRole("status").textContent).toContain(
    "MG Connect is unavailable.",
  );
  click("Retry");
  await screen.findByText(/Sign in again/);
  click("Play");
  expect(send).toHaveBeenCalled();
});
it("keeps guest joins separate from sign-in and normal play", async () => {
  card();
  vi.mocked(invoke).mockResolvedValueOnce({ status: "started" });
  expect(screen.queryByText("Host online")).toBeNull();
  click("Join by invite");
  await screen.findByText(/enter your invite/);
  expect(invoke).toHaveBeenCalledWith("dispatch", {
    request: {
      action: "connect",
      operation: "join",
      game: "dans-grove",
      ticket: expect.any(String),
    },
  });
});

it.each([
  [true, "Host online", "host", /Copy the invite/],
  [false, "Join by invite", "join", /Enter your invite/],
  [true, "Play online", "join", /Enter your invite/],
] as const)(
  "launches Heavy Ordnance with %s %s",
  async (signed, button, operation, hint) => {
    card("heavy-ordnance", signed);
    vi.mocked(invoke).mockResolvedValueOnce({ status: "started" });
    click(button);
    await screen.findByText(hint);
    expect(invoke).toHaveBeenCalledWith("dispatch", {
      request: expect.objectContaining({ operation, game: "heavy-ordnance" }),
    });
    expect(screen.queryByText(/in your grove/)).toBeNull();
  },
);

it("offers only local play without a configured service", () => {
  const send = card("dans-grove", false, false);
  expect(screen.queryByText("Join by invite")).toBeNull();
  expect(screen.queryByText("Host online")).toBeNull();
  click("Play");
  expect(send).toHaveBeenCalled();
  expect(invoke).not.toHaveBeenCalled();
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
    vi.mocked(invoke).mockReset().mockResolvedValueOnce({ status: "sent" });
    render(
      <AccountControl
        account={{ status: "signedOut" }}
        opening={false}
        refresh={vi.fn()}
      />,
    );
    click("MG Connect Sign in");
    expect(await screen.findByLabelText("Email address")).toBe(
      document.activeElement,
    );
    click(link);
    const email = screen.getByLabelText("Email address");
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
    const password = screen.getByLabelText("New password");
    fireEvent.change(code, { target: { value: "12345678" } });
    for (const value of ["Grov!42", "Grove!!!", "Grove123", "Grove12 "]) {
      fireEvent.change(password, { target: { value } });
      click("Verify and sign in");
      expect(await screen.findByText(/Use 8 to 256/)).toBeTruthy();
      expect(invoke).toHaveBeenCalledTimes(1);
    }
    fireEvent.change(password, { target: { value: "Grove!42" } });
    vi.mocked(invoke).mockResolvedValueOnce({ status: "sent" });
    click("Verify and sign in");
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(2));
    fireEvent.keyDown(code, { key: "Escape" });
    expect(screen.queryByLabelText("Email")).toBeNull();
    expect(
      screen.getByRole("button", { name: "MG Connect Sign in" }),
    ).toHaveFocus();
  },
);

it.each([true, false])(
  "signs in from an empty library with remember=%s and preserves search",
  async (remember) => {
    const requests: Record<string, unknown>[] = [];
    vi.mocked(invoke)
      .mockReset()
      .mockImplementation(async (name, args) => {
        if (name === "subscribe") return;
        const { request } = args as { request: Record<string, unknown> };
        if (request.command === "catalogSnapshot")
          return {
            ...examples.live,
            products: [],
            account: { status: "signedOut" },
          };
        if (request.action === "connect") {
          requests.push(request);
          return { status: "ready" };
        }
        return {};
      });
    render(<App />);
    const account = await screen.findByRole("button", {
      name: "MG Connect Sign in",
    });
    const search = screen.getByLabelText("Search catalog");
    fireEvent.change(search, { target: { value: "grove" } });
    fireEvent.click(account);
    const checkbox = screen.getByLabelText("Keep me signed in");
    expect(checkbox).toBeChecked();
    if (!remember) fireEvent.click(checkbox);
    fireEvent.change(screen.getByLabelText("Email address"), {
      target: { value: "player@example.org" },
    });
    fireEvent.change(screen.getByLabelText("Password"), {
      target: { value: "temporary test password" },
    });
    await act(async () => click("Sign in"));
    expect(requests).toEqual([
      expect.objectContaining({ operation: "login", remember }),
    ]);
    expect(search).toHaveValue("grove");
    expect(account).toHaveFocus();
  },
);

it.each(["saved", "signedIn"] as const)(
  "offers both actions with a %s session, with sign-out only in the header",
  async (status) => {
    vi.mocked(invoke)
      .mockReset()
      .mockImplementation(async (name, args) => {
        if (name === "subscribe") return;
        const { request } = args as {
          request: { command: string; operation: string };
        };
        if (request.command === "catalogSnapshot") {
          const p = structuredClone(examples.live.products[0]);
          return {
            ...examples.live,
            account: {
              status,
              legacy: status === "saved",
              email: "player@example.org",
            },
            products: [
              {
                ...p,
                id: "games:dans-grove",
                details: { ...p.details, id: "dans-grove", connect: true },
              },
            ],
          };
        }
        return {
          status: request.operation === "logout" ? "signedOut" : "started",
        };
      });
    render(<App />);
    await screen.findByText("Host online");
    expect(screen.queryByText("Sign out")).toBeNull();
    expect(screen.queryByText("player@example.org")).toBeNull();
    await act(async () => click("Play online"));
    expect(invoke).toHaveBeenCalledWith("dispatch", {
      request: expect.objectContaining({
        operation: "join",
        game: "dans-grove",
      }),
    });
    click(
      status === "saved" ? "MG Connect Session saved" : "MG Connect Signed in",
    );
    expect(screen.getByText("player@example.org")).toBeVisible();
    await act(async () => click("Sign out"));
    expect(invoke).toHaveBeenLastCalledWith("dispatch", {
      request: expect.objectContaining({ operation: "logout" }),
    });
  },
);
it("runs one background check, allows retry and distinguishes expiry", async () => {
  vi.mocked(invoke).mockReset().mockResolvedValue({ status: "unavailable" });
  const props = { opening: false, refresh: vi.fn() };
  const view = render(
    <AccountControl {...props} account={{ status: "checking" }} />,
  );
  await act(async () => {});
  expect(invoke).toHaveBeenCalledTimes(1);
  view.rerender(
    <AccountControl {...props} account={{ status: "unavailable" }} />,
  );
  click("MG Connect Unavailable");
  await act(async () => click("Retry"));
  expect(invoke).toHaveBeenLastCalledWith("dispatch", {
    request: expect.objectContaining({ operation: "status" }),
  });
  view.rerender(<AccountControl {...props} account={{ status: "expired" }} />);
  expect(
    screen.getByText("Sign in again", { selector: "small" }),
  ).toBeVisible();
});

it("shows a storage failure in the header while keeping the current sign-in", () => {
  const warning = "Your session couldn’t be saved.";
  render(
    <AccountControl
      account={{ status: "signedIn", warning }}
      opening={false}
      refresh={vi.fn()}
    />,
  );
  click("MG Connect This run only");
  expect(screen.getByRole("alert")).toHaveTextContent(warning);
  expect(screen.getByRole("button", { name: "Sign out" })).toBeVisible();
});

it("shows sign-in immediately if the player signs out during startup verification", async () => {
  let finish!: () => void;
  vi.mocked(invoke)
    .mockReset()
    .mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          finish = resolve;
        }),
    )
    .mockResolvedValue({});
  const props = { opening: false, refresh: vi.fn() };
  const view = render(
    <AccountControl {...props} account={{ status: "checking" }} />,
  );
  click("MG Connect Checking…");
  await act(async () => click("Sign out"));
  view.rerender(
    <AccountControl {...props} account={{ status: "signedOut" }} />,
  );
  click("MG Connect Sign in");
  expect(screen.getByLabelText("Email address")).toHaveFocus();
  await act(async () => finish());
  expect(screen.getByLabelText("Email address")).toHaveFocus();
});

it("sends a room invite and passes an incoming friend's room to the game", async () => {
  card("dans-grove", true);
  const code = "A12BC34DE56FA78BC90D";
  const result = {
    id: "123456ABCD99",
    name: "Pip",
    hosting: true,
    friends: [
      { id: "123456ABCDEF", name: "Mara", state: "friend", invite: code },
    ],
  };
  vi.mocked(invoke)
    .mockResolvedValueOnce(result)
    .mockResolvedValueOnce(result)
    .mockResolvedValueOnce({ status: "started" });
  fireEvent.click(screen.getByText("Friends & invites"));
  await screen.findByText("Mara");
  click("Invite");
  await screen.findByText(/Invitation sent/);
  expect(invoke).toHaveBeenLastCalledWith("dispatch", {
    request: expect.objectContaining({
      operation: "friends",
      game: "invite",
      code: "123456ABCDEF",
    }),
  });
  click("Join Grove");
  await screen.findByText("Load your Grove to join.");
  expect(invoke).toHaveBeenLastCalledWith("dispatch", {
    request: expect.objectContaining({
      operation: "join",
      game: "dans-grove",
      code,
    }),
  });
});
