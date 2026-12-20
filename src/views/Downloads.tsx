import type { Operation, Send } from "../bridge/models";
import { Button } from "../components/ui/button";
export function Downloads({ items, run }: { items: Operation[]; run: Send }) {
  return !items.length ? (
    <p className="empty">
      No downloads yet. Choose a product in Discover to get started.
    </p>
  ) : (
    <div className="downloads">
      {items.map((op) => (
        <section key={op.id} aria-label={op.name} className="setting">
          <div className="grow min-w-0">
            <small>
              #{op.position} · {op.action}
              {op.attempt ? " · Attempt " + (op.attempt + 1) : ""}
            </small>
            <h2>{op.name}</h2>
            <p role="status">
              {["recovering", "committed"].includes(op.phase)
                ? "Recovery paused"
                : op.phase}{" "}
              {op.guidance && " · " + op.guidance}
            </p>
            {op.retryAt && (
              <p>Retry after {new Date(op.retryAt * 1000).toLocaleString()}</p>
            )}
            {op.total > 0 && (
              <>
                <progress
                  aria-label={op.name + " transfer"}
                  value={op.bytes}
                  max={op.total}
                />
                <small>
                  {op.bytes.toLocaleString()} / {op.total.toLocaleString()}{" "}
                  bytes{" "}
                  {op.speed
                    ? " · " + Math.round(op.speed / 1024) + " KB/s"
                    : ""}
                </small>
              </>
            )}
          </div>
          <div className="flex gap-2">
            {op.actions.map((action) => (
              <Button
                key={action}
                variant="outline"
                onClick={() =>
                  run({ command: "control", operationId: op.id, action })
                }
              >
                {action[0].toUpperCase() + action.slice(1)}
              </Button>
            ))}
          </div>
        </section>
      ))}
    </div>
  );
}
