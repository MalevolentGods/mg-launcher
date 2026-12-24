# Optional online play

The signed game record for `dans-grove` can contain a string field named `connect`. Use a canonical lowercase DNS origin such as `wss://connect.example.org` with no credentials, explicit port, slash, path, query or fragment. Only enable this after verifying TLS, email delivery and the account endpoint. Unsupported metadata disables this capability. The game must be installed at version 0.6.0-alpha.3 or later. The signed catalog remains the sole source for this setting.

- **Play** uses the ordinary local launch path. It strips inherited MG Connect variables. No sign-in, session check or grant request is required.
- **Join online** passes only the approved service origin. Enter the invite in Party inside the game.
- **Host online** prompts for sign-in if necessary. After signing in, select Host online to request a scoped grant. Open Party in the grove to host and copy the invite. The launcher keeps its account session in native memory. Only the game grant and service origin are passed to the game. Sign-out immediately forgets the session and requests revocation in the background.

The native launcher posts only to HTTPS /account at the signed host. Redirects are disabled. JSON responses are limited to 4096 bytes. Session and grant tokens are 64 lowercase hexadecimal characters. If a service fails, use Retry or Play locally. A changed endpoint invalidates the in-memory session. Game replacement, verified inventory and process checks apply to every launch mode.

The product card reads a signed-in flag from the native catalog snapshot. Login, logout and session expiry refresh that snapshot. Navigating away, opening card settings or selecting local Play cancels a pending online launch. Cancellation remains effective during file verification until the final spawn decision. It does not stop a running game.

A host request that receives HTTP 401 or an error with code `SESSION_EXPIRED` prompts for sign-in again. The launcher also accepts the earlier “Sign in again.” response. A timeout or server failure keeps the session and offers a retry.

For acceptance testing, use the [review matrix](mg-connect-feedback.md#acceptance-tests-for-the-revision). Run npm test and the Rust preview and platform tests. Exercise all three launch actions with a compatible signed test package. Record the platform, installed game version, launcher revision and reachability of the catalog and Connect separately. Keep credentials and child environment values out of the results.
