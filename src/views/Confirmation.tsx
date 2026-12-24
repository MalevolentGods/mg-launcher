import type { ReactNode } from "react";
import { useLayoutEffect, useRef, useState } from "react";
import { category, type ProductData, type Quote } from "../bridge/models";
import { Button } from "../components/ui/button";
import { size } from "./format";
const titles = {
  install: "Install",
  components: "Manage",
  uninstall: "Uninstall",
  restore: "Restore",
  update: "Update",
  repair: "Repair",
};
export function componentName(p: ProductData, id: string) {
  return (
    p.parts?.find((part) => part.id === id)?.label ??
    (id === "portable" ? category[p.category] : id)
  );
}
export function Confirmation({
  p,
  quote,
  close,
  confirm,
}: {
  p: ProductData;
  quote: Quote;
  close: () => void;
  confirm: () => void;
}) {
  function componentNames(ids: string[]) {
    return ids.map((id) => componentName(p, id)).join(", ");
  }
  return (
    <ReviewDialog
      close={close}
      action={
        quote.elevation === false ? (
          <Button onClick={confirm}>
            {quote.action === "components"
              ? "Apply changes"
              : "Confirm " + quote.action}
          </Button>
        ) : null
      }
    >
      <h2 id="install-title">
        {titles[quote.action]} {p.name} {quote.version ?? p.version}
      </h2>
      {quote.action === "uninstall" && (
        <p>
          Remove managed files and the local backup. Personal files and
          preferences stay in place. Any pin will be cleared.
        </p>
      )}
      {quote.action === "restore" && (
        <p>
          This pins {quote.version} and replaces any existing pin.{" "}
          {quote.healthy === false
            ? "The verified backup stays available."
            : "The current version becomes your local backup."}
        </p>
      )}
      {quote.action === "update" && (
        <p>
          The current version replaces the previous backup.{" "}
          {p.pin && "This clears your version pin."}
        </p>
      )}
      <dl>
        {[
          ["Components", componentNames(quote.components) || "None"],
          ...(quote.removed?.length
            ? [["Remove", componentNames(quote.removed)]]
            : []),
          ...(quote.action === "uninstall" && quote.backup
            ? [["Remove backup", quote.backup]]
            : []),
          ["Download", size(quote.bytes)],
          ["Peak disk space", size(quote.peak)],
          ["Location", quote.destinations?.join("\n") ?? quote.destination],
          [
            "Permissions",
            quote.elevation === false
              ? "Current user · No administrator access"
              : quote.elevation === true
                ? "Administrator access required. Cannot confirm this action."
                : "Permissions unavailable. Cannot confirm this action.",
          ],
        ].map(([label, value]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd
              title={
                label === "Download" || label === "Peak disk space"
                  ? (label === "Download"
                      ? quote.bytes
                      : quote.peak
                    ).toLocaleString() + " bytes"
                  : undefined
              }
              className="whitespace-pre-line"
            >
              {value}
            </dd>
          </div>
        ))}
      </dl>
    </ReviewDialog>
  );
}
export function ReviewDialog({
  close,
  action,
  children,
}: {
  close: () => void;
  action: ReactNode;
  children: ReactNode;
}) {
  const [cancelFocused, setCancelFocused] = useState(true);
  const dialog = useRef<HTMLDialogElement>(null);
  useLayoutEffect(() => {
    const el = dialog.current!;
    const trigger = document.activeElement;
    el.showModal?.();
    el.querySelector("button")?.focus();
    return () => {
      el.close?.();
      if (trigger instanceof HTMLElement && trigger.isConnected)
        trigger.focus();
    };
  }, []);
  return (
    <dialog
      ref={dialog}
      open={
        typeof HTMLDialogElement.prototype.showModal !== "function" || undefined
      }
      aria-labelledby="install-title"
      onCancel={close}
    >
      {children}{" "}
      <footer>
        <Button
          data-focused={cancelFocused}
          onFocus={() => setCancelFocused(true)}
          onBlur={() => setCancelFocused(false)}
          variant="ghost"
          onClick={close}
        >
          Cancel
        </Button>
        {action}{" "}
      </footer>
    </dialog>
  );
}
