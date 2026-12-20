import { size } from "./format";
import { useRef, useState } from "react";
import { Button } from "../components/ui/button";
export type Part = {
  id: string;
  label: string;
  required: boolean;
  selected: boolean;
  requires: string[];
  bytes: number;
  location: string;
};
export function PluginSelection({
  parts,
  installed,
  disabled,
  review: onReview,
}: {
  parts: Part[];
  installed?: boolean;
  disabled?: boolean;
  review?: (ids: string[]) => void;
}) {
  const [selected, setSelected] = useState(() =>
    parts.filter((p) => p.selected).map((p) => p.id),
  );
  const [review, setReview] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const required = new Set(parts.filter((p) => p.required).map((p) => p.id));
  const on = new Set([...required, ...selected]);
  for (const id of on)
    for (const dependency of parts.find((p) => p.id === id)?.requires ?? []) {
      required.add(dependency);
      on.add(dependency);
    }
  const total = parts.reduce((sum, p) => sum + (on.has(p.id) ? p.bytes : 0), 0);
  function close() {
    setReview(false);
    trigger.current?.focus();
  }
  return (
    <section className="parts">
      <div className="setting">
        <div>
          <h2>Components</h2>
          <p>VST3 · No tested hosts in this isolated profile</p>
        </div>
        <strong>{size(total)} selected</strong>
      </div>
      {parts.map((p) => (
        <div className="setting" key={p.id}>
          <div>
            <label>
              <input
                type="checkbox"
                checked={on.has(p.id)}
                disabled={required.has(p.id)}
                onChange={(e) =>
                  setSelected(
                    e.target.checked
                      ? [...selected, p.id]
                      : selected.filter((id) => id !== p.id),
                  )
                }
              />
              {p.label}
            </label>
            <p>
              {required.has(p.id) && (
                <strong className="required">Required · </strong>
              )}
              {p.location}
            </p>
          </div>
          <small>{size(p.bytes)}</small>
        </div>
      ))}
      <Button
        ref={trigger}
        className="mt-5"
        disabled={
          disabled ||
          (!!installed && parts.every((p) => p.selected === on.has(p.id)))
        }
        onClick={() =>
          onReview
            ? onReview(parts.filter((p) => on.has(p.id)).map((p) => p.id))
            : setReview(true)
        }
      >
        {onReview
          ? installed
            ? "Review changes"
            : "Install"
          : "Review selection"}
      </Button>
      {review && (
        <dialog
          open={
            typeof HTMLDialogElement.prototype.showModal !== "function" ||
            undefined
          }
          ref={(node) => {
            if (node && !node.open) node.showModal?.();
          }}
          aria-label="Component preview"
          onCancel={close}
        >
          <h2>Isolated preview</h2>
          <ul className="my-5">
            {parts
              .filter((p) => on.has(p.id))
              .map((p) => (
                <li key={p.id}>
                  {p.label} · {p.location}
                </li>
              ))}
          </ul>
          <p>
            No administrator access is requested. This preview does not install
            files or rescan a host.
          </p>
          <footer>
            <Button onClick={close} className="mt-5">
              Close
            </Button>
          </footer>
        </dialog>
      )}
    </section>
  );
}
