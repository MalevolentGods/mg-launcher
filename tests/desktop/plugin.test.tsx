import { render, screen } from "@testing-library/react";
import { it, expect } from "vitest";
import userEvent from "@testing-library/user-event";
import { PluginSelection } from "../../src/views/PluginSelection";
it("shows fixture scope, required parts, preview totals and returns focus", async () => {
  const u = userEvent.setup();
  render(
    <PluginSelection
      parts={[
        {
          id: "vst3",
          label: "VST3",
          required: true,
          selected: true,
          bytes: 1024,
          location: "Test plugin folder",
          requires: [],
        },
        {
          id: "presets",
          label: "Factory presets",
          required: false,
          selected: true,
          bytes: 100,
          location: "Managed presets",
          requires: ["vst3"],
        },
        {
          id: "docs",
          label: "Documentation",
          required: false,
          selected: false,
          bytes: 25,
          location: "Managed docs",
          requires: [],
        },
      ]}
    />,
  );
  expect(screen.getByLabelText("VST3")).toBeDisabled();
  await u.click(screen.getByLabelText("Documentation"));
  expect(screen.getByText(/1,149 bytes/)).toBeVisible();
  expect(screen.getByText(/Managed presets/)).toBeVisible();
  expect(screen.getByText(/No tested hosts/)).toBeVisible();
  const trigger = screen.getByRole("button", { name: "Review selection" });
  await u.click(trigger);
  expect(screen.getByText(/No administrator access/)).toBeVisible();
  expect(screen.getByText(/rescan/i)).toBeVisible();
  await u.click(screen.getByText("Close"));
  expect(trigger).toHaveFocus();
});
