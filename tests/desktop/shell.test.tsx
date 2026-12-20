import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, it, vi } from "vitest";
import { Button } from "../../src/components/ui/button";

it("supports keyboard activation and ignores disabled actions", async () => {
  const user = userEvent.setup();
  const onClick = vi.fn();
  render(
    <>
      <Button disabled onClick={onClick}>
        Unavailable
      </Button>
      <Button onClick={onClick}>Continue</Button>
    </>,
  );
  await user.click(screen.getByText("Unavailable"));
  await user.tab();
  expect(screen.getByText("Continue")).toHaveFocus();
  await user.keyboard("{Enter}");
  expect(onClick).toHaveBeenCalledTimes(1);
});
