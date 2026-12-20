# MG Launcher data model

The [catalog contract](contracts/distribution.md) governs published data. Rust owns
all local writes. SQLite tracks state per OS user. A system-wide VST3 additionally
requires a machine-wide ownership record and lock held by the native helper.

## Published identities

| Entity | Key and relationships | Rules |
| --- | --- | --- |
| Registration | Permanent product ID, repository ID, owner/name, trusted publisher key IDs, platform identities | One authorized source per product. Review changes. Never recycle an ID. |
| Catalog snapshot | Schema, sequence, creation time, signed bytes, digest, verification key ID, history pages, verification time, last refresh time | Accept increasing sequence or byte-identical repeat. Retain the newest verified root for withdrawal checks even when the complete snapshot is older. |
| Product | Product ID, display name, category, artwork, description, screenshots, featured rank | One library entry even if it offers several runnable components. |
| Release | Product ID + stable version, notes, publication time, release ID, descriptor digest | Immutable content. One product has many versions. Sort numerically by version. |
| Component | Product ID + component ID, role, display name | Stable identity and role across releases. |
| Release component | Product ID + stable version + component ID, required, default, requires | Exactly one row per offered component at that version. Required and default are booleans. A component is optional when required is false. Requires lists distinct component IDs in this same release. Reject cycles and unknown IDs. |
| Build | Release + component ID + target, minimum OS, packaging, entry, destination class, sizes, inventory digest, archive digest and ordered parts | At most one build per target and component. Platform-neutral content resolves once. |
| Host result | Build + OS + host name/version, component ID, archive digest, scope, outcome, evidence reference | Resolve the release, component ID and target to exactly one VST3 build and match its archive digest. Only a passing result for that build supports the recorded full or smoke scope. |
| Withdrawal | Product ID + version, optional target, sequence, reason | Retain even after upstream deletion. Block affected installs, updates, repairs and restorations. Do not erase the installed copy. |

History pages are ordered references in the signed catalog. Each binds a product to an immutable
page by byte count and digest. Apply release identity checks across all pages and inline entries.

Product and component IDs use lowercase ASCII letters, digits and internal hyphens, 1–64 characters. Release versions
are three nonnegative integers without leading zeros. No build suffix or prerelease
ordering in v1. Use UTC timestamps and checked byte counts. Reject duplicate keys,
dangling references, cycles, ambiguous targets and conflicting destination ownership.

## Local records

| Entity | Fields and cardinality |
| --- | --- |
| Library | Default portable root ID, last verified snapshot, highest sequence, root digest, refresh status, last successful check, next due time |
| Root | Native-issued ID, user or system scope, canonical base, volume identity, location class, owner. Revalidate at use, including after reconnect. |
| Preference | One per user and product. Favorite, automatic flag (false initially), optional pinned installed version, optional declined release, revision. Survives restart. |
| Installation | At most one active generation per product. Product ID, generation ID, release, selected components, resolved closure, root references, health and revision. |
| Generation | Immutable snapshot of release evidence, build identities, installed component set, relative destinations and owned file inventories. Stored independently of catalog visibility. |
| Owned entry | Generation, component, root, relative path, type, length, digest, mode or approved link target. One active owner per normalized path. |
| Recovery copy | Zero or one committed previous generation per product plus private storage locations. Includes signed release evidence for offline verification. After recovery from damage, the retained copy may match the active version and remains independently restorable. |
| Operation | UUID, idempotency key, product, action, origin, source generation, target generation, selection, policy revision, catalog sequence, queue position, state, error and retry guidance |
| Transfer | Operation + component + part index, expected digest, length, downloaded bytes, strong validator, private partial file ID and state |
| Change step | Operation + ordinal, root, old/new relative locations, recovery path, expected inventories, intent, completion flag, verification flags |
| Shared installation | System plugin identity, owner OS principal, product/component, generation, protected inventory and recovery record. Other users see a conflict and cannot adopt or remove it. |

Keep local copies of a removed product's name, executable mapping and verified installed
metadata. Never rely on the next public catalog to launch it. Separate factory content
from user presets. Generated saves, projects, preferences and unknown files never enter
the owned inventory. Do not collect accounts, tokens, personal files or DAW project names.

## Resolution and transitions

1. Compute platform and processor from the native environment. Resolve selected IDs
   plus required components and their transitive dependencies for one release. A new
   install uses declared defaults. Updates preserve explicit choices. Same-version
   changes retain the installed release. Reject missing dependencies and prevent removing
   a still-required component. Show all additions before confirmation.
2. Choose the highest eligible compatible version above the current version, never a
   silent downgrade. Show why an incompatible newer version cannot replace all selected
   parts. Manual mode waits before downloading. A pin blocks every ordinary update.
   Automatic permission cannot approve new optional items, destination changes or
   privilege prompts. Turning it off invalidates queued automatic authorization.
   Destination or privilege changes enter Waiting with cause consent. An explicit
   approval of the refreshed quote permits one attempt. Denial cancels the operation.
   Remember that declined release until manual retry or fresh opt-in. Never requeue
   it automatically while the decline applies.
3. A confirmed local restore recovers the exact previous selection. Online restore uses
   the current selection when compatible, otherwise blocks and explains the mismatch.
   An explicit restore can replace a pin with the chosen version after confirmation.
   Either restore pins the result, preserving the automatic preference underneath.
   A healthy version change in either direction replaces the backup pointer only at
   commit. A newer local copy is eligible for manual return. Same-version repair or
   component edits do not rotate the copy. If same-version repair is unavailable,
   permit an explicit eligible local restore from damaged state. Stage from a copy,
   retain the good backup even after success and never promote damaged files.
4. Health is one of absent, ready, damaged, unavailable or recovering. Missing volumes
   mean unavailable. A missing owned file on a present volume means damaged. Availability
   of updates, running status, pins and queue activity are independent indicators.
   A usable installed generation stays launchable during transfer. Block launch during
   replacement and recovery. Uninstall removes managed generations and clears their pin
   after confirmation. Keep favorites and unrelated preferences.

| Operation phase | Allowed exits and invariants |
| --- | --- |
| Preview | Cancel or confirm a short-lived quote bound to product, selection, release, roots, caller and revisions. Recompute if stale. |
| Queued → downloading | Pause, cancel, fail with retry, or advance to verification. Resume from a validated offset or visibly restart. |
| Verifying → staging | Reject bad bytes or unsafe contents before any live write. Check inventory, free space and permissions again. |
| Waiting | Busy host, uncertain probe, required consent or disconnected volume. Explain and retry only after rechecking. |
| Prepared → replacing → checking | Journal before each operation. Lock mutations and disable cancellation. On failure reverse changes. |
| Committed → complete | Publish verified generation, backup pointer, pin and operation result in one transaction. Resume cleanup after interruption. |
| Recovering | Reconcile before exposing ready actions. A missing drive, busy host, uncertain use or pending consent moves to Waiting with a recovery reason. Preserve the journal and affected locks. Retry returns to Recovering after revalidation. Reverse uncommitted moves or finish committed cleanup. A damaged pre-state remains damaged after reversal. |
| Failed or cancelled | Preserve prior state. Retry creates a fresh authorization and reuses only verified compatible partials. |

A verification-only request never mutates installed files. Uninstall skips transfer and
journals removal. A lost connection preserves partial transfers. Reopening reconciles
active changes before resuming eligible work. See [recovery rules](contracts/installation.md).
