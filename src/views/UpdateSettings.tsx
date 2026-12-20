import type { ProductData, Send } from "../bridge/models";
import type { Change } from "../bridge/client";
import { Button } from "../components/ui/button";
export function UpdateSettings({ p, run }: { p: ProductData; run: Send }) {
  function set(change: Change) {
    void run({
      command: "setPreference",
      productId: p.id,
      revision: p.revision,
      change,
    });
  }
  return (
    <section className="setting">
      <div>
        <h2>{p.name} updates</h2>
        <label>
          <input
            type="checkbox"
            checked={!!p.automatic}
            onChange={(e) =>
              set({ type: "automatic", value: e.target.checked })
            }
          />{" "}
          Update automatically
        </label>
        <p>
          {p.pin
            ? "Pinned to " + p.pin + " · Automatic updates paused"
            : p.automatic
              ? "Install verified updates after a catalog check."
              : "Ask before downloading each update."}
        </p>
      </div>
      <Button
        variant="outline"
        disabled={!p.pin && p.health !== "ready"}
        onClick={() => set({ type: p.pin ? "unpin" : "pinCurrent" })}
      >
        {p.pin ? "Unpin" : "Pin current version"}
      </Button>
    </section>
  );
}
