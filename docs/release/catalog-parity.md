# Catalog contract and Phase 1 evidence

The comparison starts at `bb66df8` (Preview 7). The distributed launcher now uses the shared read model and one refresh scheduler.

## Read contract

Call `watchCatalog(replace, onError)` once for the shell and use its returned cleanup function on teardown. The native channel has one subscriber per main window. The client subscribes before requesting `{"command":"catalogSnapshot"}` through `dispatch`. The request takes no other fields. The product handlers retain platform-specific actions. Installs go through the reviewed queue.

- The [native projection](../../src-tauri/src/catalog_view.rs) and [TypeScript model](../../src/bridge/models.ts) share one [test vector](../../tests/fixtures/catalog-parity.json). The vector uses synthetic details and symbolic release keys. Rust tests compare the serialized response after checking native references for uniqueness. Renderer tests feed the same details to existing views.
- A revision orders UI state within one launcher session. Equal revisions can include operation progress. Event sequence numbers restart on subscription. Ignore duplicates, reload on gaps or reconnection and reject older snapshots. A signed catalog sequence is a separate decimal string per feed. A launcher update offer remains outside the product catalog.
- Use qualified IDs for React keys, selection and operation matching. Use the source-specific details only when adapting legacy views. A release reference identifies a product, native target, version and source selector. Online history and local backup for the same version have distinct references. Display actions describe what a user can request. Existing native handlers still verify consent, eligibility and ownership before writing.
- The live read verifies each cached feed independently. It performs no refresh, table initialization, automatic update or recovery. Pending VST3 work blocks changes. Plugin recovery runs before subscription. Downloads observes durable operations and their control IDs.
- In tests, map the fixture snapshot through the same response shape. The app never accepts a request to pick a provider, directory, key or network endpoint.

## Baseline journeys

The [baseline manifest](catalog-baseline.json) records historical fixture evidence on Apple Silicon macOS and Windows x64. Each platform had 27 verified operations and 52 PNGs in two sizes. The gallery digest hashes the concatenated PNG bytes in sorted relative-path order under `artifacts/baselines/paired-reference/<os>/`. Executable and preserved-file hashes come from the separate `artifacts/regression/<os>/core-test-journey.log` runs. Both systems reported identical preserved-file hashes for Score, Utility and Gain. Compiled binaries may change between builds.

| State | Expected behavior and checks | Saved gallery names or automated coverage |
| --- | --- | --- |
| Fresh | Read before refresh. No installed rows, operation entries or new plugin tables. | discover, empty, native read-only tests |
| Populated | Match installed versions, favorites, parts and usable launch actions. Repeated reads leave receipts, preferences and files alone. | installed, library, components, signed-cache test |
| Offline | Keep playable entries, disable online transfers, retain verified local restore and show the affected feed. | offline, rollback, catalog renderer tests |
| Withdrawn | Retain the installed game's Play and Uninstall actions after its last compatible build vanishes. No remote install. | Preview and catalog renderer tests |
| Incompatible or held | Preserve an unavailable card and the hold reason. A failed plugin feed leaves game choices intact. | Preview platform tests and shared vector |
| Pinned | Preserve the pin and automatic preference separately. Allow an eligible local backup while blocking a pinned plugin version change. | pinned, rollback, native policy tests |
| Interrupted | Resume and cancel target the same operation ID. Pending replacement stays blocked until explicit lifecycle recovery. | downloads, recovery, recovered, query-only VST3 test |
| Damaged | Withhold launch. Allow eligible repair online or local rescue offline. Preserve unrelated files during repair and removal. | damaged, repair, repaired, historical journey hashes |

## Reproducing the checks

Use the [development toolchain](../development.md). Run `npm run check`, `npm test` and `npm run build`. Run the native suites separately.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --features preview --lib
cargo test --locked --manifest-path src-tauri/Cargo.toml --features fixtures --lib
```

With locally built fixture archives, the following test exercises a disposable library using a signed cache and SQLite query-only mode. It needs no listening socket.

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --features fixtures --lib catalog_snapshot_from_signed_cache -- --ignored
```

Run `npm run test:integration` and `npm run test:journey` where loopback listeners are available. The journey includes the cache test and checks populated offline snapshots across process restarts. Keep native desktop comparisons separate from hosted CI. Before publishing, capture fresh paired native runs including unavailable and withdrawn products, compare both sizes and record any changed actions or inventory. The historical gallery does not establish that this change has passed a new Windows desktop run.

## Phase 6 local evidence, December 23, 2026

Apple Silicon macOS, working tree based on `bb66df8`. The production renderer and fixture renderer built separately. All 47 desktop tests passed, as did the feature rejection checks, executable isolation checks, signed archive lifecycle tests and release routing tests. With the same cached signed catalogs and prerelease preference, a Preview 7 database migrated to schema 3 produced the same product actions and operations as a clean database.

The macOS watcher could not start during Tauri packaging. The offline rehearsal used release-mode Cargo executables in copies of the Preview 7 bundle. The test updater verified version-bound signatures under an ephemeral key, replaced the temporary app twice, checked the executable against each clean build and reopened the database with its preferences intact. The executable hashes below identify local test builds only.

| Local version | SHA-256 of ad hoc signed executable |
| --- | --- |
| 0.1.0-preview.8 | `0acc111f00528c4edb1ad8d481934a3df4a981e28984b4c52acb5519157d90d3` |
| 0.1.0-preview.9 | `e8c8d9f35d3a94aefbf11d84ab7840a1dc2ad089b6f90e41255bd1fb229c686d` |

The separate Preview 6 → 7 rehearsal verified an existing production notice and both platform packages. No candidate was published. The integration suite passed 25 of 31 tests. Loopback listener permissions blocked six and prevent a full fixture journey here. Native restarts, real host and network behavior, paired screenshots, the Windows installer and production-signed candidate offers remain release gates.
