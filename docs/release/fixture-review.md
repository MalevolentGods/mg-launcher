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
