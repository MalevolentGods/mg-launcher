# MG Connect review

**Recommendation — Request changes before merging.** Keep online hosting optional. A player who clicks **Play** should get the same local launch whether they have never registered, are signed in, or have lost access to MG Connect.

Reviewed [`codex/mg-connect` at `c53727c`](https://github.com/MalevolentGods/mg-launcher/commit/c53727cc51a0d8ab866c305ad142c6020fd8eb6e) against [`main` at `bb66df8`](https://github.com/MalevolentGods/mg-launcher/tree/bb66df80fc20422cadccdf90c45d7e78870d810f). The change touches three launcher files. This review covers the launcher and its handoff to the game. It does not establish how the MG Connect server or Dan’s Grove handles that handoff.

## What needs to remain true

The [project constitution](.specify/memory/constitution.md#i-account-free-access-and-offline-use) and [launcher requirements FR-001 and FR-004](specs/001-mg-launcher/spec.md#discovery-and-access) guarantee account-free library access and offline use of installed products.

> A player must be able to discover, download, install, update, repair, remove and play games without an MG account, an online grant or a reachable MG Connect server. Only a player’s explicit request for an online feature may depend on that service.

Fetching a new catalog or package still requires access to its distribution source. The branch keeps the existing GitHub Pages catalog and public GitHub Releases downloads. A fresh offline installation cannot fetch missing files. Once installed, a game must remain playable with both distribution and MG Connect offline, including with the launcher closed.

## What players would see

The [signed catalog reviewed at `9aa7571`](https://github.com/MalevolentGods/mg-catalog/blob/9aa7571d945377504a45ed23af62fed0aed837d7/docs/preview.json) has four games and no `connect` field for Dan’s Grove. The account UI stays hidden with that catalog. Publishing a signed catalog with a supported endpoint can activate the feature without another launcher release.

| Situation                                           | Behavior in the submitted branch                                                                                                                                                       |
| --------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| No endpoint configured                              | The header retains **Developer preview**. The launcher makes no MG Connect request.                                                                                                    |
| Dan’s Grove has a supported endpoint                | **MG sign in** replaces the header badge across the launcher, even for players who only use other products.                                                                            |
| A player opens the account dialog                   | Sign-in, registration and password reset are available. New passwords require 8–256 characters including a number and a special character. Existing passwords remain valid. Registration and reset describe an eight-digit email code valid for ten minutes. |
| A player signs in                                   | The header shows **MG · Signed in**. The session lives in memory. Restarting the launcher or refreshing to a different endpoint clears it.                                             |
| A signed-out player selects **Play** on Dan’s Grove | The launcher skips authentication but passes the service URL and an empty grant to the game. The game decides what to do with those values.                                            |
| A signed-in player selects the same **Play** button | The launcher waits for a game grant before spawning the process. A request failure normally results in an empty grant, with no visible explanation.                                    |
| A player launches another game                      | The launcher requests no grant and removes both MG Connect variables from the child environment.                                                                                       |

The branch does **not** add an account check to installation or an entitlement check to the library. The main issue is that ordinary Play takes a different path once a player signs in.

## Changes requested

### 1. Keep ordinary Play independent of the service — High

[Game launch](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/src/preview.rs#L358-L378) · [Account request timeout](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/src/preview.rs#L99-L119)

With a matching session, every Dan’s Grove launch waits for an HTTPS grant request. An unresponsive service can add ten seconds while the player sees only “Verifying and starting.” There is no way to choose local play first. A shorter timeout would still leave a network request on this path.

Keep the existing local inventory, executable and running-process checks. Then launch with both `MG_CONNECT_URL` and `MG_CONNECT_GRANT` absent, regardless of sign-in state. Do not request a grant or wait for account work. Check that the game also starts locally when launched directly, with neither variable present.

Prefer letting the player choose **Host online** inside the game. If the game needs a grant at process startup, provide a separate **Host online** action on the game card. Keep **Play** as the primary action. If hosting fails, offer **Retry** and **Play locally** without requiring sign-out or a restart.

### 2. Validate online responses before spawning a game — High

[Grant extraction](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/src/preview.rs#L361-L374) · [Child process environment](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/crates/platform/src/launch.rs#L33-L58)

The launcher accepts any JSON string as a grant. In a macOS test, a grant containing an embedded NUL reached the process environment and prevented the test executable from starting. The same executable started successfully without the grant. An HTTP error and a successful response carrying unusable data need separate coverage.

- Bound the response size before buffering it. Validate the expected response type, token format and maximum length against the service contract. Reject empty, missing, non-string and invalid grants.
- Pass a validated grant only to the intended game for an explicit online launch. Keep the account session in the native launcher. Keep credentials and grants out of logs, receipts, diagnostics and UI snapshots.
- If the grant is unusable, explain that hosting is unavailable and keep local Play available. Preserve normal launch errors for damaged files, failed integrity checks and already-running games.

### 3. Release the library lock before account requests — Medium

[Database and session locks](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/src/preview.rs#L238-L287) · [Dialog cancellation](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src/Preview.tsx#L75-L108)

Account operations hold the library database lock across network waits. Other game requests can fail with “Another operation is in progress.” The modal also disables Cancel and prevents Escape while a request is pending.

Read the verified endpoint and necessary session state under a short lock, then release it before network I/O. Recheck the endpoint and session before applying a reply. Allow dismissal, ignore late results after cancellation or sign-out, and clear local sign-in state immediately on logout even if server revocation fails. An account request must leave unrelated library actions usable.

### 4. Isolate malformed optional metadata — Medium

[Game record](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/src/preview.rs#L28-L39) · [Endpoint selection](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/src/preview.rs#L81-L97) · [Catalog parsing](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src-tauri/src/preview.rs#L121-L145)

An unsupported URL string disables Connect, but a value such as `"connect": false` fails deserialization of the entire catalog. This was reproduced with an otherwise valid two-game payload. A returning player can retain an older verified catalog. A first-time player has no such fallback.

Parse the optional field independently. Missing, malformed or unsupported values should disable only that capability. Keep signature, rollback, game identity, package and inventory validation strict. Document which endpoint forms are accepted and use a URL parser with explicit scheme and origin rules. The current implementation expects a bare `wss://host` and derives `https://host/account`.

### 5. Make the scope of sign-in clear — Medium

[Account form](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src/Preview.tsx#L110-L205) · [Global header](https://github.com/MalevolentGods/mg-launcher/blob/c53727cc51a0d8ab866c305ad142c6020fd8eb6e/src/Preview.tsx#L500-L504)

The global sign-in button appears before the player learns why they might need an account. The only supported game is Dan’s Grove. Put sign-in next to its hosting action, with account management under **Settings → Optional online services** if needed. Keep the existing install and play flows free of prompts.

Suggested copy for the hosting action and its failure states follows.

| State               | Message                                                                       | Actions                     |
| ------------------- | ----------------------------------------------------------------------------- | --------------------------- |
| Signed out          | Sign in to host a Dan’s Grove match. You can play locally without an account. | Sign in, Play locally       |
| Session rejected    | Your session has expired. Sign in again to host a match.                      | Sign in again, Play locally |
| Service unreachable | MG Connect is unavailable. You can still play locally.                        | Retry, Play locally         |

Today a rejected grant can leave **MG · Signed in** visible because the status reflects the presence of a local session. Distinguish an explicitly rejected session from a temporary outage. Avoid claiming a session has expired on a timeout alone.

## Integration with the consolidated launcher

Coordinate with [consolidation PR #3](https://github.com/MalevolentGods/mg-launcher/pull/3) before merging. It removes `src/Preview.tsx` and reorganizes `src-tauri/src/preview.rs`, the two files containing most of this contribution. The recommended order is to land consolidation first, then port the feature onto the shared UI and native bridge.

- Keep the existing local `Request::Play` handler and `platform::launch::launch` path independent of account state.
- Present the optional action in `src/views/GameCard.tsx` and expose supported actions through the typed bridge. Resolve endpoints and validate game eligibility in Rust. Avoid taking a service URL from the webview.
- Keep the signed catalog as the source of service configuration, redirects disabled, sessions bound to their endpoint, and unrelated child environments clear of Connect variables.
- Keep test services and synthetic credentials in isolated test fixtures. The distributed build should retain its existing catalog, trust and update configuration.

## Acceptance tests for the revision

The submitted commit adds no automated tests. Please include regression coverage for these cases. A request counter on a fake Connect service and a small executable that records only whether the two environment variables are present can verify the boundary without real accounts or tokens.

| Scenario                                                      | Expected result                                                                                                 |
| ------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------- |
| Fresh profile, distribution reachable, Connect blocked        | Discover, download, install and update work without sign-in or Connect traffic.                                 |
| Installed game, all network access disabled                   | Cached library remains usable. Launch succeeds from the launcher and directly with the launcher closed.         |
| Valid session, ordinary Play                                  | Zero Connect requests. Neither variable is present. A deliberately stalled grant response cannot delay launch.  |
| Account request pending, then cancelled                       | The player can dismiss the dialog and use another game. A late reply cannot restore a cancelled session.        |
| Explicit hosting, valid session                               | Only the intended game receives the approved URL and a valid game grant. It never receives the account session. |
| Explicit hosting, refused connection, timeout or server error | Hosting reports an outage. Local Play remains available immediately.                                            |
| Rejected session, malformed JSON, invalid or oversized grant  | The UI distinguishes sign-in failure from a service error. Invalid data never reaches process creation.         |
| Missing, malformed or changed endpoint                        | Valid games remain visible and installable. The previous session cannot be reused on another origin.            |
| Invalid signature, catalog rollback or modified executable    | Existing integrity checks still reject the operation. Offline fallback cannot bypass them.                      |
| Other games and VST3 plugins                                  | No account prompts, grants or new dependencies. Existing install, launch and plugin workflows remain available. |

Run the launcher tests on Apple Silicon macOS and Windows x64. Include an actual Dan’s Grove offline launch on each platform, plus the result of an explicit hosting attempt. Record game and launcher versions, which services were reachable, and any remaining gaps.

## Evidence from this review

The review used an isolated macOS copy of the submitted commit. TypeScript checking and all 32 existing frontend tests passed. Six existing Rust preview-build tests passed and three live or staged tests were skipped.

Temporary checks verified the signed catalog, exercised signed-out Install and Play with a mocked bridge, and observed the child environment with a local test executable. They reproduced the invalid-grant launch failure and the malformed-field catalog failure. These checks are outside the submitted branch.

Live account creation, email delivery, server-side grant scope and expiry, actual Dan’s Grove multiplayer and offline gameplay, and Windows process behavior remain unverified. The account dialog describes hosting requirements. Whether joining a match also requires an account needs confirmation from the game and service owners.
