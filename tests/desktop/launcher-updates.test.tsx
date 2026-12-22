import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, it, vi } from "vitest";
import { LauncherUpdates } from "../../src/LauncherUpdates";
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke);
const update = {
  version: "0.1.0-preview.3",
  notes: "New library tools",
  offer: "signed-offer",
};
const current = "0.1.0-preview.2";
afterEach(() => {
  vi.useRealTimers();
  vi.resetAllMocks();
});

it("checks on startup and six hours later, then waits for confirmation", async () => {
  vi.useFakeTimers();
  const working = vi.fn();
  call
    .mockResolvedValueOnce({ current, update: null })
    .mockResolvedValue({ current, update });
  const view = render(<LauncherUpdates busy={false} working={working} />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(0);
  });
  expect(call).toHaveBeenCalledTimes(1);
  expect(screen.getByText(/MG Launcher 0.1.0-preview.2/)).toBeVisible();
  await act(async () => {
    await vi.advanceTimersByTimeAsync(21600000);
  });
  expect(call).toHaveBeenCalledTimes(2);
  expect(screen.getByText(update.notes)).toBeVisible();
  fireEvent.click(screen.getByText("Later"));
  expect(screen.queryByText(update.notes)).toBeNull();
  await act(async () => {
    fireEvent.click(screen.getByText("Check for launcher updates"));
  });
  view.rerender(<LauncherUpdates busy working={working} />);
  expect(screen.getByText("Update and restart")).toBeDisabled();
  view.rerender(<LauncherUpdates busy={false} working={working} />);
  call.mockRejectedValueOnce("Invalid signature");
  await act(async () => {
    fireEvent.click(screen.getByText("Update and restart"));
  });
  expect(call).toHaveBeenLastCalledWith("dispatch", {
    request: { action: "updateLauncher", offer: update.offer },
  });
  expect(screen.getByText(/Invalid signature/)).toBeVisible();
  expect(working).toHaveBeenLastCalledWith("");
  view.unmount();
  await vi.advanceTimersByTimeAsync(21600000);
  expect(call).toHaveBeenCalledTimes(4);
});
it("recovers from an offline check without blocking the library", async () => {
  call
    .mockRejectedValueOnce("offline")
    .mockResolvedValueOnce({ current, update: null });
  render(<LauncherUpdates busy={false} working={vi.fn()} />);
  expect(await screen.findByText(/check unavailable/)).toBeVisible();
  fireEvent.click(screen.getByText("Check for launcher updates"));
  expect(await screen.findByText("Up to date")).toBeVisible();
});
