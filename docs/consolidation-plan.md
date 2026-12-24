# MG Launcher consolidation plan

Proposed migration from `bb66df8` (Preview 7). This plan covers the desktop app, compatibility with existing installs, tests and packaging. It does not change the published catalogs or introduce a new release channel.

**Decision — one launcher for everyone.** The current group of friends is testing the same MG Launcher that will eventually be offered to the public. Everyone gets the same release for their platform, the same product catalog, the same features and one signed launcher update stream. Opening distribution to the public should require no reinstall, profile switch or channel selection.

| Use | What runs | How it is distributed |
| --- | --- | --- |
| Everyday use, beta feedback and eventual public use | MG Launcher with real games, plugins, Downloads and Settings | One release per version with macOS and Windows packages |
| Automated tests and controlled failure rehearsals | The same UI and operation engine with disposable data and simulated services | Internal test tooling only, excluded from user downloads and updater offers |

**Release continuity** — Evolve the existing Developer Preview in place. Use **MG Launcher** in navigation, window titles and user guidance. Existing preview identifiers, bundle paths and signed protocol names may remain internally for upgrade compatibility. Keep the current version visible. A prerelease version describes the maturity of that release. Per-product prerelease opt-ins still control which game and plugin builds appear.

**Phase 1 status** — Both backends implement the shared read contract. [Catalog parity and baseline evidence](release/catalog-parity.md) covers the automated comparisons, existing Mac and Windows records and outstanding native checks. The packaged preview keeps its existing UI until cutover.

**Phase 3 status** — The consolidated shell reads recent live operations and blocked recovery through the shared queue. The existing game and VST3 receipts remain authoritative. [Offline upgrade checks](development.md) cover lock contention, backup failure, low space and process interruption. The packaged UI cutover remains separate.

## Internal test isolation and product-specific safeguards

- Keep Cargo's mutually exclusive `fixtures` and `preview` builds, fixture-only `desktop-test`, and the unconfigured shell without live authority. Only the existing `preview` build is distributed. Rust selects services at build time. Never add an environment selector or gate user features on membership in a testing group. Never accept a profile, network origin, signing key or arbitrary filesystem destination from JavaScript.
- Fixtures keep their disposable roots, local service, synthetic trust, deterministic failure injection, simulated host and inert updater. Preview keeps its app identity, verified GitHub feeds, real per-user destinations and signed updater. A missing live feed must never cause fallback to test content.
- Keep distinct game, plugin and launcher verification rules. Share the presentation and operation lifecycle. Preserve specialist code for portable packages, native VST3 adoption and replacement, and launcher activation. A plugin refresh can currently install an automatic update, so a comparison run must use recorded inputs and pure projections only.
- Treat the [original desktop contract](../specs/001-mg-launcher/contracts/desktop.md), [fixture guide](fixture-guide.md) and [user guide](user-guide.md) as complementary. Preserve later preview additions such as prerelease opt-in and adoption even where the original [spec](../specs/001-mg-launcher/spec.md) excluded them. Keep default stable-only behavior.

## Feature preservation checklist

Each row needs a baseline scenario, a shared-app test and a recorded result per applicable profile before retiring its old path. Every user-facing feature from either implementation belongs in the distributed launcher wherever the product supports it. Passing only in fixtures is insufficient. Record unsupported package requirements explicitly and keep simulation controls internal.

| Area | Behavior to retain and verify | Starting evidence |
| --- | --- | --- |
| Discover and Library | Keep custom game artwork, genre, featured cards, quick actions, details and notes. Preserve Games/Plugins tabs and application support. My Library opens installed items with a clear way to browse all. Search, favorites, category, installed and update filters intersect and clear. | Desktop library, preview and shell tests |
| Catalog and offline use | Load cached cards first. Keep feed-specific status, timestamps, backoff and warnings. Reject invalid signatures, replay and changed bytes at equal sequence. Select newest compatible build per OS, retain older choices and explain unavailable cards. Preserve local actions when the last build disappears. | Preview Rust catalog tests, integration catalog tests |
| Games and applications | Preserve per-title prerelease choice, explicit unsigned-build review, exact tag and digest, sizes, install, Play/Launch, version switch, online rollback and uninstall. Verify inventory and architecture. Block destructive changes to modified or unknown files. | Preview desktop tests, live lifecycle and portable tests |
| Components and folders | Preserve required parts, optional presets, standalone executable and docs, dependencies, component changes at installed version, disk estimates, default and per-install locations, safe folder reveal and launch by ID. Never move existing installs on default change. | Component, plugin, downloads and portable tests |
| Native VST3 | Keep per-user paths, installation details, rescan guidance, host results, holds, explicit adoption of matching copies, duplicate/modified/system-copy protections, busy-host deferral, authenticated receipts, backup swap, pinned offline restore and removal. | Plugin Rust tests and disposable live plugin rehearsal |
| Update policy | Keep manual defaults, separate beta/auto/pin choices, decline and reapproval rules, daily live plugin refresh and exact platform/build host approval for automatic updates. Review Update All across filters, skip ineligible items and verify each installed result independently. Preserve per-build consent. | Policy, updates and preview tests |
| Downloads | Preserve queue position, two transfer slots, progress, speed, ETA, stages, pause/resume/cancel/retry, server delays, attempt count, recent history and links from product pages. Keep recovery guidance, dismissal and restored version distinct from success. | Downloads, resume, busy and crash tests |
| Integrity and recovery | Verify and repair the same version, preserve the last good backup, rescue damaged installs, allow a newer local return, support eligible online history. Preserve personal files and unrelated preferences. Reconcile interrupted changes or show Recovery paused with Retry. | Rollback, crash and lifecycle tests |
| Settings and self-update | Preserve root selection where supported, folder reveal, catalog refresh, actual running version, startup/six-hour/manual checks, notes, Later, explicit recheck, offer binding, signed install and restart. Rehearsal stays inert. | Launcher update tests and signed release-pair rehearsal |
| Interaction and tooling | Preserve keyboard navigation, focus return, named status, contrast, reduced motion, small windows and default install within three actions. Keep fixture drivers, gallery, regression metrics, publisher rehearsals and release automation usable. | Accessibility, journey, regression and distribution suites |

Product capabilities apply to actual package support. For example, a single-archive game should gain queue controls, while optional component selection requires component metadata. Do not fabricate live releases or host evidence to exercise a control.

## Implementation sequence

### 1. Freeze the baseline and define one contract

- Record paired journeys on Apple Silicon macOS and Windows x64. Include fresh, populated, offline, withdrawn, incompatible, pinned, interrupted and damaged states. Capture expected commands, allowed actions, file inventories and database outcomes alongside screenshots.
- Extend `src/bridge/{client,models}.ts` and the Rust protocol around one typed `dispatch` and `subscribe`. Adapt today's fixture `command` and preview `action` messages at the boundary while migrating. Keep local main-window checks on both endpoints.
- Use stable source-qualified product IDs and opaque release references. Map numeric fixture releases and live tag/target/digest combinations without coercing one into the other. Keep independent game and plugin sequences, a separate launcher offer and a monotonic UI revision. Resnapshot on event gaps or reconnect.
- Have Rust return supported actions, eligibility and blocking reasons per product, release and operation. Revalidate every command natively. Add serialization tests for both profiles, including colliding IDs, stale revisions, forged actions and malformed payloads.

**Exit** — Recorded snapshots render identical product sets, choices, permissions and warnings to each baseline. One failed feed leaves the other usable. No migration or network writes occur during comparison.

### 2. Build the shared shell behind the existing release entry point

**Implementation status** — The [shared shell](../src/Shell.tsx) now owns navigation, focus return and page selection. The [desktop tests](../tests/desktop/consolidated.test.tsx) cover both native bridge shapes, transfer status, updater lifetime and stale consent. The packaged comparison entry also exposes Downloads so interrupted transfers stay accessible. See [development setup](development.md#consolidated-launcher) for the four-page build. Fresh native Mac and Windows walkthroughs remain open.

- Use `App.tsx` as the navigation and focus foundation. Extract artwork and version controls from `Preview.tsx`, integrate `PluginCard.tsx` and `LauncherUpdates.tsx`, and route all requests through the bridge. Reconcile styles and remove fixture-specific labels from shared views.
- Use one product detail and confirmation flow with product-specific sections. Keep Discover, Library, Downloads and Settings reachable. Show truthful live transfer state while migrating. Enable controls only when the backend supports them.
- Mount the updater once. Show available updates across pages and keep manual checks in Settings. Use the native version instead of the base package version. Separate catalog refresh, plugin scheduling and launcher timers so navigation cannot duplicate checks.

**Exit** — Both sets of desktop tests run against the same shell. Verify keyboard-only journeys and the original preview's consent, adoption and update dialogs. Keep the existing live entry point available for comparison until cutover.

### 3. Extract operation management and protect existing data

- Move reusable planning, scheduling, event delivery and control logic out of `src-tauri/src/commands/` incrementally. Inject catalog lookup, transfer source, roots and product handlers. Remove fixture names and test-host messages from `manager/src/queue.rs`. Keep fixture keys, loopback transport and simulated components behind fixture gates.
- Retain the preview identifier, bundle name, `developer-v1/library.lock`, `library.sqlite`, digest directories, inventories and VST3 paths. Keep the existing preview tables authoritative for installed state. Do **not** open that database as a fresh manager Store. Its schema and migration history differ.
- Add versioned operation tables to the live database under a separate namespace, with a shared queue interface over both stores. Keep receipt changes and operation completion in the same SQLite transaction. Journal filesystem changes before replacement. Use one writer per profile and one owner per product mutation.
- Before the first schema change, acquire the existing lock, take a verified private SQLite backup, and reconcile or isolate pending plugin work. Preserve both signed feed snapshots, `opts`, `installed`, `vst_state`, `vst_receipts` and `vst_pending`. Support missing plugin tables on game-only profiles. Never import fixture data, guess ownership or trigger automatic installs during migration.

**Exit** — Upgrade disposable copies of fresh, game-only and populated Preview 7 profiles offline. Interrupt migration before and after commit, reopen twice, reject a second writer and compare receipts, paths, preferences, backups and file hashes. Test low space and failed backup without modifying the source. Existing fixture store upgrades still pass.

### 4. Put real downloads through the shared queue

- Start with one live game install end to end. Replace the long-held preview database mutex with short transactions around planning, checkpoints and commit. Download outside the lock. Preserve updater exclusion with an explicit operation barrier before shortening lock scope.
- Bind each quote to source revision, consent, target, digest, components, destination, policy and expiry. Confirm idempotently by request ID. Recheck before replacement, invalidate stale attempts and require new review after material changes.
- Reuse manager checkpointing and provider transfer logic for single archives and multipart fixtures. Validate saved bytes and response validators. Restart safely when range requests are unsupported or content changes. Verify final length, digest, inventory and target before activation.
- Apply the same path to game version changes and plugin package downloads, including automatic jobs. Route local-only actions through the operation lifecycle without fake network progress. Yield paused or blocked slots, reject cancel during replacement and retain actionable history after restart.

**Exit** — Pause one transfer while another completes, restart, resume, retry a corrupted transfer and cancel a queued item. Exercise changed validators, unsupported ranges, offline refresh, host contention and crashes during replacement. Verify responsive navigation, correct operation IDs and no double installs.

**Phase 4 status** — Live games and plugins use two transfer slots, durable checkpoints, consent revalidation and per-operation controls. The packaged comparison entry and consolidated shell share the same live queue. Local signed-archive rehearsals covered game updates, interrupted replacement, paused restart, retry, VST3 installation and offline restore. The [development guide](development.md#consolidated-launcher) lists the checks and remaining network and platform verification.

### 5. Complete product and updater parity

- Port remaining fixture actions and live product policies to the common planner. Distinguish local restore from online rollback, adoption from install and verified repair from replacement. Keep VST3 checks immediately before mutation. Never silently broaden ownership or enable system installs.
- Route manual, batch and automatic updates through the same authorization checks. A batch cannot bypass per-build consent, pins, holds, host evidence or approval. Reject unsafe batch reviews and report partial outcomes using fresh installed state.
- Preserve the independent signed launcher feed and version-bound artifact verification. Block new work during activation, wait for safe quiescence, persist paused work and revalidate the exact accepted offer. Keep packaged-build checks and restart semantics.

**Exit** — Pass every applicable checklist row. Demonstrate cache-only startup, local rollback after withdrawal, busy plugin recovery, rejected stale offers and a real packaged upgrade preserving library choices on both platforms.

**Phase 5 status** — The live shell now exposes favorites, filtering, folder reveal, verification, additive repair, saved game restores, receipt-based VST3 restores and reviewed batch upgrades. The native planner rechecks eligibility and consent before queueing. Launcher activation pauses transfers, waits for replacement and checks the accepted signed offer again. Live single-archive packages still use their native destinations. Optional parts and configurable roots require package support and remain available in fixtures.

The isolated macOS updater rehearsal replaced an extracted Preview 6 bundle with Preview 7, verified signatures and reopened a seeded profile. It also verified the Windows artifact signature. The test uses a mock app context. Native launches, Windows installation, live host contention, network behavior and the Phase 6 candidate upgrade remain open.

### 6. Verify one release path and remove the duplicate implementation

- Run the shared shell as the only entry point in a candidate build. Verify Preview 7 → candidate and candidate → next signed test build on disposable profiles. Keep the existing app identifier, keys, version mapping, bundle paths and Windows per-user installer.
- Compare an upgraded installation with a clean installation of the same release on each OS. With identical settings and catalog data, both must expose the same navigation, actions and next signed offer. Verify the previous installation upgrades in place without creating a second app, shortcut or library.
- Audit [release CI](../.github/workflows/preview.yml), [versioning](../.cz.toml), [packaging](../distribution/preview/package.py), [publishing](../distribution/preview/release.py) and [updater checks](../src-tauri/src/preview/updates.rs) together. The current macOS updater checks the exact bundle path. Preserve that path until an in-place rename is proven. When moving beyond preview tags, test the last prerelease → first public version → next update on the same feed. Keep existing trust checks intact.
- Extend `tests/integration/release-boundary.test.ts` and binary audits to cover the actual preview artifact. Replace source-layout assertions with equivalent isolation checks as modules move. Prove mixed features fail, fixtures cannot write to live roots and shipped builds exclude test keys, loopback controls and automation.
- After parity passes, remove `window.mgPreview`, the duplicate root component, obsolete handlers and temporary translators. Retain specialist adapters and all scenarios. Publish one user guide for the distributed launcher. Move fixture instructions into testing documentation. Update contracts, CI, gallery and release runbook. Review screenshot changes before replacing baselines.

**Phase 6 implementation** — The packaged and development launcher now mount the same App. The fixture build selects a separate test entry at build time and shares the shell. Only reviewed queue requests install live releases. The release workflow checks the executable and renderer before uploading artifacts. [Verification instructions](development.md#consolidated-launcher) cover the local update chain and release checks.

**Stop and recovery rule** — Block rollout on missing actions, unexpected mutations, ownership ambiguity or failed upgrade. Before any new file changes, a failed migration can restore the verified pre-migration database under lock. After changes, reconcile the journal with disk and ship a higher-version signed fix. Never restore stale receipts over newer files or bypass updater downgrade checks.

## Verification and release evidence

At `bb66df8`, Node 24.23.0 passed 32 renderer tests in nine files and two release-boundary tests. This is a starting point only. Native migration, packaging and cross-platform results remain to be collected.

- **Each change** — Run `npm run check`, `npm test`, affected integration tests and Rust tests for each feature separately. Preserve the featureless workspace build. Run the full [locked checks](../.github/workflows/check.yml) before merging.
- **Each migration milestone** — Run `npm run test:integration`, `npm run test:journey`, `npm run audit:fixtures` and paired desktop regression runs. Compare startup p95 over 20 launches for empty and populated libraries against the existing two-second target. Review transfer throughput, memory, network use and soak behavior against the same-machine baseline.
- **Release candidate** — Follow the [preview runbook](release/developer-preview.md) for live lifecycle, VST3 and signed update checks. Retain [qualification](release/qualification.md) distinctions between simulated, native and host-tested evidence. Record commit, OS, profile, scenario, expected and observed outcome, artifact hash and unresolved gaps. Keep publishing separate from rehearsal.

**Rollout pending** — The code cutover is local. Before publishing, complete fresh native comparisons on both operating systems, including actual restarts, the Windows per-user installer, network transfers and a running plugin host. Keep the archived screenshots until reviewed.
