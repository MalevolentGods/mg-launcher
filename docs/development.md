# Development builds

Use Node 24.23.0 from `.nvmrc` with bundled npm 11.21.3 and rustup with the
stable Rust 1.100.1 toolchain pinned in `rust-toolchain.toml`. Use the native
target and run commands from the workspace root. For the live game catalog, follow the [user guide](user-guide.md). The fixture workflows below use [test pilots](release/pilots.md).

| Machine | Prerequisites verified for setup |
| --- | --- |
| Apple Silicon macOS 27.2 | Apple Clang 21.0.0, Xcode macOS 27.3 SDK, aarch64-apple-darwin |
| Zeus Windows 11 x64 build 22631 | MSVC 19.52.37029, Windows SDK 10.0.22621.0, Edge WebView2 159 installed, x86_64-pc-windows-msvc |

Both machines compiled and ran a Rust 2024 probe. Node 24 and Rust were missing
from the original paths. For fresh setup install Xcode with command line tools
on Mac. If the CommandLineTools SDK is absent, select Xcode and set
`SDKROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk`.
On Windows install Visual Studio Desktop development with C++, a Windows SDK and
the WebView2 runtime. Use an x64 developer prompt. Install the matching Node
distribution and rustup, then run `rustup show active-toolchain` here to resolve
the pin. Confirm with `node -v`, `npm -v`, `rustc -Vv` and `cargo -V`.

This checkout has local tools. To use them in a Mac shell run

```sh
export CARGO_HOME="$PWD/.tools/cargo" RUSTUP_HOME="$PWD/.tools/rustup" npm_config_cache="$PWD/.tools/npm-cache" SDKROOT=/Applications/Xcode.app/Contents/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk MACOSX_DEPLOYMENT_TARGET=14.0
export PATH="$PWD/.tools/node-v24.23.0-darwin-arm64/bin:$CARGO_HOME/bin:$PATH"
```

The Zeus setup used a temporary project directory with its own Cargo, rustup
and Node directories. Neither setup changes the system PATH.

## Consolidated launcher

After the setup above, quit the installed launcher and run `npm run dev:launcher` to open the four-page shell with the live catalog. **This uses your existing preview library and real per-user plugin locations.** Startup reconciles pending plugin changes and refreshes the catalog. Previously enabled automatic plugin updates can run. The packaged launcher and this development command share a library lock. Use `npm run dev:fixtures` with the fixture service for disposable tests.

- Open a title to inspect a game or plugin. Keyboard navigation should focus Back and return to the selected title. Check Cancel before accepting an install, adoption or rollback.
- During an install, open Downloads. Both live layouts show progress, speed, estimated time, pause, resume, cancel and retry in Downloads. Two package transfers can run concurrently. Verification and replacement cannot be cancelled. After restart, interrupted transfers wait for explicit resume. A changed source, policy, installation or expired approval requires cancellation and fresh review. The current approval lifetime is 24 hours. Local restores have no transfer progress.

The first open of a Preview 7 library takes the existing lock and saves a verified private SQLite copy named `library.before-operations-<uuid>.sqlite` beside `library.sqlite`. The backup covers the database only. Keep the game and plugin files with their matching receipts. Migration leaves pending VST3 work for the normal plugin recovery handler. A crash before commit can leave an additional verified backup. A successful migration records its backup filename in `mg_schema`.

Run `cargo test --manifest-path src-tauri/Cargo.toml --locked -p mg-launcher --lib --features preview preview::storage` for the offline upgrade checks. The interruption test exits child processes before and after commit against disposable profiles.

The live queue uses schema version 4 and records private partial files beside the database. To check request deduplication, expiry, control guards and restart offline, run `cargo test --manifest-path src-tauri/Cargo.toml --locked -p mg-launcher --lib --features preview preview::jobs`. Add `-- --include-ignored` to this filtered command only when the matching published archives are available under `.tools/live/out` for games and `.tools/v4/out` for plugins, grouped by product ID and release tag. These tests read local files and use disposable installation paths. Test real GitHub range responses, a running plugin host and native Windows behavior separately before release.


### Local maintenance and updates

The queue keeps verified archives for the active and previous downloaded builds per product beside the database. Budget disk space for both in addition to the installed files and any VST3 backup. Older installations and adopted plugins have no saved download until an eligible install succeeds. Verify checks the installed inventory. Repair rechecks the saved package and restores missing files only. Changed files, unknown files and links stop repair. Back up personal files before resolving conflicts. Local game restore uses a signed receipt and saved package. VST3 restore swaps the authenticated backup and pins it. Both work after catalog withdrawal. Online rollback requires an eligible published build.

Play and Verify tolerate extra empty game folders. Uninstall and downloaded replacements identify the first unexpected folder before changing the installed version. Move that folder outside the installation and retry. If an earlier launcher already committed a change and left cleanup pending, reopening the library can finish cleanup. The launcher removes verified files and moves remaining empty folders to `recovered-<uuid>` beside `library.sqlite`. Changed or unknown files, links and directory identity mismatches still stop cleanup. VST3 Verify and Repair refresh the plugin status and available actions even when the operation fails.

Update all spans filters and requires approval of each listed stable update. Skipping a build excludes it from batch and automatic updates until allowed again. Review individual results in Downloads. The launcher checks both feeds at startup and every 24 hours while open. Each feed retries independently after a failure. The delay doubles from one minute to a maximum of six hours and respects longer server deadlines. A successful check resets the delay. Manual refresh remains available.

Game updates require manual approval by default. Enable automatic stable updates or pin the installed version on the game card or in Settings. Automatic updates compare the signed installation receipt with compatible stable releases in the current catalog, even if the installed version has left the catalog. The game card reports scheduling errors. Pinning cancels pending changes before replacement begins. Turning automatic updates off cancels queued automatic updates. Restoring a saved game or rolling back pins that version until you unpin it. This includes rollbacks resumed from older libraries.

The launcher checks for pending recovery before downloading an update package. Launcher activation pauses pending transfers and waits for verification and replacement. Resume paused jobs in Downloads after restart or a rejected activation. For an offline macOS updater rehearsal, set `MG_PREVIEW_PRIOR_ZIP` to the previous release ZIP, `MG_PREVIEW_PREVIOUS` to its version without the leading v and `MG_PREVIEW_RELEASE` to the staged target release directory. Run `cargo test --manifest-path src-tauri/Cargo.toml --locked -p mg-launcher --features preview --lib release_pair -- --ignored`. The test extracts into temporary storage and replaces only that copy. Without a prior ZIP it uses a placeholder executable. Neither mode launches the updated app.

- Settings shows the native version, independent feed status, plugin paths and the manual launcher check. Update offers persist across navigation. The native installer still requires a packaged release.
- `npm test` uses mocked desktop calls. `npm run build` builds the distributed UI in `dist`. Only `npm run build:fixture-ui` and the fixture dev command select the isolated entry, with output in `artifacts/fixture-ui`. No runtime provider switch exists.
- Run `npm run audit:features` to verify rejected Cargo combinations. Run `npm run audit:launcher` immediately after packaging, before any other Cargo build can overwrite the release executable. This checks the bundled Mac executable or Windows installer input and the live renderer.
- On Apple Silicon, place the verified Preview 7 ZIP in `artifacts/v0.1.0-preview.7/` and run `bash tests/fixtures/upgrade-macos.sh`. It builds local versions 0.2.0 and 0.2.1 using the Preview 7 bundle layout and signs the test packages with a temporary key. A mock updater replaces the executable twice in temporary storage and checks library preferences. This exercises local replacement only. The separate release-pair test verifies the production feed and signatures.

## Locked checks

The Mac job runs these commands. The Windows build job uses the same pins,
`npm ci`, `npm run build` and the Cargo build line. Run the Windows steps on
Zeus for Windows 11 evidence. A hosted Windows Server build alone cannot verify
desktop behavior. The development shell embeds the frontend with
`custom-protocol`. These builds use no signing keys and publish nothing.

```sh
rustup show active-toolchain
npm ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml
npm run check
npm test
npm run test:integration
npm run test:journey
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --all --check
cargo build --locked --manifest-path src-tauri/Cargo.toml --workspace --features custom-protocol
cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace
```

## Isolated rehearsal

Run `npm run fixtures:serve` in one terminal, then `npm run dev:fixtures` in
another with the same pinned tools. The first command prepares local pilot
packages before starting the service. Only the disposable Library and Alternate
folders in the test profile can be selected. The service accepts scenario
commands on its terminal. Stop it before running the automated journey, which
uses the same port. Run `npm run fixtures:build` before a standalone
`npm run test:journey`. The integration suite also builds the pilots.

The default shell has no production feed or trust roots. Only the debug fixture
build enables development commands. Never distribute this profile. The
development journey uses fresh profiles for every run. Interactive restarts
reuse the profile referenced by `artifacts/fixtures/session-<manifest digest>`.

Run `npm run build:fixtures` for a desktop debug build under `artifacts/desktop/`.
It uses the client assets from this checkout and the manifest under
`artifacts/fixtures/`. Run `npm run fixtures:serve` to create missing packages
and keep the loopback service open. Rebuilding the fixture packages with different
bytes selects a fresh private profile and preserves earlier profiles.
The Mac bundle is ad hoc signed. The Windows test executable is unsigned.
These binaries rely on local development files and are unsuitable for distribution.

Gain uses an adaptation of the MIT-licensed vst3-rs 0.3.0 example in the separate
`tests/fixtures/gain/` crate. The three builds have one reserved fixture processor
class. Their factory preset JSON files are test data. The standalone sample probe
runs independently. No host installation, protected helper or tested-host claim
is enabled. The ownership ledger exercises simulated principals under a temporary
root. A failed first install can release its slot only after simulated
absence. A failed update must match the prior inventory digest. Confirmed
removal retires historical nonces and generations before a different fixture
principal can claim the slot. These checks use the test ledger directly.
Native protected ownership and signed helper testing remain open.

## Extended fixture checks

The fixture shell now installs Gain into simulated Plugins and Content
subfolders inside Library or Alternate. It rejects system scope. See the
[fixture guide](fixture-guide.md) for the interactive actions. A personal
preset in the automated journey must survive edits and uninstall. Keep
this test data separate from real projects.

Run these from the checkout after preparing the toolchain. The journey
starts its own loopback service on port 1432. Stop the interactive service
first. The file streaming check needs 6 GiB of scratch space. The separate
desktop exercise below needs 10 GiB.

```sh
npm run fixtures:build
npm run test:publisher
npm run test:journey
npm run test:profile
npm run test:large
```

The interactive service also accepts `slow` to delay asset chunks. Use
`1`, `2`, `3` in order, refresh after each change and toggle `offline`
for local rollback. The replay floor persists across restarts. Resetting
the server to an earlier catalog cannot reset a client's accepted sequence.
The automated journey creates a fresh profile for each independent branch.

The test runner drives the actual Rust command handlers in separate processes.
Its simulated scanner and approval flags live only in disposable profiles.
The desktop queue streams signed parts into private files under
`library.payloads` beside the profile database. SQLite stores checkpoint
and ownership records. Resume checks the saved prefix, the signed part
hashes and HTTP validators. Verification of the entire archive and its
inventory precedes replacement. Existing complete archives migrate to
files. Older incomplete transfers need a fresh download on resume.
The signed size, inventory, free-space and extraction limits still apply.

## Large desktop transfers

Stop other copies of the test runner. Use an interactive desktop with
10 GiB free in temporary storage, the pinned build tools and loopback
port 1433 available. Run `npm run test:desktop-large`. It prepares the
portable fixtures, builds a debug-only Tauri test binary, starts its own
local service and exercises rendered controls. On Windows the test
WebView runs hidden in the signed-in desktop session. The ordinary fixture
service on port 1432 does not serve the multi-gigabyte test file.

The runner installs a small Score package and a generated ZIP64 package
larger than 2 GiB. It overlaps a Utility transfer, checks cancellation,
pause and process restart, corrupts the last part, retries and verifies
the retained archive and installation after reopening. It removes its
temporary profiles on completion. The final 20 launches measure cached
navigation with a stalled catalog. Use
`npm run test:desktop-large -- --warm-only` to repeat just that portion.
`npm run test:large` separately exercises file-based streaming and
inventory checks with 6 GiB of temporary space.

Run `npm run test:network` with the same desktop prerequisites for the
extended loopback case. During part two of the three-part Score download,
the server sends 12 MiB in uneven bursts and drops the connection.
It returns 503 on two attempts at least a minute apart, then 429 with a
five-second Retry-After. The runner checks that an early Retry makes no
request, the saved prefix and operation survive restarts, and no partial
installation appears. It checks the exact HTTP ranges and attempt history,
rejects a corrupt final part, and verifies the full archive and reopened
installation. Look for `Verified live inventory after restart` and exit
status zero. This standalone test omits the warm startup benchmark.

The launcher rehearsal verifies two signed text payloads, then changes a
profile-local version record. No system installer runs.

### Reading memory measurements

The desktop exercise reports launcher memory in bytes. Windows reads
the operating system's peak working set at the end of each test phase.
macOS samples resident memory every 200 ms. Take the maximum across the
transfer phases because each restart creates a new process. The measurements
exclude the fixture service and child webviews. Warm startup is separate.

On Zeus, the 2,149,081,282-byte fixture peaked at 42,876,928 bytes
(40.9 MiB) with Utility downloading concurrently. The 1,593,027-byte
fixture peaked at 36,298,752 bytes (34.6 MiB). These are development
measurements for the instrumented build based on `714f512`. See the
local report in `artifacts/story/profile.md` for individual phases.

## Recovery and update checks

Run `node --test tests/integration/busy.test.ts tests/integration/crash.test.ts`
to check simulated busy states, interrupted ownership changes and helper
receipts. The crash test starts fresh child processes and exits each one at a
different journal boundary. Exit code 86 is expected only from those children.
Their parent reopens the databases and verifies the files. Both roots are
temporary directories on one volume. Another test denies permission at
preflight, before each of four moves and before commit. Recovery must
preserve both sets while denied and restore the previous files when allowed.
No system helper is registered.

The Gain uninstall journey creates a competing bundle in Alternate after
the original has moved to recovery. The test restarts the launcher, checks
that reversal is still blocked, then moves the competing bundle out of the
simulated scan folder. Retry must restore the original bundle digest before
a second retry completes removal. The personal preset, favorite and automatic
update preference survive. The pin clears only when removal commits.

`npm run test:journey` also simulates a scanner appearing during a move,
runs Utility while Score is recovering, and verifies a populated library
across a simulated launcher update. A Tauri test runtime calls the real
updater plugin against the fixed loopback feed. Apply rechecks consent and
idle workers after download and flushes SQLite before committing the
version and signed text package together. Corrupted downloads and an
abrupt child process exit between writes must leave both unchanged.
The child flushes dirty pages before exiting with code 86 so the parent
checks SQLite recovery without relying on normal cleanup.
The fixture compares the library snapshot and file hashes before application
and after restart. See the [qualification review](release/qualification.md)
for the remaining platform checks.

## Distribution and release boundaries

Run `npm run test:distribution` for the [local publication rehearsal](release/runbook.md).
Run `npm run audit:fixtures` with the fixture service stopped. It builds
the debug fixture app, the release-profile development shell and disabled
helper. It checks private storage, capability scope, key separation and
known test strings in the binaries and frontend. The audit expects ad hoc Mac signatures
and unsigned Windows development binaries. The report in `artifacts/story/release-boundary-<platform>.json`
identifies the binaries by SHA-256. A string scan cannot establish provenance.
Production signatures, Windows account permissions, elevated helper identity
and installer contents still require qualification.

## Repeatable fixture regression

Run from the repository root on both Apple Silicon Mac and Windows x64.
Use the pinned tools above with npm dependencies installed and the locked
Rust dependencies cached. The runner puts npm and Cargo in offline mode.
Leave ports 1432 and 1433 free and allow at least 10 GiB free in the temp
volume for the desktop harness, plus room for builds. Use a signed-in
desktop session for the full run or the desktop portion. On Windows use
an ordinary x64 developer prompt in that session.

```sh
npm run test:regression
```

For separate jobs on the same checkout run these in order.

```sh
npm run test:regression -- core
npm run test:regression -- desktop
```

- **Core** runs type and lint checks, renderer keyboard journeys, integration
  and Rust workspace tests, synthetic publication, stress, lifecycle and
  offline cache tests, then the development build audit and local packaging.
  The packaging check compares the executable with its audit digest, creates
  a fixture ZIP, checks its exact contents, extracts to a temporary directory
  and verifies every file. It also verifies the unpacked ad hoc Mac signature.
  Windows fixtures remain unsigned. No installer or public release is created.
- **Stress** can also run alone with `npm run test:stress`. Three fresh profiles
  each run four processes. Install three products, interrupt a version 2
  transfer, reopen and retry the same operation, then update to version 3.
  Check two overlapping downloads, verified versions, rollback copies and a
  personal file. The test temporarily renames its own library and simulates
  available space at the quoted peak and one byte below it in a test build.
- **Soak** runs 24 cycles in one Rust test process and one private profile.
  Run it alone with `npm run test:soak`. Each cycle installs Utility 2,
  selects the published version 1, unpins and updates, restores the local
  backup, verifies it and uninstalls. The runner checks the original
  Library tree, favorite setting, personal file, payload directory,
  retained generations, ownership and completed operation count. It reopens
  the database before deleting the temporary profile. The test process
  needs permission to read its own memory via ps or PowerShell.
  Use `npm run test:soak:long` separately for 120 cycles (600 operations).
  Both lengths save samples after cycle one and every fourth cycle to
  `artifacts/regression/<platform>/soak-<cycles>.json` on success. Check
  the completion timestamp. Resident bytes cover the Rust test process.
  Logical profile bytes include the database, journal sidecars and retained
  operation history. Peak disk bytes are sampled after update and uninstall.
  These observations do not establish a memory or disk ceiling.
- **Desktop** runs the two-size review below, checks control names, current
  navigation, focus restoration, IDs and capture dimensions, then searches
  a 100-product Library and times two sets of 20 warm launches with a stalled
  service. Compare each p95 with the two-second planning target. The separate multi-gigabyte transfer run is described above.

Find `full.json` or both `core.json` and `desktop.json` under
`artifacts/regression/darwin/` or `artifacts/regression/win32/`. Each run
replaces its previous report and stage logs. Check the start time, mode and
top-level `passed`. A failure stops the run. Inspect the named local log,
correct the issue and rerun that mode. Logs can include local paths.
The `running` directory prevents overlapping suites. After a forced exit,
remove only that empty directory once all fixture processes have stopped.

The automation drives synthetic controls and disposable libraries. Keep
human first-use and assistive technology checks separate. Native plugin
installation, host loading, elevated actions, production signing and live
publication remain outside this suite.

### Storage and reinstall checks

Run `cargo test --manifest-path src-tauri/Cargo.toml --locked -p manager --test storage --test streaming`
for a temporary SQLite page limit, a rejected checkpoint after a write,
a replaced payload directory and a simulated interruption between
unlink and metadata cleanup. The Mac test makes only the temporary
payload folder read-only and restores its original permissions.
No real volume needs to be filled or disconnected.

The maintenance phase of `npm run test:journey` installs each fixture,
repairs a missing executable, uninstalls it twice with a reinstall in
between, and checks personal files, preferences, ownership and cached
archives. Gain can reuse a retained preset folder only when the last
completed uninstall recorded the same factory paths in that root.
An occupied factory path, an unexpected inventory or an old uninstall
confirmation must stop the change. The test moves its own conflicting
file aside in the disposable profile before retrying.

### Measuring startup

The desktop regression report includes `startupMs` with p50 and p95 for
each of 20 cached launches. The timing starts inside the desktop test
binary. The phases cover framework setup, fixture profile opening, window
creation, time until the first snapshot request acquires its lock, catalog
read, item listing, product description and the remaining time to the
product-details signal. This last interval includes serialization, IPC,
rendering and driver polling at 40 ms. The separate `desktopP95ms` still
starts in the parent before spawn. Compare distributions directly. Adding
stage percentiles does not give the end-to-end percentile.

Use `npm run test:desktop-large -- --warm-only` for a standalone sample.
The debug-only `MGSTART` lines contain elapsed microseconds from the
launcher's monotonic clock. Keep the raw log for diagnosing slow launches.
The seed launch searches the 100-product Library. The measured launches
use a stalled local catalog server and wait for usable cached details.
Time to launch an installed executable and transfer throughput are separate
measurements.

Run `npm run test:populated` for the second sample. The test uses the desktop
to install Score, Utility and Gain, updates all three, pins Score and
adds 97 catalog-only products. There are 976 releases in total. Each
launch is timed through the availability of Play, Launch and Manage in
Library. The pin and 100 rows must be visible. After timing, all three
backups and six completed history entries must be present. The runner
checks that the stalled service received one refresh per measured launch.
This sample uses a different interaction from the 1,000-release details
test. Do not interpret their difference as the cost of installation alone.

### Accessibility checks

The renderer tests exercise Tab, Shift+Tab, Space and Enter, accessible
progress names, atomic status announcements and descriptions linked to
recovery controls. After the regular gallery captures, both WebViews
remove the screenshot overrides, apply reduced-motion and high-contrast
rules, and verify dialog animation and button transitions are disabled.
They enlarge preview text to 125 percent and check the dialog name,
initial focus, outline, overflow, focus after cancellation and history
status semantics. The renderer also checks keyboard focus after removal. The test uses the actual CSS rules in the test window.
It never changes OS settings. VoiceOver, Narrator, real forced-colors
rendering and participant comprehension still need hands-on review.

### Paired dashboard

Collect the full reports, their logs and the history folders from
`artifacts/regression/<platform>/`, plus the matching captures from
`artifacts/review/<platform>/`, on one machine. Keep local paths in logs
private. Each full run saves a timestamped summary, including failed runs.
The dashboard compares up to ten recent runs per platform. A failed or
missing full report produces a nonzero status and a diagnostic page.
Use the full mode on both machines for this page.

```sh
npm run regression:dashboard
npm run regression:dashboard -- before-change
```

Open `artifacts/dashboard/index.html` locally. Pass a baseline name to
generate pixel comparisons and expandable before/after pairs. See below
for baseline creation. The dashboard distinguishes new measurements
from zeros. On the reliability panel, memory is sampled after cycles
1, 4, 8, 12, 16, 20 and 24 in the command test process. Disk totals are
logical file lengths in the entire profile, sampled after update and
uninstall. They include retained operation history. Neither series is
a continuous peak measurement or a proof of leak freedom.

### On-demand Mac and Zeus checks

Run targeted checks as features and fixes land. For a full paired run,
invoke `bash tests/fixtures/overnight.sh` on demand in this provisioned
Mac checkout. Keep both machines awake and signed in, the Mac
developer tools selected, and the Zeus SSH alias available without a prompt.
The runner needs the existing pinned toolchains, dependencies and offline
caches on both systems and the local `paired-reference` baseline.

The script checks for busy fixture sessions and overlays the selected
tracked working files on the dedicated Zeus checkout under
`%TEMP%\mg-shell-01a29146`. It does not provision dependencies or prune
deleted source files. Refresh the disposable checkout after file removals
or dependency changes. Windows runs the suite in a temporary, limited
interactive task. Both platforms run all 14 stages. The runner accepts a
pair only when both complete successfully with the same new ID.

Check `artifacts/overnight/<pair-id>/` for logs, Windows evidence and the
saved comparison. The dashboard above shows the latest comparison.
After a failure, check the pair ID and logs before using any previous
dashboard. A changed image needs review and never replaces the reference
automatically. If a lock remains after an interruption, verify that the
corresponding suite has stopped before clearing that lock.

### Comparing two runs

Collect `artifacts/regression/<platform>/full.json`, the matching
`full-warm.log` and `artifacts/review/<platform>/` on one machine for each
of `darwin` and `win32`. Keep the same display settings and compare the same
machines. Use a unique baseline name before rerunning tests, since the
gallery and logs are replaced in place.

```sh
npm run regression:baseline -- before-change
# Run npm run test:regression on both machines and collect both sets again.
npm run regression:compare -- before-change
```

Append `--split` to the command reading a split run if using `core.json`,
`desktop.json` and `desktop-warm.log` instead. The local baseline named
`ffb6a46` was saved this way. The baseline command refuses to overwrite an
existing directory. Keep the baseline and comparison outputs under
`artifacts/` local. The comparison reads successful stage results, checks
that prior stages remain present and matches durations by stage name. A failed run should be
investigated through its stage log before comparing.

Read `artifacts/comparisons/<name>/comparison.md` for metric changes
and before/after image links. The JSON alongside includes per-stage
timings and counts for every capture. The after links point to the latest
gallery. Save a new baseline before replacing captures you want to keep.
The decoder compares all RGBA pixels and separately counts pixels with
any channel difference greater than 12. This helps distinguish subtle
rasterization changes from larger differences. Animated progress, elapsed
time and transfer rates may vary. Review differences before promoting a
new baseline. Timing and pixel deltas are observations without pass limits.

Warm peak bytes are the largest observed launcher process memory reading
over 20 warm launches, excluding the seed. The Mac samples RSS every
200 ms. Windows records peak working set. These readings exclude separate
WebView processes and do not measure the multi-gigabyte transfer run.

### Recovery and facilitator checks

The manager foundation test exits child processes at 13 boundaries.
At six later boundaries it reopens the journal with a detached first
root, a foreign replacement, and a permission refusal before finishing
recovery twice. This uses directory renames on one filesystem. Physical
volume removal and privileged helper checks remain separate. The lifecycle
journey tests a second blocked restart, stale uninstall retry after reinstall
and a backup altered between rollback preview and confirmation. It sets
an 8 MiB Rust worker stack for the debug test processes.

For supervised Gain smoke tests follow the [facilitator guide](release/usability-fixtures.md).
The interactive command `npm run test:usability` needs a signed-in desktop
and a participant. Automated runs test the facilitator controls separately
and never create a human acceptance record.

### Verifying screenshot stability

Run `npm run test:review:repeat` on each signed-in reference desktop
with ports 1432 and 1433 free. This runs the actual two-size WebView
journey twice. It compares decoded RGBA pixels at the same size on the
same machine, without masks or tolerance. Inspect `first/`, `second/` and
`results.json` in `artifacts/repeat/<platform>/`. A single changed pixel
fails the repeat test. Check the start time and the top-level passed flag.
An interrupted run leaves the flag false.

Only the scripted review suppresses pointer hover and CSS transitions,
uses a fixed last-check timestamp and displays a fixture rate of 64 KiB/s.
The local server stops sending at 256 KiB until the review pauses the
transfer. The screen still uses the actual byte count and renders the
remaining time from the fixture rate. The review checks the rendered
fill against 256 KiB divided by the platform-specific Score archive size.
If the bar colors or shape change, review the pixel detector in
`src-tauri/crates/catalog/examples/review_progress.rs`. The damaged-file capture waits for both
Repair and the missing-file result, then focuses Repair and checks that
the page reached the bottom. On Mac the driver temporarily blurs
a focused page button during the snapshot, then restores focus without
scrolling. Dialog focus and outline checks remain active. These captures do not test live speed,
pointer interactions or transitions. Use the interactive fixture for
those checks. Compare across runs with the same locale, time zone,
window scaling, fonts and WebView version.

## Desktop review and readiness

Run `npm run test:review` from a logged-in desktop with the other fixture
services stopped. The test uses loopback ports 1432 and 1433, launches two
disposable profiles and captures only the test WebView. Windows requires
the signed-in interactive session for WebView2. Ordinary SSH sessions can
fail with an invalid window handle. Images stay under
`artifacts/review/<platform>/`. Run `node tests/fixtures/gallery.ts` after
collecting both platform folders to rebuild `artifacts/review/index.html`.
Each platform contributes 26 states at two sizes. The driver changes only
loopback responses and files inside each disposable profile. It corrupts one response,
retries with the original bytes, interrupts an update after the outgoing move,
then clears the simulated scanner and verifies rollback guidance. It opens download
history, checks that the offline Library still offers local actions, reconnects
and confirms three independent product updates. The success banner requires
matching completed operation IDs and healthy installations at the quoted
versions. A second batch delivers a corrupt Utility archive. The walkthrough
requires two verified results, retries Utility from Downloads and checks 3.0.0.
It then pins and unpins Score, cancels the local restore and uninstall previews,
moves the fixture executable aside within the temporary profile, runs Verify,
confirms repair and checks the managed inventory again.

Update all covers eligible products across the library, including those hidden
by filters. It skips pins, pending approvals, active operations and products
with health or availability problems. Each product has a separate quote and
request ID. Cancelling the preview starts nothing. The manager revalidates
each confirmation, and one failure does not reverse other successful updates.

In the interactive fixture build, Open folder uses the registered default
library or resolves installed Gain component
IDs under Library or Alternate. It opens the containing directory for bundles
and the content folder for presets and documentation. Automated builds verify
the directory without starting Finder or Explorer. The
[review](release/fixture-review.md) describes the checks and limitations.

Run `npm run readiness` to rebuild `artifacts/story/readiness.md` and
`artifacts/story/readiness.json`. Use `npm run readiness -- --check` to exit
with code 1 when blockers remain. The report reads the task list, pilot
register and qualification decision. It checks that the qualification
tables cover each scenario, functional requirement and success criterion
in the specification once, with nonempty cells. It inventories expected evidence,
rejects missing or duplicate task IDs and flags uncommitted changes. The
current plan has 131 tasks. Reconcile the expected ID range when revising it.
Approval rows require an explicit Approved status and separate supporting
records. The best automatic outcome is REVIEW REQUIRED. File presence
does not verify signatures, identity, revision agreement or test outcomes.

## Publishing standalone applications

Register the product in the separate mg-catalog repository in `games.json` with
`"category": "application"`. Supply the usual portable product fields
(`repo`, `number`, `name`, `exe`, `genre` and `description`). Use a short
descriptor such as "Audio editor" for `genre`. Omit `connect`. Package and sign
the portable macOS app or Windows executable directory using the same release
workflow as games. Keep user documents outside the managed installation.

The publisher includes the category in the signed `preview.json` games array.
Games and applications share product IDs, so choose a unique, stable ID across
both categories. Internally both use the `games:` prefix for receipts, queue
operations and preferences. The launcher treats missing categories as `game`.
Older launchers display applications as games. Plugins use their own feed.
