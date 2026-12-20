# Distribution contract v1

## Ownership and publication

The group controls a catalog repository. A reviewed registration binds a permanent
product ID to the GitHub repository's numeric ID and owner/name, allowed signing keys,
platform publisher identities, display information and component roles. A product with
private source can use a separate public binary repository. Publisher credentials never
reach desktops. Nothing in a registration is a command or an install path.

1. A product release owner builds and tests each target, signs native code, notarizes
   Mac bundles and writes the inventory from final bytes. Attach `mg-release.json`
   and all advertised assets before publishing a stable release. The descriptor is
   signed by a registered product key. Use immutable releases where supported.
2. A serialized catalog workflow runs hourly, on registration or withdrawal changes
   and on manual rerun. Enumerate all pages of releases from registered repository IDs.
   Ignore drafts, prereleases and tags outside `vMAJOR.MINOR.PATCH`. Match tag,
   product and version to the descriptor. Reject changes under a known release ID or
   reused version. Never fetch build scripts or execute release contents.
3. In an isolated validation job, check descriptor signature, target and dependency
   completeness, archive policy, inventories, native identity and byte counts.
   Perform anonymous downloads of all new advertised files and compare digests.
   Recheck known asset identities and public availability on reconciliation. Revalidate
   changed metadata. A rate limit or incomplete enumeration defers that source and
   retains its last verified state. Honor explicit withdrawals even during outages.
4. The protected signing job accepts only validated records from the controlled workflow.
   Merge by product and version with durable withdrawals taking precedence. Confirmed
   removals stop new offers. Never auto-reinstate withdrawn bytes. A corrected build
   needs a fresh version. Publish a new sequence only on change. No per-release human
   approval is required. A client sees the change on its next successful refresh.
5. Keep all eligible releases downloadable by default. Record removals and the retention
   policy in release evidence. Never infer eligibility merely from a public URL.

## Signed wire format

Publish the signed root `catalog-v1.json` over HTTPS on GitHub Pages. Both catalog and release
descriptor use this envelope. All fields are required unless marked optional.

| Field | Type and meaning |
| --- | --- |
| `kind` | `mg.catalog.v1` or `mg.release.v1`, exactly the expected type |
| `keyId` | Identifier in the appropriate trusted public key ring |
| `payload` | Standard padded Base64 of the exact UTF-8 JSON bytes |
| `signature` | Standard padded Base64 Ed25519 signature of ASCII kind, one zero byte and decoded payload bytes |

Initial limits are 16 MiB per decoded root and 1 MiB per decoded descriptor.
Bound transport and decoded sizes before allocation. Verify the envelope before parsing its payload. Reject
duplicate JSON keys, unsupported schemas, invalid encodings, missing fields and unknown
operations. No text normalization or reserialization during verification. The publisher
verifies product signatures. Clients verify the catalog using embedded catalog public keys
and check embedded release envelopes against the registered product keys supplied by that
catalog. Persist these signed records for offline use. Rotate keys with an overlap period,
shipping new catalog trust roots first through a signed launcher update. Retain verification
material for eligible historical releases. Explicitly withdraw affected builds on compromise.

| Payload | Required fields |
| --- | --- |
| Catalog | `sequence` positive integer, `issuedAt` UTC, `products[]`, `withdrawals[]`, optional `historyPages[]` |
| Product | `id`, `repositoryId`, `owner`, `repo`, `keys[]` with ID and public key, `platformPublishers`, `name`, `category` (game, application, plugin), `description`, `media[]`, `releases[]`. Optional `featuredRank` |
| Media | `role` (cover, banner, screenshot), relative Pages asset path, `sha256`, `bytes`, `alt`. Only bounded raster images. |
| Release listing | `releaseId`, `publishedAt`, signed `descriptor`, `hostResults[]` with `componentId`, `target`, `archiveSha256`, OS version, host name/version, scope, outcome and evidence reference |
| Release descriptor | `productId`, `version`, `notes` plain text, `components[]` |
| Component | `id`, `name`, `role` (portable, vst3, presets, docs), `required` and `default` booleans, `requires[]` component IDs, `builds[]` |
| Build | `target`, `minOS`, `rootName`, `archiveBytes`, `unpackedBytes`, `fileCount`, `archiveSha256`, `inventorySha256`, `parts[]`. Portable requires relative `entry`. VST3 requires `classIds[]`. Optional `rescanNotes` |
| Part | `index` contiguous from 0, `assetName`, `bytes`, `sha256` |
| Withdrawal | `productId`, `version`, `reason`, `sequence`, optional `target` |

Each descriptor component combines stable component identity with that release's
selection rules. Optional means required is false. Resolve every host result within
its enclosing product and release by component ID and target. Reject missing,
ambiguous, non-VST3 or digest-mismatched references. An empty evidence list conveys
no tested-host claim. A smoke result cannot confer full qualification.

Expose only approved registrations in this feed. Encode public keys as padded Base64
of 32 bytes. Bind each target to allowed Apple team IDs or Windows signer certificate
fingerprints in `platformPublishers`. Key changes require a reviewed registration edit.
Use [model identities](../data-model.md). V1 targets are `darwin-aarch64` and
`windows-x86_64`. Universal Mac code must include arm64. Repeat content references
per target if identical. All parts belong to the registered repository and version.
Asset names and root names are single safe path segments. Compute the HTTPS address
from the registered owner, repo, exact tag and encoded asset name. No arbitrary URLs.
Use lowercase 64-character hexadecimal SHA-256 values. Counts and sizes are integers
from zero through 2^53−1 with checked sums. Archives and parts must be nonempty.

Each component build is one ZIP64-compatible archive containing `inventory.json`
and `payload/<rootName>/...`. The signed inventory digest covers its raw bytes.
Its `entries[]` list every payload path relative to `payload/`, type, size, SHA-256
for files, executable flag and relative target for permitted links. No extra entries.
File count and expanded byte totals include payload files only. Part lengths sum to
archive length. Use ordered 1 GiB chunks with a final remainder for larger archives.
Count descriptor and other assets toward GitHub's release limit.

## Catalog growth

Use inline listings while the decoded root fits 16 MiB. On overflow retain each
product's newest stable listing in the root and move older listings into immutable
per-product history pages in descending version order. Never split a listing.
Each page is UTF-8 JSON with `productId` and `releases[]`, limited to 8 MiB raw.
The signed root's ordered `historyPages[]` entries contain `productId`, `bytes` and
`sha256`. Derive `history/<sha256>.json` under the same Pages origin. The signed
digest authenticates the exact page bytes. Publish and verify anonymous access to pages
before switching the root. Retain pages required by supported snapshots.

Limit each root to 1,024 references. If a listing cannot fit, the compact root exceeds
its cap or more pages are needed, fail publication, alert the maintainer and leave the
last complete feed available. Issue withdrawals against the last valid set independently
of failing additions. Never silently truncate history. Plan a format upgrade before
the remaining root or page budget falls below 10%.

## Client refresh and transfer

On startup, every 24 hours while open, and on explicit refresh, fetch the feed
conditionally with its last verified ETag. A 304 requires a verified local copy.
A valid repeat must have identical payload bytes at the same sequence. Reject older
sequences and conflicting equal sequences. Verify the root first. Stream or reuse
pages by digest, verifying length and hash before parsing, and check all descriptor
signatures and cross-page identities. Reject missing, duplicated, overlapping or
misbound entries. Preserve authenticated withdrawals from a newer valid root as an
immediate deny list even if a page fails. Keep that root sequence and digest as a
replay floor and permit its exact retry. Promote a complete snapshot and its ETag
in one transaction. On failure keep the prior snapshot and its last successful time.
An empty offline library offers Retry. Do not start unattended updates on stale data.
A new successful refresh cancels queued withdrawn work before mutation.

Use no account, cookies or credentials. Accept HTTPS GitHub asset redirects only to
approved release delivery hosts. Bound redirects and timeouts. Re-resolve expiring
URLs from the asset identity. Never persist signed redirect queries. On throttling,
honor Retry-After or rate reset, show retry time and avoid busy loops. Use backoff
for transient failures. Report missing files without switching versions.

Persist partial length and strong ETag. Resume with Range and If-Range only when the
validator is available. Append only a matching 206 with exact Content-Range and total.
For a 200, changed validator, or inconsistent offset, discard invalid progress for
that part, explain the restart and fetch cleanly. On 416 verify a complete part or
restart it. Never resume across different content digests. The provider only delivers
bytes and transport metadata. The manager verifies each part and the complete archive
against the trusted descriptor before opening it, then verifies the inventory before
extracting payloads. Only manager-verified parts may be reused.

## Launcher release feed

Use a separate HTTPS `launcher-v1.json` in Tauri's static updater format with `version`,
`notes`, `pub_date` and `platforms` keyed by the two native targets. Each entry contains
a release `url` and the actual updater `signature`. Validate both entries before
publication. A dedicated launcher key signs updater artifacts. Require a newer version,
explicit user action and quiescent product operations. A failed signature leaves the
current launcher intact. Restart and compare the entire library against its prior state.
