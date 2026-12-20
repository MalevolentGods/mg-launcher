# Implementation Plan: MG Launcher

**Branch** — `001-mg-launcher` (Spec Kit feature identifier) | **Date** — 2026-12-19 | **Spec** — [MG Launcher](spec.md)

**Input** — [Proposal](../../PROPOSAL.md), [constitution v1.0.0](../../.specify/memory/constitution.md) and all five clarified decisions in [spec.md](spec.md).

## Summary

Build one account-free desktop library for games, standalone applications and VST3 products.
The group registers a product once. A publisher validates stable GitHub releases and lists
them automatically. Users see **Update** and keep control of what gets installed. The launcher
must work from local records during outages and leave installed software independent of it.

## Technical Context

- **Language/Version** — Rust 2024 edition on stable Rust, TypeScript 5 with React 19,
  Node 24 LTS and npm. Pin working toolchains and commit lockfiles at bootstrap.
- **Primary dependencies** — Tauri 2, Tauri Updater, Vite, Tailwind CSS, shadcn/ui,
  serde, Tokio, reqwest, rusqlite, zip, sha2 and ed25519-dalek.
- **Storage** — SQLite, signed local catalog, owned product files and private recovery space.
- **Testing** — Rust tests, Vitest, Testing Library, packaged native runs and DAW evidence.
- **Target platform** — Windows 11 x64 and macOS 14+ on Apple Silicon.
- **Project type** — Desktop application with a separate publishing workflow.
- **Performance goals** — Start a default install in three actions or fewer from product
  details. Opening the installed library must never wait for a remote response.
- **Constraints** — Public downloads, local pins, per-product opt-in, signed distribution,
  resumable transfers where supported, one backup per product and safe restart recovery.
- **Scale/scope** — One group's catalog, three categories, two native platforms and one stable channel.
- **Engineering targets** — Benchmark the warm local library with 100 products and 1,000
  releases. Aim for usable installed actions within two seconds at p95 across 20 launches
  per reference device with a stalled network. Use up to two simultaneous transfers
  with bounded buffers and one mutation at a time. Record elapsed time, throughput and
  peak memory for small and multipart builds. Recording the measurements is required.
  Timing and resource targets are advisory. A missed target needs a follow-up note.
  Functional, safety and offline-use failures still block release.
- **Privacy and support** — Keep diagnostic logs local, rotate by size and redact personal
  paths, command arguments, URLs with query strings and host content. Record safe operation
  IDs, stage, outcome, elapsed time and retry code. No client analytics service.

## Constitution Check

The pre-research scope check and post-design review both pass. The gates below apply to
the design. Release evidence has yet to be collected. No exceptions or baseline changes.

| Principle | Before research | After design | Required proof in [quickstart](quickstart.md) |
| --- | --- | --- | --- |
| I. Account-free and offline | Public clients, independent use | Local snapshots, last verified catalog and direct launch survive an outage | A, B, C and anonymous publication in H |
| II. Authority boundaries | Native manager controls effects | Scoped commands, native root handles, isolated provider and constrained helper | A, B, H plus rejected commands, stale quotes and unauthorized paths |
| III. Components | One product can expose several parts | Dependency closure, target checks, peak space, permission preview and persistent choices | A, B, D, J and missing-dependency cases |
| IV. Verified distribution | Separate publisher and updater trust | Signed catalog, final archive SHA-256 before extraction, staged verification and separate updater keys | H, I and automated integrity failures |
| V. Recovery and control | Manual updates, pins and safe rollback | Busy checks, durable undo operations, one previous version, protected personal files | D through G plus crash and restart cases |
| Platform and release evidence | Windows 11 x64 and Apple Silicon macOS 14+ | Full OpenStudio and Live checks, limited Mac REAPER smoke check and recorded build evidence | A through J on applicable targets. Missing or failing checks block shipment. |

## Project Structure

### Documentation (this feature)

- [spec.md](spec.md) defines the six user journeys and seven outcomes.
- [research.md](research.md) records Phase 0 decisions, evidence and alternatives.
- [data-model.md](data-model.md) defines identities, state transitions and ownership.
- [contracts/desktop.md](contracts/desktop.md) specifies the UI and native command boundary.
- [contracts/distribution.md](contracts/distribution.md) specifies release authoring, discovery and downloads.
- [contracts/installation.md](contracts/installation.md) specifies the filesystem, privilege and recovery rules.
- [quickstart.md](quickstart.md) maps all 28 scenarios to validation runs.
- `tasks.md` belongs to the subsequent Spec Kit task-generation phase.

### Source Code (repository root)

Proposed implementation layout for the current documentation-only workspace.

```text
src/
  views/             Discover, Library, Product, Downloads and Settings
  components/        shared controls and accessible feedback
  bridge/            typed requests, snapshots and progress subscriptions
src-tauri/
  Cargo.toml         desktop package and native workspace
  capabilities/      local main window only
  src/               Tauri entry, scoped commands, updater and lifecycle
  crates/
    catalog/         wire types, signature checks and release eligibility
    manager/         authorization, state, queue, recovery and SQLite migrations
    provider/        Pages catalog and GitHub transport
    platform/        OS discovery, native launch and installer adapters
    vst3-helper/     scoped privileged VST3 operations
    publisher/       release validation and catalog assembly CLI
tests/
  fixtures/          isolated product packages, synthetic source and failure controls
  integration/       transfer, policy, crash recovery and publisher journeys
  desktop/           UI and packaged smoke scenarios
artifacts/           local sanitized validation evidence, excluded from source control
```

**Structure decision.** Keep the desktop and publisher in one workspace to test the
same release rules at both ends. Run the publisher from the separate catalog repository
at a pinned revision. Ship only desktop dependencies. Product repositories retain their
own packaging workflows. The launcher requires no service beyond public distribution.

## Phase 0 — Research conclusions

[Research findings](research.md) resolve artifact sizes, distribution trust, native host
checks, recovery and self-update boundaries. Use multipart delivery for large archives,
a verified catalog with withdrawal history, signed platform packages, and a journal for
filesystem changes outside SQLite. An unverified source or an uncertain host state stops
the affected operation. Other installed software remains usable.

## Phase 1 — Implementation design

### Authority and data flow

1. The desktop opens the local library and reconciles interrupted work before enabling
   affected launch actions. Refresh asynchronously at startup, every 24 hours while
   open, and on request. The provider returns bytes and transfer metadata. It cannot
   authorize software, parse inventories, select a destination or launch software.
2. The catalog module authenticates the root, history pages and release descriptors
   per the [catalog growth policy](contracts/distribution.md#catalog-growth).
   The manager joins the verified catalog to local generations, resolves platform builds and selected components, and computes allowed
   actions. The UI renders this view. No plugin code loads inside the launcher.
3. The user previews the change and confirms. Automatic updates require per-product
   opt-in. Pins and withdrawals override ordinary queued updates. An available update stays
   beside the current Play, Launch or Manage action until replacement begins.
4. The manager validates each part and complete archive before opening it, checks
   inventory before extraction, stages per volume and rechecks use before every move.
   A destination or privilege change waits for approval. A blocked recovery preserves
   the journal and offers Retry. A verified commit rotates the healthy outgoing copy.
   An explicit rescue of damaged software preserves the good backup. The UI follows
   operation IDs and rebuilds its display from a snapshot.
5. The launcher updater owns a separate feed and key. It waits for a clean transaction
   boundary, saves pending work and resumes from local state after relaunch.

### Delivery checkpoints by capability

| Capability | Evidence required by release | Requirements |
| --- | --- | --- |
| Public distribution and trust | A fixture publisher registers a product, validates signed releases, rejects invalid sources and preserves withdrawals. A desktop client refreshes anonymously and reopens offline. | FR-001, FR-004, FR-015, FR-016 |
| Native installation prototype | Install a portable app and a VST3 with distinct roots. Demonstrate denied elevation, host deferral, signed Mac bundle loading, mixed-volume interruption and restored files on each target. | FR-005, FR-006, FR-007, FR-011, FR-012 |
| Complete library and transfers | Add the game and optional content. Demonstrate search, favorites, state-specific actions, keyboard navigation, multipart retries and independent offline launches. | FR-002, FR-003, FR-008 |
| Maintenance and release | Exercise policy changes, two consecutive updates, both rollback paths, repair, removal and a separately signed launcher upgrade. Complete native and first-time user evidence. | FR-009, FR-010, FR-013, FR-014, FR-017 |

### Release preparation

Use the [pilot register](../../docs/release/pilots.md) to distinguish synthetic
development inputs from production approvals. The fixture build only uses temporary
roots. For US2 and US3, use the isolated native integration profile defined in the
[validation guide](quickstart.md#build-profiles) with signed test helpers and reserved
plugin IDs. These results cannot substitute for signed release qualification.

Configure the signing workflow in T118. Finish the updater and consent UI in T119,
then verify live release approvals in T120. Generate the signed version pair in T121
and exercise the upgrade in T122. In T127 rebuild both after any fixes and bind
qualification results to the exact package digests. Require the approved public pilot and signer records before
enabling live workflows. Missing identities or required native evidence block release.
