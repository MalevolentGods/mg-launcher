# Phase 0 research — MG Launcher

These decisions resolve the design questions in the [plan](plan.md). They are planning
choices. Native behavior and release credentials require evidence before shipping.

## 1. Desktop authority and testing

**Decision.** Bundle React and TypeScript with Vite. Use Tailwind and locally reviewed
shadcn/ui components. Rust owns the library, native dialogs, queue, verification, launches
and update calls. Explicitly enumerate custom commands in `AppManifest::commands` and enable
only the local main window's required permissions. Deny remote navigation and general shell,
filesystem, HTTP and updater access to the webview. Serve validated media locally, render
notes as text, limit content origins and validate every command again in Rust.

**Rationale.** [Tauri capabilities](https://v2.tauri.app/security/capabilities/) require
explicit scoping of application commands. [Channels](https://v2.tauri.app/develop/calling-rust/)
can carry progress while a fresh snapshot restores state after reconnect. Keep the publisher
independent and share its validation types with the client. Run component and native tests
with injected providers, then exercise packaged apps on each OS. Direct
[tauri-driver](https://v2.tauri.app/develop/tests/webdriver/) does not cover both platforms.

**Alternatives considered.** A general command runner would let catalog text or a compromised
view direct file changes. A browser-only test cannot prove DAW discovery or native elevation.

## 2. Public releases and large downloads

**Decision.** Maintain a separate catalog repository with reviewed product registrations.
A scheduled Actions job with manual rerun reconciles paginated [release history](https://docs.github.com/en/rest/releases/releases).
Only publish validated stable versions. Persist withdrawals independently of discovery.
Host the signed root and any digest-bound history pages on [Pages](https://docs.github.com/en/pages/getting-started-with-github-pages/github-pages-limits).
Keep full archives on Releases. Split oversized ZIP64 archives into ordered 1 GiB parts,
with digests for each part and the assembled archive. Reject excess asset counts before upload.

**Rationale.** GitHub requires [each asset below 2 GiB and at most 1,000 per release](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases).
Full multipart delivery preserves game support and simple rollback. The reconciler can
recover missed [workflow triggers](https://docs.github.com/en/actions/how-tos/write-workflows/choose-when-workflows-run/trigger-a-workflow).
Enable [immutable releases](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)
where available. Keep all eligible stable versions on the distribution repository by
default. A withdrawal blocks new installs even when its assets still exist.

**Alternatives considered.** Querying only the latest release loses version history.
Per-device repository polling scales with the number of products. Differential patching
adds another recovery path beyond v1 scope.

## 3. Publication and software trust

**Decision.** The product release owner signs a release descriptor binding identity,
version, target, parts and final archive hashes. The catalog maintainer controls registrations,
product verification keys and withdrawals. An isolated publishing job signs validated
snapshots with a separate catalog key. Use Ed25519 over exact bytes via
[ed25519-dalek strict verification](https://docs.rs/ed25519-dalek/latest/ed25519_dalek/struct.VerifyingKey.html#method.verify_strict)
and SHA-256 via RustCrypto. Only public verification keys ship. Enforce schema, sequence
and immutability checks in addition to signatures. Sign platform code before packaging
and check expected publisher identities. Use [Apple notarization](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)
and Windows Authenticode with [WinVerifyTrust](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust).
Keep build, catalog and launcher signing permissions separate. Never run downloaded code
in the signing job.

**Rationale.** A stable tag alone cannot authorize new executable bytes. A compromised
asset host cannot substitute an unsigned descriptor. Retain the highest verified catalog
sequence and withdrawals locally. This prevents regression to an older observed catalog,
but a new installation or an offline device cannot know about unseen withdrawals.

**Alternatives considered.** A checksum published beside an unsigned archive is replaceable
with it. One shared private key would let a single product publisher approve other products.
A full repository metadata framework remains an option if delegated trust requirements grow.

## 4. Transfer, extraction and native packaging

**Decision.** Stream through reqwest and Tokio, checkpoint completed bytes and strong
validators. Follow [HTTP Range and If-Range rules](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.1.5).
Use ZIP64 with stored or deflated entries. Verify before extraction. Validate every entry,
limit actual output and inspect the resulting platform bundle. Restrict relative symlinks
to verified internal macOS framework structures and create them last.

**Rationale.** [Enclosed paths](https://docs.rs/zip/latest/zip/read/struct.ZipFile.html#method.enclosed_name)
alone cannot prevent directory redirection or collisions. [Apple code signing](https://developer.apple.com/library/archive/technotes/tn2206/_index.html)
covers framework links and nested code. Signed packages must survive unpacking with
permissions and bundle layout intact.

**Alternatives considered.** Blind extraction risks writing outside staging. Rejecting
all framework links would exclude otherwise valid Mac applications. Downloading an
entire game into memory makes consumption depend on package size.

## 5. VST3 placement, permissions and running hosts

**Decision.** Use [Steinberg locations](https://steinbergmedia.github.io/vst3_dev_portal/pages/Technical%2BDocumentation/Locations%2BFormat/Plugin%2BLocations.html)
and validate [bundle layout](https://steinbergmedia.github.io/vst3_dev_portal/pages/Technical%2BDocumentation/Locations%2BFormat/Plugin%2BFormat.html).
Prefer a verified per-user root. For [Live on Windows](https://help.ableton.com/hc/en-us/articles/209071729-Using-VST-plug-ins-on-Windows),
support the system VST3 folder with a scoped elevated helper. Detect known hosts and scanners,
then check actual files before each change. Combine [NSWorkspace](https://developer.apple.com/documentation/appkit/nsworkspace/runningapplications)
and a native-controlled open-file check on Mac. Use Windows [Restart Manager](https://learn.microsoft.com/en-us/windows/win32/api/restartmanager/nf-restartmanager-rmgetlist)
on actual binaries. Defer whenever the result is uncertain.

**Rationale.** A host can load a plugin while the launcher is closed. Running process
names alone miss helpers, and a negative file probe cannot guarantee future inactivity.
Exercise loaded, scanning, inaccessible and newly opened files before relying on detection.
Only full runs in OpenStudio and Ableton Live establish the required update behavior.
The local REAPER evaluation supplies a separate basic smoke result.

**Alternatives considered.** Force-closing a host risks recordings. Running the launcher
as administrator expands privileges into the UI. Staging inside a scanned directory
can make a host load the wrong build.

## 6. Durable recovery across destinations

**Decision.** Use a single writer with rusqlite, foreign keys, local rollback journaling,
synchronous FULL and macOS fullfsync where supported. Keep a durable operation journal
with per-destination paths, expected inventories and phase. Prepare each replacement on
its destination volume. Retain the outgoing verified version until final verification
and database commit. When same-version repair is unavailable, an explicitly authorized
restore may use the independent good backup. Never rotate a damaged copy into its place. Defer deletion of superseded backups until commit.

**Rationale.** [SQLite transactions](https://www.sqlite.org/atomiccommit.html) protect
records. File replacements across a game volume and a VST3 directory require separate
recovery steps. Test interruption at every intent, move, flush and commit boundary.
Use [durability settings](https://www.sqlite.org/pragma.html#pragma_synchronous) with
platform file and directory flushes and test on actual target filesystems.

**Alternatives considered.** In-place overwrites risk mixed versions. One directory
rename cannot cover all selected components across different volumes.

## 7. Independent launcher updates

**Decision.** Enable Tauri 2 updater artifacts and a distinct static HTTPS feed with its
own public key. The launcher release owner signs the macOS app archive and Windows NSIS
installer for [Tauri Updater](https://v2.tauri.app/plugin/updater/). Check and apply from
Rust only after explicit user action. Persist transfers and finish or recover all mutations
before handing off to the installer.

**Rationale.** Windows installation may exit the launcher. Validate reopening with
existing preferences, backups, installed versions and pending work intact. Use compatible
database migrations and retain a pre-migration snapshot.

**Alternatives considered.** Updating the running launcher through a product operation
creates a dependency on the process being replaced. A dynamic update server adds an
unnecessary service for a single stable channel.
