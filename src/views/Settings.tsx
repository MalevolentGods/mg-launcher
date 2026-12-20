import { FolderOpen, RefreshCw } from "lucide-react";
import { Button } from "../components/ui/button";
import type { Location, Snapshot, Send } from "../bridge/models";
export function time(seconds?: number) {
  return seconds
    ? new Date(seconds * 1000).toLocaleString()
    : "Never checked successfully";
}
export function Settings({
  data,
  run,
  refresh,
}: {
  data: Snapshot;
  run: Send;
  refresh: () => void;
}) {
  async function choose() {
    const picked = (await run({
      command: "chooseRoot",
      purpose: "default",
    })) as Location | null;
    if (picked) await run({ command: "setDefaultRoot", rootId: picked.rootId });
  }
  return (
    <>
      <section className="setting">
        <div>
          <h2>Default library</h2>
          <p>{data.folder ?? "Folder unavailable"}</p>
          <small>
            Use Library or Alternate in this test profile. Existing
            installations stay in place.
          </small>
        </div>
        <Button variant="outline" onClick={choose}>
          <FolderOpen size={17} /> Choose folder
        </Button>
      </section>
      <section className="setting">
        <div>
          <h2>Catalog</h2>
          <p>Last successful check · {time(data.lastSuccess)}</p>
        </div>
        <Button variant="outline" onClick={refresh}>
          <RefreshCw size={16} /> Refresh
        </Button>
      </section>
    </>
  );
}
