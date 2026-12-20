import type { ProductData } from "../bridge/models";
import type { Action, Selection } from "../bridge/client";
import { Button } from "../components/ui/button";
export type Preview = (action: Action, selection?: Selection) => void;
export function VersionActions({
  p,
  preview,
  offline,
}: {
  p: ProductData;
  preview: Preview;
  offline: boolean;
}) {
  const rescue = p.health === "damaged";
  return (
    <section className="setting">
      <div>
        <h2>Version history</h2>
        <p>{p.backup ? "Local backup · " + p.backup : "No local backup yet"}</p>
        {rescue && (
          <p>
            Repair the current version or restore a verified local copy. Your
            personal files stay in place.
          </p>
        )}
        {p.backup && (p.installed !== p.backup || rescue) && (
          <Button onClick={() => preview("restore")}>
            Restore local backup · {p.backup}
          </Button>
        )}
        {!rescue &&
          p.history?.map((v) => (
            <Button
              key={v.releaseId}
              className="ml-2"
              disabled={offline}
              variant="outline"
              onClick={() => preview("restore", { releaseId: v.releaseId })}
            >
              Online · {v.version}
            </Button>
          ))}
      </div>
    </section>
  );
}
