import { useId } from "react";
import { size, eta } from "./format";
import type { Operation, Send } from "../bridge/models";
import { Button } from "../components/ui/button";
type QueueProps = { items: Operation[]; run?: Send; showHistory?: boolean };
export function Downloads(
  props:
    | QueueProps
    | {
        items: Operation[];
        run?: Send;
        activity: { current: string; outcome: string };
      },
) {
  if (!("activity" in props)) return <Queue {...props} />;
  const { current, outcome } = props.activity;
  return (
    <>
      {(current || outcome || !props.items.length) && (
        <section className="setting">
          <div>
            <h2>{current ? "In progress" : "Installation status"}</h2>
            <p role="status">
              {current || outcome || "Start an installation in Discover."}
            </p>
          </div>
        </section>
      )}
      {props.items.length > 0 && (
        <Queue items={props.items} run={props.run} showHistory />
      )}
    </>
  );
}
function Queue({ items, run, showHistory }: QueueProps) {
  const group = useId();
  const history = items.filter((op) =>
    ["complete", "cancelled"].includes(op.phase),
  );
  const current = items.filter((op) => !history.includes(op));
  function card(op: Operation) {
    const statusId = group + "-" + op.id;
    const archived = history.includes(op);
    const restored = op.phase === "failed" && op.rolledBack;
    const recovery = ["recovering", "committed"].includes(op.phase);
    return (
      <section
        data-phase={op.phase}
        data-restored={restored || undefined}
        key={op.id}
        aria-label={op.name}
        className="setting"
      >
        <div className="grow min-w-0">
          <small>
            #{op.position} · {op.action}
            {op.attempt ? " · Attempt " + (op.attempt + 1) : ""}
          </small>
          <h2>{op.name}</h2>
          <p id={statusId} role="status" aria-atomic="true">
            {restored ? (
              <>
                <strong>
                  {op.restoredVersion
                    ? "Previous version restored"
                    : "Previous state restored"}
                </strong>
                <br />
                {op.restoredVersion &&
                  op.name + " " + op.restoredVersion + " is ready. "}
                The {op.action} was unsuccessful.
              </>
            ) : archived && op.rolledBack ? (
              "Previous state restored · Dismissed"
            ) : (
              <>
                {recovery
                  ? "Recovery paused"
                  : op.phase === "failed" && op.guidance
                    ? op.action + " stopped"
                    : op.phase}
                {!archived && op.guidance && " · " + op.guidance}
              </>
            )}
          </p>
          {!archived && op.retryAt && (
            <p>Retry after {new Date(op.retryAt * 1000).toLocaleString()}</p>
          )}
          {!restored &&
            !recovery &&
            op.phase !== "waiting" &&
            op.total > 0 &&
            (op.bytes > 0 || !["cancelled", "failed"].includes(op.phase)) && (
              <>
                <progress
                  aria-label={op.name + " transfer"}
                  value={op.bytes}
                  max={op.total}
                />
                <small className="transfer-details">
                  Transfer · {Math.floor((100 * op.bytes) / op.total)}% ·{" "}
                  {size(op.bytes)} / {size(op.total)}
                  {op.phase === "downloading" &&
                  op.speed &&
                  op.speed > 0 &&
                  op.bytes < op.total
                    ? " · " +
                      size(op.speed) +
                      "/s · About " +
                      eta((op.total - op.bytes) / op.speed) +
                      " left"
                    : ""}
                </small>
              </>
            )}
        </div>
        <div className="flex gap-2">
          {run &&
            op.actions.map((action) => (
              <Button
                key={action}
                aria-describedby={statusId}
                variant="outline"
                onClick={() =>
                  run({ command: "control", operationId: op.id, action })
                }
              >
                {restored
                  ? action === "retry"
                    ? "Retry " + op.action
                    : "Dismiss"
                  : recovery &&
                      /^(games|plugins):/.test(op.productId) &&
                      action === "retry"
                    ? "Retry recovery"
                    : action[0].toUpperCase() + action.slice(1)}
              </Button>
            ))}
        </div>
      </section>
    );
  }
  return !items.length ? (
    <p className="empty">
      No downloads yet. Choose a product in Discover to get started.
    </p>
  ) : (
    <div className="downloads">
      {current.map(card)}
      {history.length > 0 && (
        <details className="history" open={showHistory || undefined}>
          <summary>Download history ({history.length})</summary>
          {history.reverse().map(card)}
        </details>
      )}
    </div>
  );
}
