# MG Launcher validation quickstart

The fixture build supports isolated installation, component management,
version changes, recovery, maintenance and local publisher and updater rehearsals. Use [development instructions](../../docs/development.md) for pinned tools,
supported commands and the current fixture scope. The remaining procedures describe
release acceptance. Run from the workspace root and record the revision and versions
before qualification. Native plugin and publication approvals are outstanding.

## Prepare

- Use the current Apple Silicon Mac for generic work and macOS testing. Include macOS
  14 coverage for the minimum target. Use Zeus for Windows-specific validation on
  Windows 11 x64. Check [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).
  Install Xcode tools on Mac, or MSVC C++ Build Tools, Windows SDK and WebView2 on Windows.
  Use Node 24 LTS, npm and stable Rust via rustup with the native target.
- Local planning inventory found Xcode, Node 26, npm 11, OpenStudio 0.1.09 and REAPER
  7.86 evaluation. Rust tools were absent from PATH. Check actual versions again.
  Windows and Ableton Live availability have not been verified.
- Use isolated test users and separate writable library and plugin destinations.
  Use unique pilot plugin IDs, disposable projects and a short, known audio clip.
  Do not scan over an existing personal installation or terminate a live session.
  Native qualification uses actual host discovery paths under [installation rules](contracts/installation.md).
- Check the [pilot register](../../docs/release/pilots.md) for the chosen profile.
  Public workflow activation and signed qualification require approved release inputs.

## Build profiles

| Profile | Permitted use | Evidence |
| --- | --- | --- |
| Fixture | Synthetic keys, temporary roots and controllable clock, network and interruption points. No system helper or real scan roots. | Automated behavior and negative tests |
| Native integration | Separate app ID, data directory, signed test helper and pinned integration feed. Only registered native pilot IDs, disposable test user and explicitly selected discoverable roots on isolated test devices. | Story-level host behavior and elevation |
| Release | Production verification, authorized pilots and approved feed. Exclude fixture keys, integration overrides, crash injection and automation. | Final qualification only |

For native integration run `npm run build:native-test` from the repository root after
T073. Install the resulting signed package in a disposable OS account. Verify the
profile indicator and selected path before installing a pilot. Use a disposable
machine image for shared system locations. Confirm a colliding personal copy is
refused and remove only test-owned files afterward. Run real DAW checks with this
profile or an approved release build, never by weakening fixture restrictions.

## Check the local environment

The following inventory commands work before project bootstrap. A missing command
identifies a prerequisite to install before building. Use the project toolchain pin
once it exists.

```sh
node --version
npm --version
rustc --version
cargo --version
rustup show active-toolchain
```

## Prepare and run the planned test build

After source and lockfiles exist, run these in the root shell.

```sh
npm ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml
npm run check
npm test
cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace
npm run test:integration
```

Expect type and lint checks, UI tests, Rust unit and contract tests, and an isolated
provider/recovery suite to complete with zero failures. Integration must use temporary
roots, a controllable clock and signed synthetic data. Include the three versions of
a small game, utility, and plugin with standalone, factory presets and docs, a second
unregistered source, negative cases and a generated multipart archive. Run the large
archive case with a compressed size above 2 GiB and enough temporary disk space.

For interactive rehearsal, keep the fixture service open in one terminal.

```sh
npm run fixtures:serve
```

In another terminal start the isolated development build.

```sh
npm run dev:fixtures
```

The service starts at version 1.0.0 and prints its local scenario controls. Use them to
publish versions 2 and 3, set offline mode, change range support, inject interruptions,
withdraw builds and reset between independent cases. The test build must show a test
profile indicator and never write to live locations. Validate real launches, signing,
host behavior and self-update under the applicable profiles above.

## Acceptance runs

Numbers in the second column reference the [specification](spec.md) story and scenario.
Record each numbered result separately. Repeat applicable checks on both platforms.

| Run | Story scenarios | Procedure and pass condition | Coverage |
| --- | --- | --- | --- |
| A | 1.1–1.4 | Start offline with no cache and retry online. Browse, search, combine filters and restart with favorites. Install the game and app with defaults in at most three actions each, then test a folder override and an incompatible target. Disconnect and launch from both library and OS. Closing MG Launcher leaves each running. | FR-001–FR-005, SC-001, SC-002 |
| B | 2.1–2.4 | Select only VST3 and presets. Confirm preview totals, location, host scope and consent. Close the launcher. Load offline, check factory presets, add then remove docs and verify no standalone install or version change. | FR-005–FR-007, SC-001, SC-002 |
| C | 2.5 | Run the local REAPER check below once on the pilot combination. | FR-007, SC-002 |
| D | 3.1–3.3, 3.5, 3.7 | Advance clock through startup, 24 hours and manual refresh. Check all three default Update buttons with zero artifact requests before approval. Opt in only the game, restart, pin then unpin the plugin and test busy deferral. Disable automation and repeat. Optional extras stay unchecked. Re-enable automatic updates before triggering destination and elevation changes. Confirm no unattended prompt or write, decline once without automatic requeue, then approve a fresh manual attempt. | FR-009–FR-011, SC-003 |
| E | 3.4, 3.6 | Upgrade 1 → 2 → 3. From separate copies of state 3, restore 2 offline and 1 online. Check one backup, correct inventory, host load, persistent pin and no automatic re-upgrade. Return offline from 2 to the retained 3 and confirm 2 becomes the backup. Repeat with withdrawn and missing targets. | FR-010, FR-013, SC-002, SC-003 |
| F | 4.1–4.4 | Queue two products. Pause, cancel and retry independently. Interrupt transfers and replacements as described below. With an obstruction, verify Recovery paused and unaffected launch. Clear it, retry and compare versions, hashes and reports on a second restart. | FR-008, FR-012, SC-004 |
| G | 5.1–5.3 | Damage and remove owned files, repair the same release, then confirm uninstall. Separately damage version 3, withdraw it and refresh before disconnecting. Interrupt an offline rescue from 2 before commit, confirm the damaged state and intact backup, then retry and verify the pinned 2. Repeat with an unavailable repair source. Separately reject an ineligible backup without changing any files. Compare personal file hashes throughout. | FR-013, FR-014, SC-004 |
| H | 6.1–6.3, 6.5 | Register one source. Reconcile its stable, draft, prerelease and invalid builds plus an unregistered release. Confirm only eligible stable releases appear on first successful refresh. Withdraw a queued version, rerun publication and verify it stays blocked while an installed copy runs. | FR-015, FR-016, SC-005, SC-007 |
| I | 6.4 | Offer corrupt and valid launcher upgrades in turn. Reject the first, then update a populated installation. Verify launcher version changes and all product versions, backups, favorites, pins, paths and queued work survive restart. | FR-017, SC-005 |
| J | 2.1, 3.3 | Ask a first-time user without coaching to identify selected components, the reason for a delayed update and the retry action. All three answers must match what is displayed. | FR-006, FR-011, SC-006 |

### Host checks

- **OpenStudio on macOS and Ableton Live on Windows** — Record the actual host, OS,
  plugin version and loaded path. Verify the host scans the selected location. Rescan
  if instructed. Check discovery and processing after install, update and each rollback.
  Request a change while the effect is loaded. The DAW stays open, playback continues
  and files remain untouched. Close the host voluntarily, retry, verify the new version
  and reopen the disposable project. Repeat with a locked file and uncertain probe.
- **REAPER evaluation on the local Mac only** — With MG Launcher closed, scan for the
  installed effect, insert it on a track, play the clip with an audible effect setting
  and toggle bypass. Record versions, discovery, load and expected wet/dry difference
  with no error or crash. Report basic compatibility only. No update or rollback run.

### Automated failure cases

- Call the command boundary from an unauthorized window and submit unknown fields,
  stale quotes, obsolete root handles and duplicate confirmations. Expect rejection
  without side effects or the original receipt for an identical replay.
- Exercise the inline root size boundary and first overflow page. Reject corrupted,
  missing, misbound and duplicate page entries. Verify the previous snapshot remains
  usable, withdrawals still apply, and a repaired page can be retried. Test the hard
  publication cap and the alert without dropping history. Present two VST3 components
  on one target and confirm host evidence cannot transfer across components or digests.
- Supply a provider that reports success for corrupted bytes. Verify the manager blocks
  archive access before extraction on a digest failure and blocks payload extraction on
  an inventory mismatch, including resumed downloads.
- Test stale, malformed and wrongly signed catalogs, altered descriptors, changed part
  and final hashes, incompatible binaries, unsafe links and paths, collisions, duplicate
  entries, expansion beyond declared size and unapproved commands. Assert zero live writes.
- Exercise rate limits, missing files, interrupted multipart downloads, changed ETags,
  valid 206 and fallback 200/416 responses. Verify resumed bytes or an explained restart.
- Interrupt process execution around every transition in [Crash boundaries](contracts/installation.md#crash-boundaries),
  including a multi-volume operation, a second component failure and interrupted helper
  acknowledgement. Repeat recovery. Check cancelled first install, failed permission,
  full disk, missing drive, pin or withdrawal while queued, late process start, removed
  dependency and personal files inside a managed folder. Never mark mixed versions ready.

### Profiling and usability

Run `npm run test:desktop-large` on a logged-in desktop with 10 GiB of
temporary space and port 1433 free. This isolated run drives the Tauri UI
through F and warm startup. Use `npm run test:journey` for the separate
command-level maintenance and recovery cases. Physical volume loss,
privileged recovery and release evidence remain separate checks.

With 100 products and 1,000 releases cached, stall the network and measure 20 warm
starts to usable local actions. Sort the measurements and compare the 19th result
with the advisory two-second budget. Record misses for follow-up. Missing measurements
block sign-off, while a measured timing miss alone does not. Record peak memory and throughput for one small
and one multipart transfer. Navigate the default installation by keyboard, check
focus restoration and verify that status changes remain understandable without color.

## Native release evidence

Build through protected platform signing workflows using `npm run tauri -- build` with
production configuration in T121 after T119 and T120. Generate two increasing signed versions with
the completed updater, then validate the feed against both platform artifacts. Record
both versions and digests. Rebuild both if the candidate changes and repeat affected
checks. Run I from the lower version. Test with an approved test feed and public
pilot assets using production verification. No credentials on client machines.
Confirm actual anonymous downloads and host discovery independently of fixtures.
For D and F, attach the clock and injected-failure results from the isolated suite
alongside real elapsed or manually triggered checks and safe interruptions on signed
builds. Never ship a test clock or crash switches. For H use the publisher's controlled
sources. Never stage intentionally corrupt software in the public production feed.

Store results under `artifacts/qualification/<revision>/<platform>/`. For each case
record ID, build and digest, environment and tools, product IDs/versions, signer roles,
retention, preconditions, expected and observed outcomes, evidence path, status and
unresolved failures. Keep only sanitized evidence. Mark unrun cases as missing.
Any missing or failing required case blocks release. Passing mock tests alone cannot
qualify platform behavior.
