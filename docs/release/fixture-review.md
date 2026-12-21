# Desktop and security review

Reviewed the isolated development workspace based on `0ea04c6`. Release remains blocked.
The runs used an Apple Silicon Mac and Windows 11 x64 on Zeus. Both used synthetic
identities and disposable folders. No system helper, real host, production signer,
installer or publishing workflow ran.

## Desktop observations

The [local gallery](../../artifacts/review/index.html) contains 26 views at
800 × 560 and 1152 × 768 for each platform. WebKit captured the Mac window
contents. WebView2 captured the hidden test window in the signed-in Windows
session. The comparison covers the rendered client area. It does not measure
window decorations, screen-reader use, high-contrast modes or continuous resizing.

| Area | Initial observation | Result after changes |
| --- | --- | --- |
| Discover and Library | Navigation and filters fit the minimum width. More products require vertical scrolling. | Both additional tiles fit at minimum size. Library rows show status and actions for installed, updatable and offline products. |
| Library updates | Updating replaced the primary launch action. | Play and Launch remain available beside version and size badges. The consolidated preview covers all three fixture products. The walkthrough cancels once, then confirms after reconnecting. |
| Settings | The launcher check was below the fold. | Launcher updates follow Catalog. Plugin folders expand on demand, and product update preferences live in product details. |
| Batch completion | A submitted request did not establish that installation succeeded. | Each result uses the completed operation, product, version and health. The next batch fails only Utility verification and links to Downloads for retry. |
| Maintenance | Product identity scrolled out of view. | The navigation and product name stay visible during pinning, file checks and repair. Repair restores a missing fixture executable and passes a second inventory check. The restore and uninstall dialogs are cancelled. |
| Gain components | Temporary prefixes repeated on every row and exposed profile paths. The Windows byte counts wrapped. | The profile root and component path stay visible. Byte counts fit on one line. |
| Installation | Focus on Cancel scrolled the heading out of view on Mac. Windows showed the low-level path prefix and cramped controls. | The title, selected components, space, destination, permission and buttons fit at both sizes. Cancel has a visible initial outline and restores focus to Install. |
| Updates | The offer lacked its release notes. | Settings shows the installed version, notes and offered version. Two explicit checks per platform downloaded no packages. |
| Downloads | A paused transfer needs clear recovery controls. | Active Score shows transfer size, rate and estimate. Pausing preserves progress. Utility fails verification and then installs on retry. |
| Recovery | The interrupted update showed a generic error after rollback. | The restored version appears only when the original installation is still ready. Dismiss moves the result into collapsed history without a stale retry prompt. |
| Locations | Component paths required manual navigation. | The walkthrough resolves the default library and an installed component by ID. Automated runs suppress external file manager launches. |

The renderer suite covers keyboard interaction and recovery guidance. The
automated walkthrough cannot substitute for the three uncoached answers from
each first-time participant in T128.

## Fixture regression baseline

The working tree based on `f359b5f` passed both portions of the
[regression suite](../development.md#repeatable-fixture-regression) on
Apple Silicon and Zeus. Run `npm run test:regression -- core` followed by
`npm run test:regression -- desktop` to repeat these measurements.

| Measurement | Mac | Windows |
| --- | ---: | ---: |
| Stages passed | 12/12 | 12/12 |
| Verified product operations in three stress cycles | 27 | 27 |
| Peak simultaneous transfers | 2 | 2 |
| Offline cache and card serialization p95 | 38 ms | 63 ms |
| Warm launch to cached product details p95 | 499 ms | 677 ms |
| WebView captures checked | 52 | 52 |

Both timings use 20 samples with 100 products and 1,000 releases. The
desktop measurement includes the app process starting and opening details
while refresh stalls. It does not measure launching an installed product.
The desktop driver also checked the last product by search, focus on the
search field after clearing filters and focus on the Gain tile after Back.
Renderer tests used Tab, Space and Enter to repeat the Library path.

The release rehearsal verified eight eligible synthetic releases, then
checked the local fixture launcher ZIP against the audited build. Neither
archive qualifies as a signed updater candidate. The separate 2 GiB
transfer test is outside these measurements.

## Recovery and comparison follow-up

The working tree based on `ffb6a46` passed `npm run test:regression` on
both platforms, including 23 renderer and 22 integration tests per machine.
The repeat recovery tests covered detached and replaced roots, denied
permission after reconnection and restart during a blocked uninstall.
They also verified that retrying a previous uninstall left the reinstalled
product healthy, and that altering a backup after preview prevented restore.
These tests used temporary directories and synthetic host activity.

| Metric | Mac | Windows |
| --- | ---: | ---: |
| Stages passed | 12/12 | 12/12 |
| Cache p95 | 37 ms | 61 ms |
| Warm launch p95 | 662 ms | 1,165 ms |
| Two subsequent warm p95 measurements | 621, 696 ms | 767, 739 ms |
| Warm peak process memory | 152.8 MiB | 44.0 MiB |
| Changed captures / total | 21/52 | 8/52 |

Each warm measurement used 20 launches. Both repeat sets used the same
test binary as their platform's full run. All p95 values were above the
prior baseline and within the two-second advisory target. The Windows
increase narrowed considerably on repeat. The cause is undetermined.
Mac RSS was sampled and Windows used peak working set. These figures
cover launcher startup only.

The [local comparison](../../artifacts/comparisons/ffb6a46/comparison.md)
links the captures. Spot checks showed a different hover highlight in
Library, a scroll and focus difference on the Mac repair path and changed
Windows transfer progress. Review capture variability before adopting a
pixel threshold. The [first-use protocol](usability-fixtures.md) is ready.
Uncoached participant evidence remains outstanding on both platforms.

## Capture stability and startup investigation

The working tree based on `e6e4769` added
[`npm run test:review:repeat`](../development.md#verifying-screenshot-stability).
The earlier 29 differences were between revisions. This check compares
two successive runs at one revision on one machine. It decodes all 52 PNGs
per run, including both sizes, and compares every pixel. The first Mac
pair differed only in the focus rings on the small pinned and damaged
screens. Neutral Mac page captures resolved both differences. An additional
Mac regression run showed that Repair could become available before the
verification text added a line to the page, shifting the damaged and repair
screens. The review now waits for the missing-file result as well as the
button before scrolling. Both 52-image pairs matched with zero changed pixels. Keep
the scripted review separate from live pointer, rate and accessibility
tests. The synthetic rate, timestamp and hover handling are described in
the [capture procedure](../development.md#verifying-screenshot-stability).

For startup, the first sample used the original product description path
with timing instrumentation. The next two used the shorter path. Each
sample launched the debug desktop 20 times with a stalled loopback catalog,
100 uninstalled fixture products and 1,000 releases. The third sample
also included the Mac-only review driver adjustment, inactive during
timing. The per-stage statistics and sorted wall times are available
locally for [Mac](../../artifacts/regression/darwin/startup-investigation.json)
and [Windows](../../artifacts/regression/win32/startup-investigation.json).

| Machine and sample | Window creation p50 | Catalog read p50 | Product descriptions p50 | Spawn to details p95 |
| --- | ---: | ---: | ---: | ---: |
| Mac before | 86.4 ms | 113.0 ms | 11.7 ms | 675 ms |
| Mac after | 208.6 ms | 114.0 ms | 3.4 ms | 689 ms |
| Mac repeat | 185.9 ms | 114.1 ms | 3.3 ms | 743 ms |
| Zeus before | 251.1 ms | 148.3 ms | 69.0 ms | 657 ms |
| Zeus after | 268.0 ms | 195.4 ms | 18.0 ms | 754 ms |
| Zeus repeat | 252.1 ms | 153.7 ms | 13.2 ms | 606 ms |

Uninstalled games and apps no longer look up an unused backup, resolve
the default destination or scan releases for plugin parts when generating
descriptions. Installed-product checks, plugin previews and destination
checks on confirmation still run. The description stage improved on both
machines. The total launch measurements remain variable. Window creation
was particularly variable on Mac. Zeus showed a slower catalog read and
a longer interval from description to the details signal in the first
follow-up. That interval includes the test driver's polling delay.

All six p95 measurements met the two-second advisory target. A separate
full Mac suite passed all 12 stages with a 613 ms launch p95 and 3.4 ms
median product description time. The window creation median in that run
was 82.7 ms, close to the first measurement. This sample
does not establish a consistent end-to-end improvement or isolate the cause
of WebView startup variance. Before changing window behavior, repeat with
controlled foreground state and separate first-window and subsequent
launch samples. These traces do not cover installed libraries or signed
builds.

## Populated Library and reliability follow-up

Both full runs from the working tree based on `e9264a1` passed all 14
stages. The [paired dashboard](../../artifacts/dashboard/index.html)
uses the previous full reports for performance history and the stabilized
second captures from the repeat tests for pixel comparisons. The baseline
has no populated or soak measurements. Each platform supplied 52 matching
captures. Disabling entry animations in the capture driver resolved four
intermediate dialog frames seen during development.

| Measurement | Apple Silicon | Zeus x64 |
| --- | ---: | ---: |
| Uninstalled catalog details p95 | 658 ms | 599 ms |
| Populated Library actions p95 | 609 ms | 599 ms |
| Populated launcher memory | 152.9 MiB | 44.0 MiB |
| Reliability cycles | 24 | 24 |
| Worker memory after cycle 1 | 27.9 MiB | 18.5 MiB |
| Worker memory after cycle 24 | 28.6 MiB | 19.1 MiB |
| Profile disk high sample | 1.69 MiB | 5.08 MiB |
| Profile disk after final removal | 564 KiB | 540 KiB |

The populated case used 97 catalog entries plus three real fixture
installations. Each of 20 measured launches reached the three local
actions with the service stalled. The driver also checked the Score pin,
three backups and six completed history entries. The uninstalled case
times a different interaction. Both were within the advisory target.

The command worker completed 120 operations per platform with no remaining
managed payloads, ownership claims or changed personal files. Database
history remained until the profile was deleted. Sampling boundaries and
the accessibility simulation are documented in the
[run guide](../development.md#repeatable-fixture-regression).
The automated checks provide no VoiceOver or Narrator listening evidence
and do not satisfy the first-time participant requirement.

## Extended fixture checks

The separate 120-cycle run completed 600 operations on each platform.
All 31 post-uninstall samples on each machine contained the SQLite database
and eight bytes outside it, matching the preserved personal file. No
managed payloads remained. The launcher reopened the database before
removing its temporary profile.

| Measurement | Apple Silicon | Zeus x64 |
| --- | ---: | ---: |
| Worker memory at cycle 1 | 28.1 MiB | 18.3 MiB |
| Worker memory at cycle 120 | 30.8 MiB | 21.2 MiB |
| Database at cycle 1 | 360 KiB | 360 KiB |
| Database at cycle 120 | 1304 KiB | 1284 KiB |
| Highest sampled profile size | 2.41 MiB | 5.81 MiB |

Worker memory increased alongside retained operation history. The run
does not isolate the cause or establish a steady-state memory bound.

Both desktop runs resumed the second part of a greater-than-2-GiB
archive after a dropped connection, two 503 responses a minute apart
and a 429 delay. An early retry produced no extra request. The launcher
rejected a corrupt final part, then verified the archive and installation
after recovery. The Mac probe needed SQLite rollback journal recovery
after forced exit. The repeat passed with query-only probes on a writable
fixture connection.

Both [Gain smoke tests](usability-fixtures.md) ran in a single desktop
WebView per platform. The driver installed version 1, stayed on the Gain
page and waited for Update without a restart or manual catalog refresh.
It verified the test host delay in Downloads, retried after release and
checked that Library showed 2.0.0. The facilitator panel ran in jsdom.
Synthetic responses verified separate functionality and understanding
ratings. The report was deleted with the disposable profile. T128 remains
open for uncoached participant evidence.

The expanded Mac and Zeus rehearsals also passed separate Score and
Utility install, launch, update and uninstall sessions. Hidden launch
probes verified each fixture's state file before the update and after
removal. The recovery session interrupted Score's first transfer, observed
a range request on retry, rejected a damaged update with version 1 still
available to play, installed version 2 on retry and restored pinned
version 1 from the local backup. These are automated observations.
Participant ratings remain separate.

## Participant smoke results

The latest saved participant session for each scenario on each platform
received the following Yes ratings. Counts are checks, not participant
counts. The original Mac Gain run remains in the local report separately.

| Scenario | Mac worked | Mac understood | Windows worked | Windows understood |
| --- | ---: | ---: | ---: | ---: |
| Gain | 4/4 | 4/4 | 4/4 | 4/4 |
| Score | 4/4 | 4/4 | 4/4 | 4/4 |
| Utility | 4/4 | 4/4 | 4/4 | 4/4 |
| Score recovery | 5/5 | 5/5 | 5/5 | 5/5 |
| Total | 17/17 | 17/17 | 17/17 | 17/17 |

In the original Mac Gain run, finding the update was skipped and the
participant did not understand the delay. The retest covered both steps
after the launcher explained why Gain was in use and when to retry.
The sample is small. These simple ratings do not capture the three
uncoached answers required by T128 or qualify native plugins. Raw records
stay in ignored local artifacts. See the [smoke test guide](usability-fixtures.md).

## Security findings

| Boundary | Review and evidence | Remaining risk |
| --- | --- | --- |
| Installation and permission | The dialog previously asserted current-user access regardless of the quote. Three negative renderer tests reproduced the issue. Only a boolean false now permits confirmation. System scope remains rejected by the Rust dispatcher. | Production escalation and caller identity need a signed helper and disposable accounts. |
| Paths and ownership | The bridge strips the validated fixture profile prefix for display. The native plan retains absolute destinations, root IDs and ownership checks. A late competing bundle blocked removal and reversal until cleared. | Real scan roots, protected inventory and concurrent host access remain unqualified. |
| Updates | The local manifest accepted a second hard link in the initial test. The reader now rejects linked inputs for the feed and both payloads. The plugin checks a fixed loopback origin, disallows redirects, and compares the offer, signature and payload before simulated activation. | HTTP is development-only. The local read limit does not establish a bound on the plugin's network buffering. Production HTTPS, trust roots, real package limits and installer handoff need separate verification. |
| Recovery | Both systems rejected a corrupt update, recovered an interrupted transaction and preserved the populated library. The ownership suite covers refusal, replay and missing acknowledgements. | Separate physical volumes and privileged recovery have no qualifying evidence. |
| Test instrumentation | The capture code is compiled only for the desktop-test feature. The audit scans ordinary development builds for automation and capture markers and checks the disabled helper and local-only capabilities. | A marker scan cannot prove the absence of every test path. Repeat the audit against signed installers. |

Run the [development checks](../development.md) to reproduce the observations.
The [pilot register](pilots.md) records the outstanding decisions.

## Paired overnight rehearsal after ec3ab60

The Mac and Zeus passed 14/14 full fixture stages apiece in pair
`A8CC7ACD-55C0-4A89-85F8-D3C5F36A71BE`. The local
[comparison](../../artifacts/overnight/A8CC7ACD-55C0-4A89-85F8-D3C5F36A71BE/comparison.json)
uses the unchanged `paired-reference` baseline.

| Measurement | Apple Silicon | Zeus |
| --- | ---: | ---: |
| Matching captures | 50/52 | 52/52 |
| Warm p95, 20 launches | 584 ms | 736 ms |
| Populated p95, 20 launches | 577 ms | 670 ms |
| Soak cycles with cleanup verified | 24 | 24 |

At 1152 × 768 on Mac, the active and paused Score screenshots show a bar
near 27% beside 66% text. Both display 256 KiB of 387.8 KiB. Check the
WebKit progress value transition and capture timing with repeated runs
before accepting any visual change. Whether the mismatch persists during
interactive use remains unknown. Zeus warm and populated p95 increased
from 599 ms each in the previous full run. Repeat under controlled load
before interpreting the change.

Both workspace logs confirmed upgrades from schema versions 1 through
10, restoration by copying each pre-upgrade database back into its
disposable directory, and revalidation after damage to the signed snapshot
or a history page. The two-component process test covers 15 initial exits,
including a write before SQLite commit, plus six repeat interruptions
during rollback or cleanup. These use two temporary directories on one
volume. Real cross-volume, privileged helper and native plugin checks
remain deferred.

## Follow-up on 4e5e79c

The prior 1152 × 768 Mac active and paused images both measured 26.8%
fill against 256 KiB out of 397,117 bytes (66.0%). Removing the WebKit
progress width transition let the fill update with the byte count. The
review now decodes the active and paused PNGs at both sizes and checks
the painted fraction against the platform's actual archive length to
within one percentage point. Existing Zeus images measured 16.4–16.5%
for the larger 1,593,027-byte Windows archive.

Both new Mac passes measured 66.1% active and 66.0% paused at both sizes.
The strict [repeat check](../../artifacts/repeat/before-checkbox-1f907da/results.json)
failed on one of 52 comparisons. The 300 changed pixels in the small
Gain Components view fall within the Factory presets checkbox at
x=31–48, y=255–272. Investigate native checkbox appearance with the
window active and inactive. The reference images remain unchanged.

Zeus repeated the prior paired run's exact desktop binary on Balanced
power, with no parallel regression suite. Before each group the peak
of three one-second CPU samples was below 2%. Each group used a fresh
seed followed by 20 launches. The order was warm, populated, populated,
warm. The [local timings](../../artifacts/startup-4e5e79c/summary.json)
use round 0 for the prior full suite.

| Windows p95 | Prior suite | Repeat 1 | Repeat 2 |
| --- | ---: | ---: | ---: |
| Uninstalled catalog | 736 ms | 600 ms | 655 ms |
| Populated library | 670 ms | 606 ms | 595 ms |

The previous slowdown did not recur at the same magnitude. In the second
warm group, the p95 launch spent 114 ms reaching the first snapshot after
window creation. The slowest launch instead spent 189 ms reading the
catalog and 159 ms reaching the ready signal after product descriptions.
Continue tracking these stages before changing startup behavior.

## Gain checkbox follow-up on 1f907da

Checked components now use a consistent fill and tick in the default color
mode. Required items keep a muted fill and optional selections use the
bright accent. Contrast preferences and forced colors retain native checkbox
rendering. The keyboard test toggles Factory presets twice with Space and
verifies that VST3 stays selected. The WebView checks that Factory presets
is selected and enabled before capturing Components and Install.

Two consecutive gallery passes per system matched all 52 images on
[Mac](../../artifacts/repeat/darwin/results.json) and all 52 on
[Zeus](../../artifacts/repeat/win32/results.json). No masks or tolerances
were added. Against the unchanged paired reference, the
[eight changed images](../../artifacts/repeat/gain-changes.json) cover
Components and Install at both sizes on each system. The other 96 images
matched the reference. This focused run covered the default desktop theme.
It did not exercise OS contrast settings or the scheduled overnight job.
