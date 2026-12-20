# Feature Specification: MG Launcher for Windows and macOS

**Feature Branch** — No branch created. Spec Kit tracks this feature as `001-mg-launcher`.

**Created** — 2026-12-19

**Status** — Draft

**Input** — [MG Launcher proposal](../../PROPOSAL.md) and [project constitution v1.0.0](../../.specify/memory/constitution.md)

People can discover, install, update, and use the group's games, desktop applications,
and VST3 audio plugins without an account or a visit to a download site. A musician can
keep a recording session on a known plugin version while other products stay up to date.

## Clarifications

### Session 2026-12-19

- Q: Which operating systems and processor architectures should MG Launcher support at launch? → A: Windows 11 x64 and macOS 14 or later on Apple Silicon.
- Q: Which digital audio workstations should we use to validate VST3 plugin installation and updates before release? → A: Full qualification in OpenStudio on macOS and Ableton Live on Windows. Basic VST3 smoke testing in the local REAPER evaluation on macOS only.
- Q: How should MG Launcher handle product updates by default? → A: Show an Update button for available updates. Users can opt into automatic updates in Settings.
- Q: How should users access previous versions of installed products? → A: Keep one previous version locally and offer any eligible older GitHub release for download.
- Q: How should new GitHub releases become available in MG Launcher? → A: Manually register products, then automatically list their validated stable releases. Exclude drafts and prereleases.

## User Scenarios & Testing *(mandatory)*

All stories are required for the first release. P1 covers getting software, using it,
and changing versions safely. P2 covers ongoing maintenance and distribution.

### User Story 1 - Find, install, and run a game or application (Priority: P1)

As a first-time user, I want to choose a compatible product and start using it without
finding the right download or moving files myself.

**Why this priority** — A successful first launch is the main benefit of the library.

**Independent Test** — On a clean device, install a game and a desktop utility from a
sample catalog. Disconnect the network and run both from the library and independently.

**Acceptance Scenarios**

1. **Given** a catalog with several categories, **When** I browse featured products,
   favorite a game, and filter by category and favorites, **Then** the matching game
   remains visible and my favorite survives a restart.
2. **Given** a compatible product, **When** I choose a library folder and confirm the
   displayed download and space requirements, **Then** installation finishes without
   a login and the product offers **Play** for a game or **Launch** for an application.
3. **Given** a product with no compatible build, **When** I open its details, **Then**
   I see which operating system or processor requirement is unmet and cannot install it.
4. **Given** both products are installed, **When** I reopen the launcher offline,
   **Then** I can find and run both, see when the catalog last refreshed, and close
   the launcher without ending either program.

---

### User Story 2 - Set up an audio plugin for a recording session (Priority: P1)

As a musician, I want just the VST3 and factory presets for an effect, with clear
instructions for finding it in my digital audio workstation (DAW).

**Why this priority** — A plugin is useful only when the host can find and load it.

**Independent Test** — Offer an effect with VST3, standalone, presets, and documentation.
Install only VST3 and presets. Close MG Launcher and load the effect in OpenStudio
on macOS and in Ableton Live on Windows.

**Acceptance Scenarios**

1. **Given** one product with four components, **When** I select the plugin and presets,
   **Then** I see the selected sizes, locations, required additions, tested hosts, and
   any administrator permission needed before I confirm.
2. **Given** installation succeeds, **When** I follow any rescan or restart instructions,
   **Then** the DAW loads the effect and its factory presets offline. The standalone
   program and documentation are absent.
3. **Given** I return to **Manage**, **When** I add documentation, **Then** it appears
   under the same product, the plugin version stays unchanged, and the standalone
   program remains unselected.
4. **Given** documentation is installed, **When** I remove just that component,
   **Then** the documents disappear and the plugin and presets remain usable.
5. **Given** the pilot VST3 effect is installed on the local Mac and MG Launcher is
   closed, **When** I scan for the effect in REAPER, insert it on a track, and play
   a short audio clip, **Then** the effect opens and switching bypass on and off
   produces the expected change in sound without an error or crash.

---

### User Story 3 - Decide when to update and recover a previous version (Priority: P1)

As someone with work in progress, I want to review changes, protect a working version,
and undo an update without losing my work.

**Why this priority** — Replacing a busy plugin or mixing releases can interrupt a session.

**Independent Test** — Start with a pinned plugin and an idle game set to update
automatically. Publish a new version of both, then exercise plugin approval, deferral,
retry, and rollback with OpenStudio on macOS and Ableton Live on Windows.

**Acceptance Scenarios**

1. **Given** both releases are available, **When** a check completes, **Then** the game
   updates, the pinned plugin stays put, and I can review both sets of release notes.
2. **Given** a game, application, or plugin with default settings, **When** a compatible
   update appears, **Then** I see an **Update** button alongside **Play**, **Launch**,
   or **Manage**. I can keep using the current version without starting the download.
   Choosing **Update** starts that update without enabling automatic updates.
3. **Given** I approve an update during a session, **When** the host may still be using
   the plugin, **Then** the launcher explains the delay and leaves the session running.
   After I close the host and retry, only selected components and requirements update.
4. **Given** a successful update, **When** I restore the eligible local copy offline,
   **Then** the old components work together again, my projects and presets are unchanged,
   and the restored version is pinned. The working version I just left becomes the
   single local backup. I can explicitly restore it again after reviewing the pin change.
5. **Given** I enable automatic updates for one product in **Settings**, **When** I restart
   the launcher and updates appear for two idle products, **Then** only the opted-in
   product updates automatically. Turning the option off restores manual updates.
6. **Given** I updated from version 1 to 2 and then 3, **When** I open version history,
   **Then** version 2 is the only local backup. If version 1 is still eligible, I can
   download it, restore it, and see it pinned after restarting the launcher.
7. **Given** I enabled automatic updates, **When** a change needs administrator access
   or a different destination, **Then** I see **Awaiting approval** with the reason
   and affected location. No system prompt appears until I review and approve it.
   Declining leaves the installed version usable and stops that attempt.

---

### User Story 4 - Control downloads and survive interruptions (Priority: P1)

As someone downloading several products, I want to see what is happening and recover
from a lost connection or restart without breaking installed software.

**Why this priority** — An interrupted update must leave a usable library.

**Independent Test** — Queue two downloads, interrupt a transfer, and separately stop
the launcher while replacing the second of two components. Reopen it and inspect both.

**Acceptance Scenarios**

1. **Given** two queued products, **When** I pause one and cancel the other, **Then**
   I see queue order, progress, speed, and both status changes. Neither product changes,
   and I can resume the first.
2. **Given** a lost connection, **When** I retry, **Then** the transfer continues from
   completed progress where supported or explains why it must start over.
3. **Given** a restart during replacement, **When** I reopen the library, **Then** it
   reports recovery and offers only verified complete installations for launch.
   The displayed version must match the installed files after recovery.
4. **Given** a drive is missing, a host is busy, or permission is unavailable during
   recovery, **When** I reopen the launcher, **Then** I see **Recovery paused**, the
   cause and a **Retry** action. Other products work. After I clear the obstruction
   and retry, recovery completes and a second restart preserves the same result.

---

### User Story 5 - Repair or remove software without losing personal files (Priority: P2)

As a user, I want to restore a damaged application or reclaim space while keeping my files.

**Why this priority** — Maintenance must be safe even when personal files share a folder.

**Independent Test** — Remove a managed file from an installed utility, add a personal
file beside it, repair the utility, then uninstall it and compare personal files.
Separately, withdraw a damaged release and recover from its eligible local backup.

**Acceptance Scenarios**

1. **Given** a missing or damaged program file, **When** I verify and repair the product,
   **Then** the installed version runs again with its previous preferences and selections.
2. **Given** a product with saved work, **When** I review and confirm removal, **Then**
   its managed files disappear, it leaves the installed filter, and my work is intact.
3. **Given** my damaged version has been withdrawn or its repair files are unavailable,
   **When** I confirm restoration of an eligible verified local backup, **Then** it
   works offline and is pinned. My personal files and the good backup survive. A failed
   attempt leaves the backup available for retry and never marks damaged files ready.

---

### User Story 6 - Publish trustworthy releases and update the launcher (Priority: P2)

As a publisher, I want to add products or withdraw a faulty release without requiring
everyone to upgrade MG Launcher. As a user, I want launcher updates to respect my library.

**Why this priority** — Products and the launcher have independent release schedules.

**Independent Test** — Register one of two products. Publish stable releases for both,
check which appears, then withdraw the listed release. Test an altered download and
a launcher update on a device with an existing library.

**Acceptance Scenarios**

1. **Given** a manually registered product, **When** its stable GitHub release passes
   validation, **Then** the next successful catalog refresh shows its release notes and
   compatible builds without separate release approval or a launcher upgrade. With
   default settings, the installed version stays unchanged until I choose **Update**.
2. **Given** a withdrawn update, **When** the next verified refresh completes, **Then**
   the launcher stops offering or applying that release and leaves installed copies usable.
3. **Given** an untrusted catalog or altered download, **When** verification fails,
   **Then** I see the reason, the last trusted library remains available, and no installed
   files change.
4. **Given** a verified launcher update, **When** I apply it and reopen the library,
   **Then** the launcher version changes while product versions, locations, selections,
   favorites, and update preferences stay the same.
5. **Given** a release from an unregistered product, a draft, a prerelease, or a release
   that fails validation, **When** I refresh, **Then** none appears in discovery,
   version history, or available updates.

### Edge Cases

- First use offline with no saved catalog shows a connection explanation and **Retry**.
  It never reports a successful check or claims all products are current.
- Insufficient space, a missing destination drive, declined permissions, or a collision
  with unrelated files stops the operation and identifies the remedy. No silent relocation.
- If a release lacks a compatible replacement for a selected component, keep the entire
  current set and identify the missing component. Never silently drop it.
- If the requested repair or restore target is withdrawn or unavailable, explain why
  and leave files untouched. Offer a separately confirmed eligible local restore when
  repair cannot proceed. If no eligible backup exists, retain the damaged state and
  offer retry or confirmed removal. Never silently substitute a version.
- If a product starts during a download, recheck use before replacing files. If an update
  becomes pinned or withdrawn while queued, cancel its pending installation.
- If a first install fails, remove incomplete managed files and offer retry. Do not offer
  **Play** or **Launch** for a partial installation.

## Requirements *(mandatory)*

### Functional Requirements

#### Discovery and access

- **FR-001** — All library operations MUST work without a launcher or distribution account,
  access token, browser visit, or external download step. The first release MUST support
  Windows 11 x64 and macOS 14 or later on Apple Silicon.
- **FR-002** — Discover MUST present featured products with available artwork, descriptions,
  screenshots, and release notes. Library MUST support name search, persistent favorites,
  and combined category, favorite, installed, and update filters.
- **FR-003** — Product details MUST show installed and available versions, compatibility,
  and the applicable Install, Play, Launch, Manage, Update, or Repair action. Pending
  updates MUST leave the installed release available until replacement begins.
- **FR-004** — On refresh failure the launcher MUST retain the last verified catalog and
  local library, indicate stale information, and show the last successful refresh if any.
  Installed products MUST work offline and with the launcher closed.

#### Installation and downloads

- **FR-005** — Users MUST be able to set a default library folder and override it for a
  game or standalone app. Before confirmation the launcher MUST show selected components,
  required additions, download sizes, destinations, permissions, and peak space needed
  for installation and recovery. It MUST block incompatible or infeasible changes.
- **FR-006** — One product MUST support independently selectable standalone, VST3, factory
  preset, and documentation components. Users MUST be able to add or remove optional
  components while retaining required dependencies and device-specific choices.
- **FR-007** — Plugin details MUST distinguish tested DAWs from general format support,
  show processor support and known preset locations, and explain required rescans or
  restarts. Show a tested-host claim only for the matching component, version, platform
  and build, including the scope of that test. Offer a per-user location where
  discoverable and disclose system-wide access needs before requesting permission.
  Settings MUST show installed plugin locations.
- **FR-008** — Downloads MUST show order, product, progress, speed, state, and failures.
  Users MUST be able to pause, resume, cancel, and retry individual transfers without
  losing other queued work. Explain any need to restart a transfer from zero.

#### Version control and maintenance

- **FR-009** — The launcher MUST check for updates at startup, every 24 hours while open,
  and on request. By default, each game, application, and plugin MUST show an **Update**
  button when an eligible update is available and wait for the user to choose it before
  downloading or installing. **Settings** MUST let users turn automatic updates on or off
  per product and pin the installed version. A pin holds that version until the user
  unpins it or confirms a restore that replaces the pin.
- **FR-010** — Updates MUST preserve selected components and include required dependencies.
  New optional components MUST require explicit selection. Recheck pins, withdrawals
  and automatic authorization before applying queued changes. Cancel ordinary updates
  blocked by a pin or withdrawal and cancel queued automatic work on opt-out. A change
  of destination or need for administrator permission MUST wait for explicit review
  and approval before any system prompt or replacement. Declining cancels the attempt. Do not
  automatically retry that release until manual retry or a fresh opt-in.
- **FR-011** — Changes affecting running software, locked files, or potentially active
  plugins MUST wait until safe. Explain what to close and offer retry. Never force quit.
- **FR-012** — After failure or restart, the launcher MUST finish or reverse interrupted
  changes before offering the affected product for use. If blocked, retain recovery
  information, identify the obstruction and offer Retry. Keep unaffected products usable.
  Report the outcome and show only verified, complete installations as ready.
- **FR-013** — On a successful change from a working version, including a restore,
  the launcher MUST keep that outgoing version and its components as the single local
  backup. Even a newer backup can be explicitly restored if eligible. A damaged version
  MUST never replace a good backup. Version history MUST distinguish offline restoration
  of that backup from downloading any eligible older release available on GitHub.
  Both paths MUST verify the selected release, check compatibility and reject known
  withdrawals, including those received during a partial catalog refresh. Explain
  that rollback cannot undo saved project edits. Pin the restored version until unpinned.
- **FR-014** — Verification MUST identify missing or damaged managed files. Repair MUST
  restore the same version and selection. When that repair is unavailable, users MUST
  be able to explicitly restore an eligible verified local backup without first repairing
  the damaged version. Uninstall MUST show the removal scope and
  require confirmation. All changes MUST preserve saves, projects, personal presets,
  preferences, and unrelated files.

#### Publishing and trust

- **FR-015** — Publishers MUST manually register each product and its GitHub release
  source. The catalog MUST automatically list stable releases from those sources once
  release details, component compatibility, download integrity, and account-free access
  to all advertised files pass validation. Drafts, prereleases, unregistered products,
  and failed releases MUST stay unlisted. Publishers MUST be able to withdraw builds
  independently of launcher releases. Automatic publication MUST respect withdrawals
  and MUST NOT override user update settings.
- **FR-016** — The launcher MUST reject unverified or malformed listings, altered or
  incompatible downloads, unexpected commands, and files or links escaping approved
  locations before replacing installed software. It MUST report the failure and leave
  existing installations and unrelated files untouched.
- **FR-017** — Users MUST be able to apply a verified launcher update independently
  of product updates. Invalid launcher updates MUST leave the working launcher and
  library intact.

### Key Entities *(include if feature involves data)*

- **Catalog** — The publisher's verified collection of product listings and release histories,
  with the time of the last successful refresh.
- **Product** — A manually registered item with a persistent identity, approved GitHub
  release source, category, description, and media. Its eligible releases share one
  library entry.
- **Release** — A product version with notes, availability, and compatible component choices.
- **Component** — A selectable or required part with platform-specific builds, size,
  destination options, and any dependency on other parts.
- **Local installation** — A device's installed release, component choices, locations,
  managed files, and previous recoverable release.
- **Library preferences** — Device-specific favorites, default location, update choices,
  and version pins that survive a restart.
- **Operation** — A requested download or change with a target, progress, status, and
  recovery or retry outcome.

## Success Criteria *(mandatory)*

### Measurable Outcomes

Evaluate each outcome on both Windows 11 x64 and macOS 14 or later on Apple Silicon.

- **SC-001** — On each supported platform, a first-time user can start a compatible
  default installation in at most three actions from its product page, excluding system
  permission prompts. All three product categories require zero sign-ins or website visits.
- **SC-002** — On each supported platform, the pilot game and application both run offline
  from the library and independently. With the launcher closed, OpenStudio on macOS
  and Ableton Live on Windows each discover and load the pilot VST3 after installation,
  update, and rollback, with exactly the selected content and required dependencies.
  For REAPER on macOS only, record the host and plugin versions and the result of
  Story 2's basic discovery, loading, and playback check. Report a pass as basic
  compatibility for that combination. Update and rollback testing stays with the
  two full qualification hosts.
- **SC-003** — Across automatic, approval, and pinned update scenarios, zero unapproved
  version changes, forced exits, or unrequested optional installations occur. After a
  busy host closes, an approved retry succeeds. After two successive updates, users can
  restore the preceding version offline or download and restore the original eligible
  version online. Both tests end with the chosen version pinned.
- **SC-004** — On restart an interrupted change must either finish, restore the exact
  prior state or show **Recovery paused** with a cause and Retry. After the obstruction
  clears, Retry must finish or reverse the change. A second restart preserves the result.
  A reversed first install is absent and retryable. A reversed update leaves the previous
  working version ready. A reversed rescue leaves the damaged version blocked and its
  good backup retryable. Retrying that rescue must restore a working copy. Zero personal
  files change during recovery, repair, rollback or uninstall.
- **SC-005** — Every invalid listing, tampered package, incompatible build, unsafe file
  destination, and invalid launcher update in the acceptance tests is rejected before
  installed files change. A valid launcher update preserves all library choices.
- **SC-006** — Without coaching or external instructions, a first-time user can
  identify which plugin parts will install, explain why an active session delayed an
  update, and find how to retry. All three answers must match the displayed state.
- **SC-007** — On the first successful refresh after publication checks finish, all
  eligible stable releases appear without manual approval. Zero drafts, prereleases,
  unregistered, withdrawn, or failed releases are offered for installation.

## Assumptions

- The first release uses public GitHub Releases for downloads. The group can publish
  approved binaries while keeping source private. New downloads require connectivity.
  Operating-system permission prompts are separate from account sign-in.
- The three-action target counts selections or confirmations with default settings,
  excluding download time.
- Development uses the isolated test products in the [pilot register](../../docs/release/pilots.md).
  Public distribution requires separately approved products, repositories, named signing
  owners and retention decisions before live publishing or release qualification.
- Initial scope covers portable games and applications, VST3, bundled documentation,
  and factory presets. Other plugin formats, separate content libraries, private
  distribution, Linux, beta channels, partial updates, import of existing installs,
  and native installer packages are outside this release.
