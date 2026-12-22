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
  const presets = screen.getByRole("checkbox", { name: "Factory presets" });
  expect(presets).toBeChecked();
  await u.tab();
  expect(presets).toHaveFocus();
  await u.keyboard(" ");
  expect(presets).not.toBeChecked();
  expect(screen.getByLabelText("VST3")).toBeChecked();
  await u.keyboard(" ");
  expect(presets).toBeChecked();
  await u.click(screen.getByLabelText("Documentation"));
  expect(screen.getByText(/1.12 KiB/)).toBeVisible();
  expect(screen.getByText(/Managed presets/)).toBeVisible();
  expect(screen.getByText(/No tested hosts/)).toBeVisible();
  const trigger = screen.getByRole("button", { name: "Review selection" });
  await u.click(trigger);
  expect(screen.getByText(/No administrator access/)).toBeVisible();
  expect(screen.getByText(/rescan/i)).toBeVisible();
  await u.click(screen.getByText("Close"));
  expect(trigger).toHaveFocus();
});
