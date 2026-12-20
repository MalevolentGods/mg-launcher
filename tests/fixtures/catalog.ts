import {
  createHash,
  createPrivateKey,
  createPublicKey,
  sign,
} from "node:crypto";

export const sha = (input: string | Buffer) =>
  createHash("sha256").update(input).digest("hex");
const key = (label: string) =>
  createPrivateKey({
    key: Buffer.from(
      "302e020100300506032b657004220420" +
        sha("MG synthetic test only " + label),
      "hex",
    ),
    format: "der",
    type: "pkcs8",
  });
const pub = (id: string) =>
  createPublicKey(key(id))
    .export({ format: "der", type: "spki" })
    .subarray(-32)
    .toString("base64");
export function envelope(data: unknown, id = "catalog") {
  const kind = id === "catalog" ? "mg.catalog.v1" : "mg.release.v1";
  const bytes = Buffer.from(
    typeof data === "string" ? data : JSON.stringify(data),
  );
  return {
    kind,
    keyId: id,
    payload: bytes.toString("base64"),
    signature: sign(
      null,
      Buffer.concat([Buffer.from(kind + "\0"), bytes]),
      key(id),
    ).toString("base64"),
  };
}
const sources = [
  ["fixture-score", "game", "Score", ["portable"]],
  ["fixture-utility", "application", "Utility", ["portable"]],
  ["fixture-gain", "plugin", "Gain", ["vst3", "presets", "portable", "docs"]],
  ["unregistered", "application", "Unknown", ["portable"]],
] as const;
export const epoch = Date.UTC(2026, 11, 19);
export type Packages = Record<
  string,
  {
    data: Buffer;
    inventorySha256: string;
    unpackedBytes: number;
    fileCount: number;
    archiveSha256: string;
  }
>;
export function vectors(
  count = 3,
  now = epoch,
  withdraw = false,
  packages: Packages = {},
) {
  const assets: Record<string, Buffer> = {};
  const issuedAt = new Date(now).toISOString();
  const products = sources.map(([id, category, name, roles], i) => {
    const releases = Array.from({ length: count }, (_, offset) => {
      const n = count - offset,
        version = n + ".0.0";
      const components = roles.map((role, j) => ({
        id: role,
        name: role,
        role,
        required: j === 0,
        default: j === 0 || role === "presets",
        requires: role === "presets" ? ["vst3"] : [],
        builds: ["darwin-aarch64", "windows-x86_64"].map((target) => {
          const mac = target.startsWith("darwin");
          const rootName =
            name +
            (role === "vst3"
              ? ".vst3"
              : role === "portable"
                ? mac
                  ? ".app"
                  : "-bin"
                : "-" + role);
          const assetName = [id, n, role, target].join("-") + ".zip";
          // Transport vectors only. Runnable packages are built in the portable fixture.
          const pkg = packages[assetName];
          const bytes = (assets[assetName] = pkg
            ? Buffer.from(pkg.data)
            : Buffer.from("test transport for " + assetName));
          const digest = sha(bytes);
          return {
            target,
            minOS: mac ? "14.0" : "11.0",
            rootName,
            ...(role === "portable"
              ? { entry: mac ? "Contents/MacOS/" + name : name + ".exe" }
              : {}),
            ...(role === "vst3"
              ? { classIds: ["4D47544553544741494E303030303031"] }
              : {}),
            archiveBytes: bytes.length,
            unpackedBytes: pkg?.unpackedBytes ?? 5,
            fileCount: pkg?.fileCount ?? 1,
            archiveSha256: digest,
            inventorySha256:
              pkg?.inventorySha256 ?? sha("inventory:" + assetName),
            parts: [
              { index: 0, assetName, bytes: bytes.length, sha256: digest },
            ],
          };
        }),
      }));
      return {
        releaseId: (i + 1) * 100 + n,
        publishedAt: issuedAt,
        hostResults: [],
        descriptor: envelope(
          {
            productId: id,
            version,
            notes:
              [
                "Local score tracking",
                "Saved display preferences",
                "Gain control and presets",
                "Test",
              ][i] +
              " · Test build " +
              version,
            components,
          },
          id,
        ),
      };
    });
    return {
      id,
      repositoryId: 1000 + i,
      repo: id,
      owner: "fixture",
      name,
      category,
      description: [
        "Collect a point every time you play. Your score stays on this device, even when you’re offline.",
        "Switch between light and dark mode and keep your preference.",
        "A VST3 effect with factory presets and a standalone app.",
        "Unlisted fixture",
      ][i],
      featuredRank: i + 1,
      media: [],
      keys: [{ id, publicKey: pub(id) }],
      platformPublishers: {
        "darwin-aarch64": ["MGTEST0001"],
        "windows-x86_64": [sha("fixture")],
      },
      releases,
    };
  });
  const unregistered = products.pop()!;
  const root = {
    sequence:
      count * 10 +
      Number(withdraw) +
      Math.max(0, Math.floor((now - epoch) / 86400000)) * 100,
    issuedAt,
    products,
    withdrawals: withdraw
      ? [
          {
            productId: "fixture-score",
            version: count + ".0.0",
            sequence: count * 10 + 1,
            reason: "withdrawal test",
          },
        ]
      : [],
  };
  const valid = envelope(root);
  const compact = structuredClone(root);
  const page = JSON.stringify({
    productId: products[0].id,
    releases: compact.products[0].releases.splice(1),
  });
  const paged = envelope({
    ...compact,
    historyPages: [
      {
        productId: products[0].id,
        bytes: Buffer.byteLength(page),
        sha256: sha(page),
      },
    ],
  });
  const withdrawnPaged = envelope({
    ...JSON.parse(Buffer.from(paged.payload, "base64").toString()),
    sequence: 32,
    withdrawals: [
      {
        productId: "fixture-score",
        version: "3.0.0",
        sequence: 32,
        reason: "recall",
      },
    ],
  });
  const removed = envelope({ ...root, sequence: 33, products: [] });
  const changed = structuredClone(root);
  const listing = changed.products[0].releases[0];
  const payload = JSON.parse(
    Buffer.from(listing.descriptor.payload, "base64").toString(),
  );
  listing.descriptor = envelope(
    { ...payload, notes: "modified" },
    changed.products[0].id,
  );
  const replacement = envelope(changed);
  const bad = structuredClone(root);
  bad.products[0].releases[0].descriptor.signature = valid.signature;
  const invalid = [
    { ...valid, kind: "mg.release.v1" },
    { ...valid, keyId: "unknown" },
    { ...valid, payload: "!!" },
    { ...valid, signature: "AAAA" },
    envelope({ ...root, sequence: 0 }),
    envelope({ ...root, products: [...products, products[0]] }),
    envelope(bad),
    envelope('{"sequence":1,' + JSON.stringify(root).slice(1)),
    envelope({ ...root, command: "exec" }),
  ];
  return {
    root,
    assets,
    unregistered,
    catalogKey: pub("catalog"),
    valid,
    invalid,
    page,
    paged,
    replacement,
    withdrawnPaged,
    removed,
  };
}
if (import.meta.main) {
  const {
    catalogKey,
    valid,
    invalid,
    page,
    paged,
    replacement,
    withdrawnPaged,
    removed,
  } = vectors();
  console.log(
    JSON.stringify({
      catalogKey,
      valid,
      invalid,
      page,
      paged,
      replacement,
      withdrawnPaged,
      removed,
    }),
  );
}
