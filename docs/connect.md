# Optional online play

MG Connect lives in the launcher header. Sign-in, registration, password reset and sign-out work before any game is installed. The launcher learns the account address from the signed games catalog. On first launch without a verified address, the account menu offers **Refresh catalog**.

The signed game record for `dans-grove` can contain a string field named `connect`. Use a canonical lowercase DNS origin such as `wss://connect.example.org` with no credentials, explicit port, slash, path, query or fragment. Only enable this after verifying TLS, email delivery and the account endpoint. Unsupported metadata disables the capability. Online actions require an installed version of 0.6.0-alpha.3 or later.

- **Play** uses the ordinary local launch path and strips inherited MG Connect variables. It keeps the full action row when no update is pending. It never waits for an account check or a grant.
- **Join by invite** and **Play online** pass only the service origin. Enter the invite in Party inside the game. Guests can join while the launcher checks a saved sign-in.
- **Host online** requests a scoped grant. Open Party in the grove to host and copy the invite. The game receives only the grant and service origin.

## Session compatibility

The launcher and service can ship in either order. With **Keep me signed in** checked, the launcher sends `remember: true` on login, completed registration or password reset.

| Successful response | Lifetime | Behavior on launcher startup |
| --- | --- | --- |
| Original server returns only `session` | Up to 12 hours from sign-in. A service restart can end it sooner. | Check the local deadline and show **Session saved**. Only an actual host request can confirm it. |
| Updated server returns `session`, `remembered: true` and `expiresAt` | Server deadline in Unix milliseconds, capped at 30 days from sign-in. Survives a service restart. | Verify in the background with `status`. Show **Signed in** on success. |

Neither path extends the deadline or requests a grant at startup. An upgrade gives the longer lifetime on the next remembered sign-in. An unchecked login saves nothing on the device and lasts at most 12 hours. Older clients can omit `remember` and continue using short sessions.

The native launcher stores remembered sessions in macOS Keychain or Windows Credential Manager. Only a random lookup ID is written to the library. A changed service address invalidates the session. If saving fails, the menu explains **This run only**. Sign-out removes the local link immediately and requests server revocation in the background when the session is available. Password reset revokes the account’s previous sessions.

Only the native launcher posts to HTTPS `/account` at the signed host. Redirects are disabled. JSON responses are limited to 4096 bytes. Session and grant tokens are 64 lowercase hexadecimal characters. A timeout, malformed response or service failure never selects the original protocol. Keep a saved session for retry on temporary failure. HTTP 401, `SESSION_EXPIRED`, the original “Sign in again.” response or a passed deadline clears it and prompts for sign-in.

The catalog snapshot carries shared account status and display information separately from each game’s launch capability. It contains no passwords, sessions or grants. Navigating away, opening card settings or selecting local Play cancels a pending online launch. Cancellation remains effective through file verification until the final spawn decision. It does not stop a running game.

## Verification

Run the desktop tests and the Rust preview tests. To exercise both protocols locally, use a disposable checkout of the updated MG Connect with its dependencies installed. From the launcher root, with that checkout at `../mg-connect-test`, run the following commands. The original revision must be present in its Git history.

```sh
git -C ../mg-connect-test show 7f0c4e765630cb7fa3a1f9b3e824359321a11599:accounts.js > ../mg-connect-test/original.js
node tests/integration/connect-servers.mjs ../mg-connect-test/original.js ../mg-connect-test/accounts.js
```

The test uses loopback, an in-memory database for each service, a simulated mailbox, temporary launcher libraries and disposable native credentials. It signs in, reopens the library, checks the deadline, requests a game grant, signs out and checks opt-out. No production configuration is needed. Run the service tests separately for restart, revocation and expiry coverage.

For platform acceptance, exercise all three launch modes with a compatible signed test package and two players. Record the platform, installed game version, launcher revision and reachability of the catalog and Connect separately. Keep credentials and child environment values out of the results.
