import { envelope, vectors } from "./catalog.ts";

// A signed release may offer every component but omit a selected platform.
const { root, catalogKey } = vectors();
const gain = root.products.find((p) => p.id === "fixture-gain")!;
const newest = gain.releases[0];
const descriptor = JSON.parse(
  Buffer.from(newest.descriptor.payload, "base64").toString(),
) as {
  components: { id: string; builds: { target: string }[] }[];
};
const presets = descriptor.components.find((c) => c.id === "presets")!;
const native = process.platform === "darwin" ? "darwin-aarch64" : "windows-x86_64";
presets.builds = presets.builds.filter((b) => b.target !== native);
newest.descriptor = envelope(descriptor, gain.id);
const available = envelope(root);
root.sequence++;
root.withdrawals.push({
  productId: gain.id,
  version: "2.0.0",
  sequence: root.sequence,
  reason: "Recall the selected backup",
});
const recalled = envelope(root);
root.sequence++;
root.withdrawals = [];
console.log(JSON.stringify({ catalogKey, available, recalled, repeated: envelope(root) }));
