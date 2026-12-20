---
description: "Dependency-ordered implementation and qualification tasks for MG Launcher"
---

# Tasks: MG Launcher

**Input** — [Plan](plan.md), [specification](spec.md), [research](research.md), [data model](data-model.md), [quickstart](quickstart.md) and [constitution](../../.specify/memory/constitution.md).

**Contracts** — [Desktop](contracts/desktop.md), [distribution](contracts/distribution.md) and [installation](contracts/installation.md).

**Tests** — Each story implements its specified independent test. Write the listed checks first and confirm the expected behavior is missing before implementing it. Record the result after integration. The constitution requires native evidence for release.

## Format: `[ID] [P?] [Story] Description`

Read each phase in order. Within a subsection, consecutive `[P]` tasks form one parallel group after the preceding work finishes. Join the group before continuing. `[USn]` identifies the owning story. A checkpoint requires its preceding tasks and passing evidence. Never mark an unrun check as passed.

## Isolated implementation status

The user authorized continued implementation in fixtures while deferring
native plugin testing. Checked implementation tasks below describe the
isolated profile. No native host, elevation, public workflow or release
checkpoint has passed. Leave mixed qualification tasks open.

- US2 uses simulated discovery and content folders, the actual component
  transaction and a fixture-only busy guard. Native scope and helper work
  in T063–T070, B and C remain open. T071 and T078 cover per-move
  ownership checks, simulated host and scanner activity, unavailable
  probes and retry in the fixture profile. Native observation is separate.
  T063 and T068 have a temporary ownership ledger with simulated principals,
  exclusive component claims, rollback, removal and replay protection.
  T065 rechecks both simulated discovery folders during moves and reversal.
  No protected machine store or authenticated service has been exercised.
- US3–US5 share the signed plan, journal and generation commit. The typed
  bridge lives in `src/bridge/client.ts` and `models.ts`. Component, repair,
  removal and version changes use `manager/src/components.rs` and
  `src-tauri/src/commands/versions.rs` with the common library dispatcher.
  The executable tests for those stories run through
  `tests/fixtures/journey.ts` and `src-tauri/src/commands/lifecycle.rs`.
  T099 and T100 use those process journeys and the withdrawal checks
  in `tests/integration/rollback.test.ts`. A replaced directory simulates
  a disconnected volume. Competing ownership stays in the fixture database.
  The desktop queue streams multipart archives. The WebView driver in
  `tests/fixtures/desktop-transfer.ts` exercises F and startup profiling.
  T090 exits a child process at 13 boundaries across two roots on one
  volume. It also checks six simulated permission refusals, missing roots
  and fixture helper receipts. Physical volumes and privileged recovery
  still need qualification. T104 checks manual removal authority at enqueue
  and commit and retains unrelated preferences through retry. Its elevated
  path remains open. Keyboard feedback lives in the views.
- US6 has a local-only publisher and a signed text updater rehearsal.
  Registered source pagination and retry use an isolated adapter.
  T114 uses anonymous loopback HTTP on each native platform. T115
  uses fixture-only catalog keys and a verified previous snapshot.
  Production signing isolation and publication remain part of T117.
  T112 uses the Tauri plugin on loopback with signed text payloads.
  T119 covers idle queue enforcement, atomic profile writes and restart.
  T116 and T117 include read-only rehearsal templates. T123 checks
  development binaries, permissions and private storage. Production
  workflows, installer handoff and packaged audits remain open.
- The [qualification review](../../docs/release/qualification.md) records
  gaps for T131. Signed candidate and per-platform evidence are pending.
  Public integrations and installer handoff remain disabled. Development
  evidence is in `artifacts/story/fixture-results.md` with reproduction
  instructions in [development setup](../../docs/development.md).

## Path Conventions

Paths start at the launcher repository root. Model citations link to the canonical table and use its human-readable entity and field labels. The Release component row defines selection fields per component and version. Apply the shared identity, version, timestamp and byte-count rules across all records. Contract names in prose refer to the links above.

Keep the publisher CLI in this workspace. Paths under `distribution/templates/` are source templates for the separate catalog and product repositories. Keep release keys and downloaded binaries out of source control. Evidence paths below are relative to the root, with final results archived by revision and platform as described in [quickstart.md](quickstart.md).

## Phase 1: Setup (Shared Infrastructure)

**Purpose** — Establish reproducible desktop builds, isolated development and an explicit pilot record.

- [X] T001 Verify the development identities, isolation rules, signer roles and retention in `docs/release/pilots.md`. Record any approved real identities separately. Keep public workflows disabled while approvals are outstanding.
- [X] T002 Check native prerequisites against the quickstart, document missing tool installation and verify Node 24, npm, stable Rust 2024 and native compilers in `docs/development.md`. Pin the tested versions in `.nvmrc` and `rust-toolchain.toml`.
- [X] T003 Scaffold the React 19, TypeScript 5, Vite and Tauri 2 shell in `package.json`, `vite.config.ts`, `src/main.tsx`, `src-tauri/tauri.conf.json` and `src-tauri/src/lib.rs` with native target restrictions.
- [X] T004 [P] Declare the six planned crates, desktop package, Rust dependencies and test-only features in `src-tauri/Cargo.toml` and commit `src-tauri/Cargo.lock`. Verify a locked workspace build.
- [X] T005 [P] Set up Tailwind, local shadcn/ui components, Vitest, Testing Library, type checking and lint scripts in `src/styles.css`, `components.json`, `vitest.config.ts` and `package.json`. Commit `package-lock.json`.
- [X] T006 [P] Exclude builds, credentials, private test material and local evidence in `.gitignore` and document sanitized evidence fields in `docs/release/evidence.md`.
- [X] T007 Add locked build and check jobs in `.github/workflows/check.yml`. Run generic checks on Mac and verify the native Windows build on Windows 11 x64. Document the exact local equivalents in `docs/development.md`.

**Checkpoint** — A fresh checkout builds the empty shell and runs the check commands without any signing secret.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose** — Establish trust, typed boundaries and safe installation primitives shared by the six stories. Finish this phase before story work.

### Contract and failure fixtures

- [X] T008 [P] Create deterministic product and catalog signing vectors, three versions per target, registered and unregistered sources and malformed envelopes in `tests/fixtures/catalog.ts`. Use test keys only.
- [X] T009 [P] Build a test-only fixture server with a controllable clock, offline, withdrawal, status, range and asset corruption controls in `tests/fixtures/server.ts`.
- [X] T010 [P] Add temporary roots, lock and free-space doubles, file hash snapshots and deterministic crash points at each journal boundary in `src-tauri/crates/manager/tests/support/mod.rs`.
- [X] T011 [P] Cover rejected callers, paths, arguments, unknown actions, duplicate confirmations, stale quotes and replayed requests in `src-tauri/tests/authority.rs`.
- [X] T012 Wire `fixtures:serve`, `dev:fixtures` and `test:integration` in `package.json` and `tests/integration/run.ts`. Require an isolated profile indicator and refuse live destinations and production keys in `src-tauri/src/fixtures.rs`.

### Catalog and platform identities

- [X] T013 [P] Implement source binding and signer lookup in `src-tauri/crates/catalog/src/registration.rs`. [data-model.md](data-model.md#published-identities) — `Registration.Permanent product ID`, `Registration.repository ID`, `Registration.owner/name`, `Registration.trusted publisher key IDs`, `Registration.platform identities`.
- [X] T014 [P] Implement strict envelope decoding and domain-separated Ed25519 verification before payload parsing in `src-tauri/crates/catalog/src/envelope.rs`. [data-model.md](data-model.md#published-identities) — `Catalog snapshot.Schema`, `Catalog snapshot.sequence`, `Catalog snapshot.creation time`, `Catalog snapshot.signed bytes`, `Catalog snapshot.digest`, `Catalog snapshot.verification key ID`, `Catalog snapshot.verification time`, `Catalog snapshot.last refresh time`, `Catalog snapshot.history pages`.
- [X] T015 [P] Implement product, category and bounded raster media validation with safe display fallbacks in `src-tauri/crates/catalog/src/product.rs`. [data-model.md](data-model.md#published-identities) — `Product.Product ID`, `Product.display name`, `Product.category`, `Product.artwork`, `Product.description`, `Product.screenshots`, `Product.featured rank`.
- [X] T016 [P] Implement stable version parsing, sorting and identity comparison in `src-tauri/crates/catalog/src/release.rs`. [data-model.md](data-model.md#published-identities) — `Release.Product ID`, `Release.stable version`, `Release.notes`, `Release.publication time`, `Release.release ID`, `Release.descriptor digest`.
- [X] T017 [P] Implement component identity and dependency graph validation, rejecting cycles and missing references in `src-tauri/crates/catalog/src/component.rs`. [data-model.md](data-model.md#published-identities) — `Component.Product ID`, `Component.component ID`, `Component.role`, `Component.display name`. [data-model.md](data-model.md#published-identities) — `Release component.Product ID`, `Release component.stable version`, `Release component.component ID`, `Release component.required`, `Release component.default`, `Release component.requires`.
- [X] T018 [P] Implement build and multipart manifest validation, safe names and aggregate size checks in `src-tauri/crates/catalog/src/build.rs`. [data-model.md](data-model.md#published-identities) — `Build.Release`, `Build.component ID`, `Build.target`, `Build.minimum OS`, `Build.packaging`, `Build.entry`, `Build.destination class`, `Build.sizes`, `Build.inventory digest`, `Build.archive digest`, `Build.ordered parts`.
- [X] T019 [P] Implement the withdrawal index for persisted snapshots and eligibility exclusions in `src-tauri/crates/catalog/src/withdrawal.rs`. [data-model.md](data-model.md#published-identities) — `Withdrawal.Product ID`, `Withdrawal.version`, `Withdrawal.optional target`, `Withdrawal.sequence`, `Withdrawal.reason`.
- [X] T020 Assemble the shared catalog validator in `src-tauri/crates/catalog/src/lib.rs`. Verify root-bound history pages, cross-page identity, nested descriptors, stable identities, targets, immutable release contents, withdrawals and rejection vectors in `src-tauri/crates/catalog/tests/vectors.rs`.

### Persistence and authority

- [X] T021 Bootstrap single-writer SQLite, foreign keys, durability settings, migration snapshots and rollback on migration error in `src-tauri/crates/manager/src/store.rs`.
- [X] T022 [P] Create per-user library state and refresh scheduling persistence in `src-tauri/crates/manager/migrations/001_library.sql`. [data-model.md](data-model.md#local-records) — `Library.Default portable root ID`, `Library.last verified snapshot`, `Library.highest sequence`, `Library.root digest`, `Library.refresh status`, `Library.last successful check`, `Library.next due time`.
- [X] T023 [P] Implement revision-checked preference persistence and defaults in `src-tauri/crates/manager/migrations/002_preferences.sql` and `src-tauri/crates/manager/src/preferences.rs`. [data-model.md](data-model.md#local-records) — `Preference.user`, `Preference.product`, `Preference.Favorite`, `Preference.automatic flag`, `Preference.optional pinned installed version`, `Preference.optional declined release`, `Preference.revision`.
- [X] T024 [P] Implement native root issuance, canonicalization, reconnect validation and scope checks in `src-tauri/crates/platform/src/roots.rs`. [data-model.md](data-model.md#local-records) — `Root.Native-issued ID`, `Root.user or system scope`, `Root.canonical base`, `Root.volume identity`, `Root.location class`, `Root.owner`.
- [X] T025 [P] Implement active installation state, health and revision tracking in `src-tauri/crates/manager/migrations/003_installations.sql`. [data-model.md](data-model.md#local-records) — `Installation.active generation`, `Installation.Product ID`, `Installation.generation ID`, `Installation.release`, `Installation.selected components`, `Installation.resolved closure`, `Installation.root references`, `Installation.health`, `Installation.revision`.
- [X] T026 [P] Persist verified generation snapshots and offline launch mappings in `src-tauri/crates/manager/migrations/004_generations.sql`. [data-model.md](data-model.md#local-records) — `Generation.release evidence`, `Generation.build identities`, `Generation.installed component set`, `Generation.relative destinations`, `Generation.owned file inventories`.
- [X] T027 [P] Index protected ownership and normalized path conflicts in `src-tauri/crates/manager/migrations/005_ownership.sql`. [data-model.md](data-model.md#local-records) — `Owned entry.Generation`, `Owned entry.component`, `Owned entry.root`, `Owned entry.relative path`, `Owned entry.type`, `Owned entry.length`, `Owned entry.digest`, `Owned entry.mode`, `Owned entry.approved link target`.
- [X] T028 [P] Define operation receipts, legal transitions and retry semantics in `src-tauri/crates/manager/src/operation.rs` and `src-tauri/crates/manager/migrations/006_operations.sql`. [data-model.md](data-model.md#local-records) — `Operation.UUID`, `Operation.idempotency key`, `Operation.product`, `Operation.action`, `Operation.origin`, `Operation.source generation`, `Operation.target generation`, `Operation.selection`, `Operation.policy revision`, `Operation.catalog sequence`, `Operation.queue position`, `Operation.state`, `Operation.error`, `Operation.retry guidance`.
- [X] T029 [P] Persist ordered mutation intent and verification outcomes in `src-tauri/crates/manager/migrations/007_steps.sql` and `src-tauri/crates/manager/src/journal.rs`. [data-model.md](data-model.md#local-records) — `Change step.Operation`, `Change step.ordinal`, `Change step.root`, `Change step.old/new relative locations`, `Change step.recovery path`, `Change step.expected inventories`, `Change step.intent`, `Change step.completion flag`, `Change step.verification flags`.
- [X] T030 Apply migrations in order, enforce cross-record references and run fresh, upgrade, reopen and invalid-state tests in `src-tauri/crates/manager/tests/storage.rs`.
- [X] T031 Restrict Tauri commands to the bundled main window through `src-tauri/build.rs`, `src-tauri/capabilities/main.json` and `src-tauri/tauri.conf.json`. Deny arbitrary navigation, scripts, shell, HTTP and filesystem access.
- [X] T032 [P] Define typed native requests, snapshot revisions, sequenced event envelopes and sanitized failure codes in `src-tauri/src/protocol.rs`.
- [X] T033 [P] Implement typed requests, reconnect handling and gap-triggered snapshot reloads against the desktop contract in `src/bridge/client.ts`.
- [X] T034 [P] Add local size-rotated, redacted operation diagnostics in `src-tauri/crates/manager/src/diagnostics.rs` and verify no secrets or personal content in `src-tauri/crates/manager/tests/privacy.rs`.
- [X] T035 Implement expiring previews, binding to caller and revisions, permission rechecks, idempotent confirm and overlap locks in `src-tauri/crates/manager/src/authorize.rs`. Validate the authority tests with a test command adapter.

### Verified operations

- [X] T036 [P] Implement anonymous HTTPS, approved redirects, backoff, cancellation boundaries and streaming behind a provider interface in `src-tauri/crates/provider/src/http.rs`.
- [X] T037 [P] Implement native target resolution and checked per-volume peak space accounting in `src-tauri/crates/platform/src/preflight.rs`.
- [X] T038 [P] Validate ZIP64 paths, file inventories, output bounds and allowed internal Mac framework links in `src-tauri/crates/manager/src/archive.rs`. Create links last and reject all unsafe entries before live writes.
- [X] T039 [P] Implement per-target code identity, binary architecture, expected executable, Authenticode and Mac signing checks in `src-tauri/crates/platform/src/trust.rs`.
- [X] T040 Implement a shared execution path for staged per-volume changes, unknown-file preservation, reversible moves, flushes and a single verified database commit in `src-tauri/crates/manager/src/transaction.rs` per the installation contract.
- [X] T041 Reconcile uncertain steps by inventory before enabling launch, reverse uncommitted changes and finish committed cleanup idempotently in `src-tauri/crates/manager/src/recovery.rs`.
- [X] T042 Reject unsafe archives, symlink escapes, case collisions, stale handles, altered files and incompatible binaries in `tests/integration/foundation.test.ts`. Verify zero live writes and run all foundational tests.

**Checkpoint** — Signed fixtures pass. Invalid requests and packages cannot change live files. Reopening a partially completed operation recovers or blocks only affected products.

---

## Phase 3: User Story 1 - Find, install, and run a game or application (Priority: P1) — MVP

**Goal** — Browse the verified library and use a portable game and application without an account. Covers FR-001, FR-002, FR-003, FR-004 and FR-005.

**Independent test** — Run quickstart A (1.1–1.4, SC-001 and SC-002) with the signed catalog fixture. Both products must launch offline from the library and OS. Reject the incompatible target.

### Tests for User Story 1

- [X] T043 [P] [US1] Cover offline start, retry, authenticated cache reuse, stale or conflicting sequences, missing or altered pages, withdrawal persistence, failure timestamps and removed listings in `tests/integration/catalog.test.ts`.
- [X] T044 [P] [US1] Exercise Discover, combined filters, favorites, keyboard actions, empty states and the three-action install limit in `tests/desktop/library.test.tsx`.
- [X] T045 [P] [US1] Exercise default and overridden roots, permissions, missing drives, incompatible builds, a lying provider, final digest failure before archive access, inventory failure before payload extraction, failed first install and independent launches in `tests/integration/portable.test.ts`.

### Implementation for User Story 1

- [X] T046 [US1] Build three distinguishable versions of the synthetic game and utility from T001 in `tests/fixtures/portable.ts`. Include runnable native binaries, saved score and preference probes, and test-signed inventories.
- [X] T047 [P] [US1] Implement conditional root and history retrieval, safe 304 handling, identity-bound asset URLs and bounded artwork caching in `src-tauri/crates/provider/src/pages.rs`.
- [X] T048 [P] [US1] Resolve the default component closure and native target, reporting unsupported reasons and space requirements in `src-tauri/crates/manager/src/resolve.rs`.
- [X] T049 [P] [US1] Implement direct Mac app and Windows executable launches using verified installed mappings and safe working directories in `src-tauri/crates/platform/src/launch.rs`. Detect an already running program.
- [X] T050 [US1] Merge local and verified catalog state, persist verified withdrawal and replay floors independently of page failures, atomically promote complete refresh results and expose offline status, eligibility and favorites in `src-tauri/crates/manager/src/library.rs`.
- [X] T051 [US1] Stream ordered parts and transport metadata with bounded memory and enforce transport length limits without parsing archives or authorizing extraction in `src-tauri/crates/provider/src/download.rs`.
- [X] T052 [US1] Implement the shared manager verification step in `src-tauri/crates/manager/src/install.rs`. Check the authenticated descriptor, each part and assembled SHA-256 before archive access, then inventory before payload extraction. Connect portable confirmation through preflight, native verification, staging, commit and cleanup.
- [X] T053 [US1] Expose snapshot, details, refresh, chooseRoot, setDefaultRoot, favorite changes through setPreference, preview, confirm and launch in `src-tauri/src/commands/library.rs`. Register the handlers in `src-tauri/src/lib.rs`.
- [X] T054 [P] [US1] Build featured cards, accessible artwork fallbacks and cached discovery in `src/views/Discover.tsx`.
- [X] T055 [P] [US1] Build name search, intersecting filters, persistent favorites, clear filters and independent status indicators in `src/views/Library.tsx`.
- [X] T056 [P] [US1] Build release notes, compatibility, Install preview, confirmation, Play and Launch in `src/views/Product.tsx`.
- [X] T057 [P] [US1] Build the default folder picker, explicit refresh and last successful check in `src/views/Settings.tsx`.
- [X] T058 [US1] Connect navigation, error recovery, offline Retry and the event subscription to `src/main.tsx`. Run A and record the measured action count and offline evidence in `artifacts/story/us1.md`.

**Checkpoint** — Demonstrate an anonymous first installation, restart offline and independent execution of both products.

---

## Phase 4: User Story 2 - Set up an audio plugin for a recording session (Priority: P1)

**Goal** — Manage selected audio components and safely install to a discoverable VST3 location. Covers FR-005, FR-006, FR-007 and the busy checks of FR-011.

**Independent test** — Run B (2.1–2.4) on both platforms and C (2.5) on the Mac for SC-001 and SC-002. Only selected content and its dependencies appear. The host loads the effect with the launcher closed.

### Tests for User Story 2

- [X] T059 [P] [US2] Cover defaults, dependency closure, locked required components and same-version add/remove in `tests/integration/components.test.ts`.
- [X] T060 [P] [US2] Cover scope conflicts, elevation denial, invalid callers, replay, revalidation after protected copy and interrupted helper acknowledgement in `src-tauri/crates/vst3-helper/tests/ownership.rs`.
- [X] T061 [P] [US2] Test rejection of evidence for a sibling plugin or different archive, selection totals, host labels, preset locations, rescan advice, permission disclosure and focus return in `tests/desktop/plugin.test.tsx`.

### Implementation for User Story 2

- [X] T062 [P] [US2] Bind host evidence to a single VST3 build within its release and validate test scope separately from format support in `src-tauri/crates/catalog/src/hosts.rs`. [data-model.md](data-model.md#published-identities) — `Host result.Build`, `Host result.component ID`, `Host result.archive digest`, `Host result.OS`, `Host result.host name/version`, `Host result.scope`, `Host result.outcome`, `Host result.evidence reference`.
- [ ] T063 [P] [US2] Implement protected machine ownership, journal and cross-user exclusion in `src-tauri/crates/vst3-helper/src/store.rs`. [data-model.md](data-model.md#local-records) — `Shared installation.System plugin identity`, `Shared installation.owner OS principal`, `Shared installation.product/component`, `Shared installation.generation`, `Shared installation.protected inventory`, `Shared installation.recovery record`.
- [ ] T064 [P] [US2] Prepare the pilot effect for three releases in `tests/fixtures/audio.ts` with a stable, unique VST3 class ID, presets, standalone and docs. Use different IDs for isolated fixture and native copies. Define the signed native integration profile and `build:native-test` script in `src-tauri/tauri.native-test.conf.json` and `package.json` per the quickstart.
- [ ] T065 [US2] Validate discovery roots, scope options, bundle layouts, duplicate class IDs and location shadows in `src-tauri/crates/platform/src/vst3.rs`. Keep support files and recovery data outside scan paths.
- [ ] T066 [P] [US2] Implement running-app and scanner observation, bounded open-file checks and uncertain-state deferral in `src-tauri/crates/platform/src/macos/busy.rs`.
- [ ] T067 [P] [US2] Implement Restart Manager checks on inner binaries and actual files, including sharing violations and inaccessible sessions, in `src-tauri/crates/platform/src/windows/busy.rs`.
- [ ] T068 [US2] Authenticate helper requests, verify signed evidence again in protected staging, limit changes to owned VST3 entries and reconcile durable receipts in `src-tauri/crates/vst3-helper/src/main.rs`.
- [ ] T069 [P] [US2] Integrate scoped ServiceManagement authorization, signed helper packaging and registration in `src-tauri/crates/platform/src/macos/helper.rs`.
- [ ] T070 [P] [US2] Integrate signed helper packaging, elevation, secure caller binding and cancellation under UAC in `src-tauri/crates/platform/src/windows/helper.rs`.
- [X] T071 [US2] Add busy and ownership rechecks before all moves, including reversal and recovery, in `src-tauri/crates/manager/src/transaction.rs`. Return a retryable wait without terminating hosts.
- [X] T072 [US2] Implement same-release component edits, approved content locations, preserved choices and managed-only removals in `src-tauri/crates/manager/src/components.rs`. Extend `src-tauri/src/commands/library.rs` with component quotes and host details.
- [X] T073 [US2] Wire Manage, standalone Launch, totals, consent, host scope and rescan guidance in `src/views/Product.tsx` and actual paths in `src/views/Settings.tsx`.
- [ ] T074 [US2] Build the signed native profile, verify root restrictions, collision refusal and test-only identifiers per the quickstart, then execute B in OpenStudio on macOS and Ableton Live on Windows, inspecting the loaded version and path. Record per-host results and denied-permission behavior in `artifacts/story/us2-hosts.md`.
- [ ] T075 [US2] Execute C on the local REAPER evaluation only. Record host and plugin versions, scan, insert, playback and bypass outcome in `artifacts/story/us2-reaper.md`. Limit the claim to basic compatibility.

**Checkpoint** — A single audio product supports selectable parts without silent additions, unsafe elevation or forced exits.

---

## Phase 5: User Story 3 - Decide when to update and recover a previous version (Priority: P1)

**Goal** — Show Update by default, honor opt-in and pins, protect running software and provide local and online rollback. Covers FR-009, FR-010, FR-011 and FR-013.

**Independent test** — Run D and E (3.1–3.7, SC-002 and SC-003) against a seeded three-release library. Verify no artifact request before approval, deferred busy-host retry, restored version pins and unchanged personal data.

### Tests for User Story 3

- [X] T076 [P] [US3] Test startup, elapsed 24 hours, manual refresh, policy changes, rejected stale quotes and zero unapproved transfers, automatic waits for destination changes or elevation, decline without requeue and manual retry in `tests/integration/policy.test.ts`.
- [X] T077 [P] [US3] Test three versions, both restore routes, explicit offline return to the newer backup, withdrawn targets, missing selected builds and unchanged presets in `tests/integration/rollback.test.ts`.
- [X] T078 [P] [US3] Test active DAW, scanner, probe failure, late process start and retry after voluntary exit in `tests/integration/busy.test.ts`.

### Implementation for User Story 3

- [X] T079 [US3] Persist authenticated offline evidence and private backup pointers in `src-tauri/crates/manager/migrations/008_recovery.sql` and `src-tauri/crates/manager/src/backup.rs`. [data-model.md](data-model.md#local-records) — `Recovery copy.previous generation`, `Recovery copy.product`, `Recovery copy.private storage locations`, `Recovery copy.signed release evidence`.
- [X] T080 [P] [US3] Implement coalesced startup, daily and manual checks, server backoff and stale-data suppression in `src-tauri/crates/manager/src/schedule.rs`.
- [X] T081 [P] [US3] Resolve the highest compatible update, preserve selections, display missing parts and evaluate manual, automatic and pinned authorization in `src-tauri/crates/manager/src/policy.rs`.
- [X] T082 [US3] Recheck policy and release eligibility before mutation, cancel invalidated authorizations, persist approval waits and declined releases, and defer busy updates in `src-tauri/crates/manager/src/update.rs`. Keep launch available during transfer.
- [X] T083 [US3] Rotate the verified outgoing generation with the installation commit in `src-tauri/crates/manager/src/transaction.rs`. Rotate in either direction on healthy version changes only. Preserve the good backup on damage, failure or same-version edits.
- [X] T084 [US3] Implement confirmed offline restoration including explicit return to a newer local copy, compatible older online downloads, withdrawal checks and persistent restore pins in `src-tauri/crates/manager/src/restore.rs`. Preserve the automatic preference under the pin.
- [X] T085 [US3] Connect setPreference, update and restore quotes, history and approved busy retries through `src-tauri/src/commands/versions.rs` and `src/bridge/versions.ts`.
- [X] T086 [P] [US3] Show Update beside current actions, release notes, history source, backup rotation and pin replacement warnings, busy guidance and Awaiting approval with Review and Cancel in `src/views/VersionActions.tsx`.
- [X] T087 [P] [US3] Implement per-product automatic toggles and pin controls with revision conflicts in `src/views/UpdateSettings.tsx`.
- [ ] T088 [US3] Mount the controls in `src/views/Product.tsx` and `src/views/Settings.tsx`. Run D and E using the isolated native profile with OpenStudio and Live including load after each restore. Save results in `artifacts/story/us3.md`.

**Checkpoint** — Defaults remain manual. Only opted-in products update automatically and both restoration paths leave a pinned working version.

---

## Phase 6: User Story 4 - Control downloads and survive interruptions (Priority: P1)

**Goal** — Keep concurrent transfers controllable and recover cleanly after interruption. Covers FR-008 and FR-012.

**Independent test** — Run F (4.1–4.4, SC-004) with two queued items and a staged multi-component change. Check Recovery paused with a blocked drive, host or permission, then resolve, retry and verify an identical settled state on the next restart.

### Tests for User Story 4

- [X] T089 [P] [US4] Exercise strong validators, 206, 200, 416, changed content, throttling, corrupt parts and interruption in `tests/integration/resume.test.ts`.
- [ ] T090 [P] [US4] Interrupt every journal boundary including second-component replacement, cross-volume moves, declined permission, missing volume, busy host, unaffected product availability, obstruction clearance, retry and helper acknowledgement in `tests/integration/crash.test.ts`.
- [X] T091 [P] [US4] Test queue order, independent controls, state announcements and event-gap reloads in `tests/desktop/downloads.test.tsx`.

### Implementation for User Story 4

- [X] T092 [US4] Persist transfer checkpoints and validate partial identities in `src-tauri/crates/manager/migrations/009_transfers.sql` and `src-tauri/crates/manager/src/transfer.rs`. [data-model.md](data-model.md#local-records) — `Transfer.Operation`, `Transfer.component`, `Transfer.part index`, `Transfer.expected digest`, `Transfer.length`, `Transfer.downloaded bytes`, `Transfer.strong validator`, `Transfer.private partial file ID`, `Transfer.state`.
- [X] T093 [P] [US4] Implement Range and If-Range validation, expiring URL refresh, manager-authorized part reuse and explained restarts in `src-tauri/crates/provider/src/resume.rs`.
- [X] T094 [P] [US4] Implement queue scheduling, progress and speed, pause, cancel, retry authorization, waiting-item fairness and restart persistence in `src-tauri/crates/manager/src/queue.rs`.
- [X] T095 [US4] Route all product transfers through the scheduler, serialize live changes, repeat T052 verification on resumed bytes, block unsafe cancellation, persist Recovery paused and revalidate on Retry before completing recovery in `src-tauri/crates/manager/src/operation.rs`.
- [X] T096 [US4] Implement control, allowed actions, coalesced progress and immediate state changes in `src-tauri/src/commands/downloads.rs`. Keep the retry history tied to the original operation and reauthorize each attempt.
- [X] T097 [US4] Mount queue, retry timing, recovery explanations and independent controls in `src/views/Downloads.tsx` and `src/main.tsx`. Verify unaffected products remain accessible.
- [X] T098 [US4] Generate a multipart archive above 2 GiB in `tests/fixtures/large.ts`. Run F and compare hashes and records across both restarts in `artifacts/story/us4.md`.

**Checkpoint** — Interrupted transfers either resume verified bytes or explain a restart. Incomplete products never appear ready.

---

## Phase 7: User Story 5 - Repair or remove software without losing personal files (Priority: P2)

**Goal** — Verify, repair and remove managed files without changing personal data. Covers FR-014.

**Independent test** — Run G (5.1–5.3, SC-004) on a seeded damaged utility with personal neighbors. Repair preserves version and preferences. Rescue works with a damaged withdrawn source, including after interruption. Uninstall removes only managed files.

### Tests for User Story 5

- [X] T099 [P] [US5] Compare before and after inventories for missing, modified, foreign and conflicting files, disconnected volumes, unavailable repairs, revoked restore targets, interrupted rescue and backup survival in `tests/integration/repair.test.ts`.
- [X] T100 [P] [US5] Verify uninstall cancellation, shared-owner conflicts, retained favorites, pin clearing and interrupted recovery in `tests/integration/uninstall.test.ts`.

### Implementation for User Story 5

- [X] T101 [P] [US5] Implement read-only inventory comparisons, health distinctions and actionable reports in `src-tauri/crates/manager/src/verify.rs`.
- [X] T102 [P] [US5] Implement removal previews for active and backup ownership, preserving personal neighbors and suppressing transfer in `src-tauri/crates/manager/src/removal.rs`.
- [X] T103 [US5] Restore only the selected same-version components through verified staging and journaled replacement in `src-tauri/crates/manager/src/repair.rs`. When repair is blocked, route separately confirmed rescue through `src-tauri/crates/manager/src/restore.rs`. Stage from a verified eligible copy, journal damaged pre-state, preserve the backup on success and failure, and never silently change versions.
- [ ] T104 [US5] Commit confirmed uninstall through the shared busy, elevation and recovery path in `src-tauri/crates/manager/src/uninstall.rs`. Clear the pin and retain unrelated preferences.
- [X] T105 [US5] Expose verify and maintenance previews through `src-tauri/src/commands/maintenance.rs`. Add damage reporting, retry, repair, explicit local rescue and removal confirmation to `src/views/Product.tsx`.
- [X] T106 [US5] Execute G for each pilot including a personal file inside a managed directory and compare file hashes, remaining records and launch behavior in `artifacts/story/us5.md`.

**Checkpoint** — No saved game, project, preference, user preset or unrelated neighbor was removed or altered.

---

## Phase 8: User Story 6 - Publish trustworthy releases and update the launcher (Priority: P2)

**Goal** — Automatically list verified stable releases from registered sources and update the launcher independently. Covers FR-015, FR-016 and FR-017.

**Independent test** — Run H and I (6.1–6.5, SC-005 and SC-007) using two controlled repositories and a populated library. Exactly the eligible releases appear. Rejected input changes no installed files. Only the launcher version changes during its upgrade.

### Tests for User Story 6

- [X] T107 [P] [US6] Test registration changes, tag and repository mismatch, duplicate IDs, pagination, credential-free public reads, stale sources and withdrawn reappearance in `src-tauri/crates/publisher/tests/reconcile.rs`.
- [X] T108 [P] [US6] Test signing vectors, key overlap, modified descriptors, anonymous access failures, incompatible assets and invalid inventories, inline and overflow limits, history integrity and hard-cap behavior in `tests/integration/publication.test.ts`.
- [X] T109 [P] [US6] Test malformed feeds, wrong updater key, invalid platform entries, downgrade attempts, active work and persisted state after restart in `tests/integration/launcher-update.test.ts`.

### Implementation for User Story 6

- [X] T110 [P] [US6] Define reviewed source registrations, retained identities, allowed keys and withdrawal records in `distribution/templates/catalog/registry.json` and `distribution/templates/catalog/withdrawals.json`. Supply synthetic examples only.
- [X] T111 [P] [US6] Implement inventory creation from final signed bytes, ZIP64 packaging, ordered part hashes and release descriptor generation in `src-tauri/crates/publisher/src/package.rs`.
- [X] T112 [P] [US6] Implement the separate Tauri update feed client with explicit check and apply, target matching, signature checks and newer-version enforcement in `src-tauri/src/updater.rs`.
- [X] T113 [US6] Implement registered-source enumeration, stable filtering, retries, retention and previous-snapshot reconciliation in `src-tauri/crates/publisher/src/reconcile.rs`.
- [X] T114 [US6] Validate every new advertised download anonymously, enforce descriptor, component, platform, file and asset limits and recheck existing identities in `src-tauri/crates/publisher/src/validate.rs`. Never execute downloaded code.
- [X] T115 [US6] Implement deterministic snapshot assembly, bounded digest-addressed history pages, overflow alerts, durable withdrawal precedence, change-only sequencing, isolated signing and key rotation in `src-tauri/crates/publisher/src/sign.rs` and `src-tauri/crates/publisher/src/main.rs`.
- [ ] T116 [P] [US6] Create the product packaging workflow in `distribution/templates/product/.github/workflows/release.yml`. Sign platform code, notarize Mac builds, sign descriptors, verify all assets before stable publication and restrict signing credentials.
- [ ] T117 [P] [US6] Create the serialized hourly, registration-change, withdrawal-change and manual catalog workflow in `distribution/templates/catalog/.github/workflows/catalog.yml`. Pin the CLI revision, isolate validation from signing, publish and validate anonymous history access before switching the Pages root.
- [ ] T118 [US6] Configure separate signed updater artifacts and production trust roots in `src-tauri/tauri.conf.json`. Configure protected Mac and Windows NSIS build jobs and feed validation in `.github/workflows/launcher.yml`. Defer candidate generation until after T119.
- [X] T119 [US6] Quiesce product mutations, persist the queue and flush the journal before installer handoff in `src-tauri/src/commands/updater.rs`. Wire checkLauncher and applyLauncher with explicit approval in `src/views/Settings.tsx`.
- [ ] T120 [US6] Verify real source IDs, redistribution decisions, named signing owners and key IDs in `docs/release/pilots.md` before live use. Require explicit publication approval before applying the protected templates from T116–T117. Block live activation if evidence is missing.
- [ ] T121 [US6] After T119 and T120, generate two increasing signed launcher versions for both targets with the completed updater in `.github/workflows/launcher.yml`. Verify the feed against the packages and record versions and hashes in `artifacts/story/upgrade-pair.json`.
- [ ] T122 [US6] Apply the workflow templates to the approved repositories and rehearse H and I with authorized pilot sources and signed launcher versions. Compare library state before and after upgrade and record publication and withdrawal outcomes in `artifacts/story/us6.md`.

**Checkpoint** — Catalog publication is automatic for eligible releases. Client installation policy and launcher updates remain independent.

---

## Phase 9: Polish & Cross-Cutting Concerns

**Purpose** — Verify the assembled product against every release gate on the planned targets.

- [ ] T123 [P] Audit key separation, capability scope, signatures, helper identity, database privacy and absence of fixture switches in packaged builds in `tests/integration/release-boundary.test.ts`.
- [X] T124 [P] Exercise the complete keyboard flow, focus restoration, status announcements and non-color feedback in `tests/desktop/accessibility.test.tsx`. Address findings in `src/components/Feedback.tsx`.
- [X] T125 [P] Measure warm startup, blocked network, concurrent transfer memory and multipart throughput per the profiling guide in `tests/integration/profile.ts`. Record required measurements and follow-up for advisory misses in `artifacts/story/profile.md`.
- [X] T126 [P] Document product registration, signer rotation, release withdrawal, safe retry, rollback, support evidence and host rescan instructions in `docs/release/runbook.md` and `docs/user-guide.md`.
- [ ] T127 Verify that scripts match the guide, then run the locked checks and all automated failure cases from `specs/001-mg-launcher/quickstart.md`. Resolve regressions, rebuild the signed version pair after any fixes and revalidate the feed. Record exact revisions, test commands, versions and digests in `artifacts/story/candidate.json`.
- [ ] T128 Run J (2.1 and 3.3, SC-006) with a first-time user on each platform without coaching. Record all three answers against displayed state in `artifacts/story/usability.md`.
- [ ] T129 Execute applicable quickstart A–I with signed builds on Apple Silicon, including minimum macOS 14 coverage, OpenStudio full qualification and local REAPER smoke only. Archive per-build evidence and link it in `artifacts/qualification/macos.md`.
- [ ] T130 Execute applicable quickstart A–I on Zeus with Windows 11 x64, real system VST3 elevation and Ableton Live full qualification. Exclude Mac-only C. Archive per-build evidence and link it in `artifacts/qualification/windows.md`.
- [ ] T131 Reconcile all 28 scenarios, FR-001 through FR-017, SC-001 through SC-007 and both constitution reviews in `docs/release/qualification.md`. Link sanitized revision/platform evidence, expected and observed results, omissions and failures. Record a blocked decision for any missing or failing required case.

**Checkpoint** — Only complete, passing, revision-specific evidence supports release. A checklist of authored tests alone is insufficient.

---

## Dependencies & Execution Order

### Phase dependencies

Setup (T001–T007) → shared foundation (T008–T042) → story delivery → cross-cutting qualification (T123–T131). All six stories must pass before the release decision. Use the listed order for a single implementer. The graph shows where separate work can start earlier.

### User story dependencies

```text
Setup → Foundation → US1 → US2 → US3 ┬→ US4 ──┐
                                      └→ US5 ──┼→ US6 integration → Qualification
Foundation → US6 publisher and updater preparation ─┘
```

| Story | Entry and completion dependencies | Independent demonstration |
| --- | --- | --- |
| US1 | T042. Use the fixture provider in place of the live catalog. | A with two portable products |
| US2 | Reuse US1 install and preview paths. Include the platform helper in native test builds. | B and C with a single audio product |
| US3 | Reuse US1 launch and US2 component and busy checks. Inject catalog changes and clock ticks. | D and E from seeded release 1 |
| US4 | Integrate after US3 for ordered migrations and rollback-aware fault injection. | F from an isolated two-item queue |
| US5 | Reuse US3 ownership and recovery state. Can proceed alongside US4 using a seeded installation. | G with damaged files and personal neighbors |
| US6 | Publisher and standalone updater preparation T107–T117 can start after T042 using frozen fixtures. Join completed US1–US5 before T118–T122. | H and I with controlled sources and a prepopulated library |

### Within each user story

Finish test cases before implementation. Build state and policy before exposing commands.
For each command addition, wire its native module, explicit Tauri permissions and typed
client together. Merge registrations and migration lists serially. Run the relevant
quickstart checks and earlier regression cases before marking the story complete.
The US3 recovery and busy checks use seeded complete transfers. US4 extends those
checks to interruption and restart.

### Parallel opportunities

T004–T006 split build setup by toolchain. T013–T019 share the published format but
own separate modules. T022–T029 can use the declared schema interfaces in parallel
before the migration join at T030. Use separate test profiles, build directories and
fixture ports. Serialize tests touching the same DAW, installation or shared root.

## Parallel examples by user story

| Story | After | Concurrent work | Join |
| --- | --- | --- | --- |
| US1 | T053 | T054 Discover, T055 Library, T056 Product, T057 Settings | T058 |
| US2 | T065 | T066 Mac host checks and T067 Windows host checks | T068 |
| US3 | T079 | T080 refresh scheduling and T081 version policy | T082 |
| US4 | T092 | T093 resume transport and T094 queue controls | T095 |
| US5 | T100 | T101 inventory checks and T102 removal previews | T103 |
| US6 | T115 | T116 product workflow and T117 catalog workflow | T118 |

## Implementation Strategy

### MVP first

Complete T001–T058. Demonstrate a signed fixture catalog, anonymous install, folder
selection, favorites, invalid-target rejection and offline launch on both platforms.
This is an internal milestone. Production distribution and full host qualification
remain part of the first release.

### Incremental delivery

1. Prove portable installation and the authority boundary before requesting elevated writes.
2. Validate the VST3 and standalone combination, then test pins, host deferral and both restore routes.
3. Exercise interrupted transfers and maintenance against disposable data before using public pilots.
4. Qualify the publisher and independent launcher upgrade with signed builds. Run every release gate.

### Parallel team strategy

After foundation, one workstream can prepare distribution while the other builds the
library and native install paths. After US3, split transfer resilience and maintenance.
One integrator owns shared command registration, final workspace configuration and
the signed candidate. Repeat affected checks when candidate bytes change.

## Notes

- Generic validation runs on the current Mac. Reserve Zeus for Windows-specific work.
- Use only approved destinations and pilot releases. Never publish fixture keys or private binaries.
- Evidence must include the build, target, expected behavior, observed result, status and open failures.
- Full VST3 qualification uses OpenStudio and Ableton Live. The local REAPER evaluation covers only basic discovery, insertion, playback and bypass.
