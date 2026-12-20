import { vectors, envelope } from "./catalog.ts";
export function scaleCatalog() {
  const { root } = vectors(10);
  const sample = root.products[0];
  root.products = Array.from({ length: 100 }, (_, i) => {
    const id = "profile-" + i;
    const p = structuredClone(sample);
    Object.assign(p, {
      id,
      name: id,
      repo: id,
      repositoryId: 10000 + i,
      featuredRank: i + 1,
    });
    for (const item of p.releases) {
      item.releaseId += i * 100;
      const payload = JSON.parse(
        Buffer.from(item.descriptor.payload, "base64").toString(),
      );
      item.descriptor = envelope({ ...payload, productId: id }, sample.id);
    }
    return p;
  });
  return JSON.stringify(envelope(root));
}
