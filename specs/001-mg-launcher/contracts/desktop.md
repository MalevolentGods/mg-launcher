# Desktop interaction contract v1

## Distribution and test scope

The packaged launcher and local development app share Discover, Library, Downloads and Settings. The native catalog snapshot supplies qualified product IDs, available actions and operation IDs. Confirmation submits the reviewed tag, digest, request ID and consent through the queue. Batch approval covers each selected build. The native layer checks the signed catalog and installed state again. Launcher updates use their own signed offer.

The isolated fixture build exercises components, applications and configurable locations. Live games and VST3 releases currently use single archives and native destinations. Only show controls supported by the package. Keep test roots and automation outside the distributed build.

## User journeys

| View | State and actions |
| --- | --- |
| Discover | Featured artwork, descriptions and screenshots with text fallback. Open details. While refreshing keep cached cards visible. First offline start offers Retry. |
| Library | Name search intersected with category, favorites, installed and update filters. Persist favorites. Empty results offer clear filters. Show missing drive, offline timestamp, damage, running, pin and pending actions independently. |
| Product | Show compatibility, exact installed and available versions, notes, host evidence and rescan guidance. Install opens a preview. Keep Play, Launch or Manage beside Update. Provide history, Verify, Repair and confirmed Uninstall. Never auto-select new optional components. |
| Downloads | Per-item queue position, bytes, total, speed, progress, stage and failure reason. Pause, resume, cancel transfer or retry by ID. Stalled, paused and permission-blocked items yield to other work. |
| Settings | Default library, actual plugin locations, automatic updates per product (off initially), version pins, refresh and separate launcher update check. |

Keyboard users can reach each action, see focus, close a preview and return to its
trigger. Announce meaningful state changes and include text with icons. An incompatible
build explains its platform, processor or missing component. Default install takes
**Install → Confirm** with an optional third in-app action. Explain any OS consent
separately. For an audio product **Manage** opens the component list and any installed
standalone component also has **Launch**. An offline library never claims all products
are current.

## Local commands

Only the bundled main window may invoke these commands. DTOs use camelCase, opaque
IDs and explicit discriminated action types. A string displayed as a path is never
accepted as an authority to write or launch. Reject unknown parameters and actions.

| Request | Response and constraints |
| --- | --- |
| `snapshot()` | Library revision, catalog age/status, product summaries, settings and active operation snapshots. Valid without network. |
| `details(productId)` | Description, media references, release history, eligibility and reasons, selected components, destinations, evidence and allowed actions |
| `refresh()` | Coalesced refresh ID. Manual refresh observes server backoff and reports next retry. |
| `chooseRoot(purpose)` | Rust opens a native picker for default or product library. Returns scoped handle and display path or cancellation. |
| `setDefaultRoot(rootId)` | Validated portable location for future installs. No implicit moves. |
| `setPreference(productId, revision, change)` | One of favorite, automatic, pinCurrent, unpin. Return effective policy and revision. Reject stale changes. |
| `preview(productId, action, selection)` | Action is install, components, update, repair, restore or uninstall. Selection contains applicable component IDs, release ID, scope and root ID. Return a quote or specific blocking reason. |
| `confirm(quoteId, requestId)` | Revalidate quote, permissions and effective policy. Return operation ID. A duplicate request returns the same receipt. |
| `verify(productId)` | Operation ID. Report missing or changed owned entries without writing them. |
| `control(operationId, action)` | Pause, resume, cancel transfer or retry when allowed. Return current state. No cancellation during replacement. |
| `openLibrary()` | Reveal the registered default library after rechecking the profile root. Accept no arguments. Desktop tests validate the directory without opening an external file manager. |
| `openFolder(productId, componentId)` | Reveal a ready installed Gain fixture component in the OS file manager. Resolve its registered root and fixed destination from IDs. Reject links, uninstalled components and caller paths. Open the parent of a bundle or the content directory itself. Desktop tests stop after directory validation. |
| `launch(productId, componentId)` | Start a verified installed runnable component with its approved working directory. Return started, busy or actionable failure. Never accept arguments or shell input. |
| `checkLauncher()` / `applyLauncher(updateId)` | Return verified available metadata or no update. Explicit application waits for quiescence, persists queue, verifies artifact and hands off to updater. |

A quote binds the requesting session, product, source generation, target version,
component closure, location handles, digest set, preference revision, catalog sequence,
and expiry. Show sizes by component, required additions, disk space per volume,
removal scope, elevation, restart guidance and any change to a pin. Reopen preview
on material change. Default manual update confirmation grants one operation only.
Update all groups independent manual quotes in one review. Only the products shown
in that review may be confirmed, each with its own request ID. Skip pinned or
approval-pending products. Block the batch preview if any quote requires elevation
or removes components. Each update may succeed or fail independently.
Count a verified result only when a fresh snapshot shows the matching completed
update operation and a ready installation of the quoted version for that product.
Automatic jobs use identical checks under the saved opt-in. When a destination changes
or elevation is needed, show **Awaiting approval** with the affected path, reason,
**Review** and **Cancel**. Review opens a fresh preview. Only a user confirmation of
that preview may trigger an OS prompt. Denial or cancellation ends the attempt without
changing files or the saved opt-in. Do not automatically requeue that same declined
release until a manual retry or a fresh opt-in.

After a normal restore, show the outgoing working release as **Local backup** even if
newer. Explain that explicitly returning to it replaces the pin. If repair is unavailable,
offer **Restore local backup** only for verified eligible content. Keep a rescue copy
of the same version available for future damage without offering a redundant version change.
For blocked journal recovery show **Recovery paused**, the cause and **Retry**. Disable
only affected product mutations and launches until reconciliation finishes.

## Events and errors

Subscribe to a Rust channel for `libraryChanged`, `catalogStatus`, `operationChanged`
and `launcherUpdate`. Each message includes a monotonic session sequence and library
revision. Transfer events include operation ID, stage, current and total bytes, speed,
queue position, permitted controls and retry guidance. Coalesce progress at four updates
per second per transfer. Emit state transitions immediately. On reconnect or a sequence
gap, reload a snapshot. SQLite remains authoritative.

Failures return a stable code, safe localized message, possible next action, optional
operation ID and retry time. Distinguish offline, throttled, unsupported, insufficient
space, access denied, conflict, stale quote, pinned, withdrawn, busy, integrity failure,
interrupted and recovery required. Integrity failures require a newly verified source.
All failure views keep unaffected products accessible. No credentials, signed URLs,
raw host output or user content in UI errors or diagnostic logs.
