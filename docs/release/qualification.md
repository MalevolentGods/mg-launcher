# MG Launcher qualification review

> The [developer preview](developer-preview.md) has a separate live game catalog. The fixture and production qualification notes below apply to the original release path.

**Release blocked.** This development review of 0.1.0 includes fixture
evidence through `aece5a9` with local changes. Earlier observations and
binary hashes below belong to their original runs. The fixture runs used Apple Silicon macOS
27.2 and Windows 11 x64 build 22631 on Zeus. They used a disposable library,
synthetic signing identities and a loopback catalog. The Mac app uses ad hoc
signing. The Windows app is unsigned. No production action is authorized by
this report. See the [pilot register](pilots.md) for missing approvals.

The [specification](../../specs/001-mg-launcher/spec.md) defines the scenarios.
The [quickstart](../../specs/001-mg-launcher/quickstart.md) defines runs A–J.
The observations below cover both fixture platforms unless a narrower scope
is stated. Automated renderer tests ran on Mac. A result for a simulated
host, test volume or inert updater cannot qualify its native counterpart.

## Development checks after f810387

Both platform rehearsals rebuilt and checked 18 component archives.
The publisher retained eight eligible releases after withdrawal. A bad
signature, missing history and corrupted history all prevented the switch
to the candidate catalog. The workflow templates were parsed locally.
No hosted workflow was enabled or run.

The audit checked the development shell built with the release profile,
the fixture app and the disabled helper. The Mac signatures were ad hoc.
Windows reported all three as unsigned. The helper rejected execution
with no enabled actions. The shell and helper contained none of the
known fixture keys, profile identifiers or automation controls checked by
the audit. The database and lock rejected hard links. Mac mode checks
covered the database, lock, migration backup and payload folder.
Windows ACL qualification and production installer audits are pending.

## Ownership and removal checks after 935ae93

A hard-linked helper database and competing class IDs for a single
product component were accepted in the initial negative tests. Both now
fail without granting ownership. The isolated ledger tests cover lost
acknowledgements, rollback to a prior digest, consent, removal and replay.
The desktop uses its own user database. The simulated principals and
absence checks do not authenticate a system caller.

The two-root recovery tests denied permission at six points and repeated
reconciliation after clearance. A late Gain bundle in the alternate folder
blocked both uninstall and reversal across restart. Moving that test bundle
aside allowed the original digest to be restored. The approved removal
then cleared the pin and retained personal files and unrelated preferences.

The Mac integration run initially encountered a lock conflict on reopen.
A duplicated descriptor reproduced the problem. Explicit unlock after
SQLite closes passed the regression test, including rejection of a second
writer. The repeat Mac run passed 10 renderer tests, 17 integration tests
and 47 workspace tests. Both additional tests passed separately.
`npm run test:profile` measured 38 ms p95 for offline warm store access,
cache reads and card serialization over 20 runs. `npm run test:large`
verified extraction of a 2,147,488,253-byte archive in three parts with
SHA-256 `720208d0dc9d9b0a348c917d1aabbfbc50a04740c7d49061ac07d86ddc6e9e82`.
Zeus passed the Windows storage, privacy, foundation and ownership suites.
Both platforms passed the disposable journey and development binary audit.

| Fixture desktop executable | SHA-256 from `npm run audit:fixtures` |
| --- | --- |
| Mac arm64 | `7f7392d03531a2361907066876dd0d8af1af8c3bc0d143559854790cc9225ab9` |
| Zeus x64 | `d85d553128ac987823bee7e3bdf1d01a29c69d6fc4be7db692b8d40cee20b226` |

## Desktop and security follow-up

The [fixture review](fixture-review.md) covers both rendered sizes on Mac
and Zeus, permission disclosure, update inputs and recovery. The local
[readiness inventory](../../artifacts/story/readiness.md) lists missing
evidence and open tasks. No approval status changed during this review.

## Readiness review for the on-demand suite

The specification contains 28 scenarios across six stories, 17 functional
requirements and seven success criteria. The inventory checks each ID
against the tables below, including missing, empty and duplicate rows.
A complete map does not establish a passing result. The two constitutional
reviews remain design evidence. No release gate was closed by a simulation.

| Outstanding work | Tasks | Evidence needed |
| --- | --- | --- |
| Native pilots and protected changes | T063–T070, T074–T075, T088, T090, T104 | Authorized test identities and locations, real host and scanner behavior, protected helper operations, separate volumes and cross-user removal |
| Distribution and trust | T116–T118, T120–T123 | Approved source and signer records, signed installer and updater pair, authorized publication and packaged audit |
| First-time usability | T128 | Record the selected components, cause of deferral and retry action in the participant's own words on each system. The [smoke ratings](fixture-review.md#participant-smoke-results) alone cannot answer these questions. |
| Final qualification | T127, T129–T131 | Rebuild one candidate, run the required platform checks and link its signed evidence before deciding whether to release |

The paired development run on the working tree after `aece5a9` exercised
the following cases on Mac and Zeus. See the [local dashboard](../../artifacts/dashboard/index.html)
and the [reproduction instructions](../development.md#storage-and-reinstall-checks).

- Keyboard tests checked cancellation and focus after confirmed uninstall.
  Each WebView exercised the reduced-motion and contrast rules at both
  sizes, enlarged dialog text to 125% and restored focus to Uninstall.
  VoiceOver, Narrator and actual OS contrast modes still need manual review.
- Both stores recovered from a SQLite page limit, a rejected checkpoint,
  a detached or substituted cache folder and interrupted payload cleanup.
  Only Mac exercised a read-only directory through filesystem permissions.
- All three products reinstalled with new generations and refused old
  removal confirmations. Gain restored missing factory presets individually
  in a folder containing personal presets. The allowed paths must match
  verified removals from its last completed uninstall in that root.

[Paired run EBA1CCC8](../../artifacts/overnight/EBA1CCC8-032A-49C5-87B3-BFFA2CACBAB0/comparison.json)
passed 14 stages per platform including 24 soak cycles each. All 104
images matched the second checkbox stabilization pass. Eight Gain images
differ from the older paired reference, which remains unchanged.

| Startup p95 over 20 launches | Mac | Zeus |
| --- | ---: | ---: |
| Uninstalled catalog | 776 ms | 598 ms |
| Populated library | 796 ms | 616 ms |

The previous paired run measured 584 and 577 ms respectively on Mac.
Both new measurements remain below the two-second target. The cause of
the increase is unconfirmed.

## Scenarios

| ID | Expected result | Observed development evidence and gaps |
| --- | --- | --- |
| 1.1 | Search, combined filters and saved favorites | Renderer tests covered filtering. A favorite survived restart and uninstall. |
| 1.2 | Install to selected folder and offer launch | Score and Utility installed without login. Default and alternate roots stayed separate. |
| 1.3 | Explain and block incompatible builds | Manager rejected mismatched targets. Renderer withheld Install. |
| 1.4 | Offline use independent of the launcher | Both probes ran with the service unavailable and survived launcher exit. |
| 2.1 | Preview exact parts, hosts, space and permissions | Gain preview and keyboard toggling distinguish required and optional parts. Native consent and uncoached first-time user answers remain open. |
| 2.2 | Discover offline VST3 and presets without extras | Fixture files verified. OpenStudio and Live have not loaded the plugin. |
| 2.3 | Add only docs at the same version | Added docs without adding standalone or changing the version. |
| 2.4 | Remove docs and retain plugin and presets | File selection passed. Actual host usability remains untested. |
| 2.5 | REAPER discovery, insert, playback and bypass | Missing on Mac. Inapplicable on Windows. |
| 3.1 | Opted-in game updates while pinned plugin stays put | Score advanced and Gain stayed pinned. Release-note review remains a manual check. |
| 3.2 | Default updates wait for a user decision | Utility waited. All three categories still need signed desktop acceptance. |
| 3.3 | Defer while busy and retry after voluntary exit | Host, scanner and uncertain probe simulations deferred writes. The latest Gain sessions recorded understanding of the delay. Run J and native sessions remain open. |
| 3.4 | Restore offline, pin and keep outgoing version | Gain restored 2 from 3, then returned to 3. Personal preset survived. Host recall is missing. |
| 3.5 | Persist per-product automatic choice | Score alone opted in. Policy tests covered disabling it. |
| 3.6 | Retain one backup and allow eligible older downloads | Utility restored 1 from 3 over loopback. Version 3 became the backup. |
| 3.7 | Require consent for changed scope | Simulated destination change transferred zero bytes before approval. Actual elevation is missing. |
| 4.1 | Control two downloads independently | Desktop paused Score and cancelled Utility without installing either prematurely. |
| 4.2 | Reuse valid progress after interruption | Three-part archives above 2 GiB resumed at checked offsets. Only the corrupt final part was fetched again. |
| 4.3 | Reconcile partial replacement before launch | Two-component recovery covered 15 initial exit points plus six second interruptions during reversal or cleanup. The old or committed set survived. |
| 4.4 | Pause obstructed recovery and leave other products usable | Utility ran during interrupted Score rescue. Missing root and busy probes were simulated. Physical multi-volume and protected helper recovery are outstanding. |
| 5.1 | Repair the installed release | Missing executables recovered their original digests. All three probes launched. |
| 5.2 | Confirm removal and preserve personal files | Uninstall retained saves, favorites and personal presets. Reinstall rejected stale removal requests and a personal file occupying a factory path. Cross-user system removal is untested. |
| 5.3 | Rescue a withdrawn damaged installation | Interrupted rescue preserved the damaged source and backup. Retry restored and pinned the eligible version. |
| 6.1 | List eligible registered releases on refresh | Fixture reconciliation and anonymous HTTP passed. Live source ingestion and Pages delivery are missing. |
| 6.2 | Stop offers after withdrawal | Withdrawal survived source replay. Public propagation is untested. |
| 6.3 | Reject altered or untrusted data | Negative signature, archive, digest, path and compatibility checks passed. |
| 6.4 | Upgrade launcher without changing library state | The Tauri plugin downloaded signed text over loopback. Corruption and interrupted activation left the library unchanged. No signed installer pair has run. |
| 6.5 | Exclude invalid and unregistered releases | Anonymous history reads and failed catalog switches passed on loopback. Public workflow verification is missing. |

## Requirement and outcome coverage

The local reports under `artifacts/story/` are generated evidence outside
version control. Reproduce them with the [development guide](../development.md).
No signed candidate has been evaluated.

| Requirements | Scenarios | Local evidence | Remaining release proof |
| --- | --- | --- | --- |
| FR-001, FR-002, FR-003, FR-004, FR-005 | 1.1–1.4, 2.1 | [Portable](../../artifacts/story/us1.md) | Signed clean installs, complete artwork review and minimum OS |
| FR-006, FR-007 | 2.1–2.5 | [Gain](../../artifacts/story/us2-fixtures.md) | Native discovery, scoped permissions, host identity and loads |
| FR-008, FR-012 | 4.1–4.4 | [Queue](../../artifacts/story/us4.md), [profile](../../artifacts/story/profile.md) | Physical volume and privileged recovery |
| FR-009, FR-010, FR-011, FR-013 | 3.1–3.7, 5.3 | [Versions](../../artifacts/story/us3.md) | Active hosts, elevation and signed rollback |
| FR-014 | 5.1–5.3 | [Maintenance](../../artifacts/story/us5.md) | System ownership and real shared locations |
| FR-015, FR-016, FR-017 | 6.1–6.5 | [Publication](../../artifacts/story/us6.md) | Protected publication, production trust and installer handoff |

| Outcome | Evidence needed to close |
| --- | --- |
| SC-001 | First-time users on both systems must confirm the three-action limit and zero sign-ins across categories. |
| SC-002 | Complete OpenStudio and Ableton Live runs after install, update and restore. Record the separate Mac REAPER smoke result. |
| SC-003 | Repeat policy and restore journeys with real busy sessions and verify zero unapproved changes. |
| SC-004 | Repeat recovery and personal-file comparisons with the protected helper and separate volumes. |
| SC-005 | Audit packaged boundaries and compare the entire library across a signed launcher upgrade. |
| SC-006 | Record all three uncoached answers for run J on each platform. |
| SC-007 | Demonstrate inclusion and exclusion on the first successful refresh from authorized public sources. |

## Constitution and decision

The [pre-research and post-design reviews](../../specs/001-mg-launcher/plan.md#constitution-check)
both passed for the design. For the [constitution](../../.specify/memory/constitution.md),
principles I and III still require offline native plugin use and component
selection evidence. Principle II requires the protected helper and packaged
capability audit. Principle IV requires separate production signers and
verified publication. Principle V requires native busy, recovery and rollback
checks. The [evidence rules](evidence.md) keep release blocked until every
applicable result passes on the same candidate revision. Repeat this review
after T120–T130 and link platform evidence before changing the decision.
