# MG Launcher

**Product and technical proposal · December 19, 2026 · Draft for review**

## Purpose

Give people one place to discover, install, update, and manage the group's games, desktop applications, and audio plugins. A user should be able to open MG Launcher, choose a product, and install it without creating an account or visiting GitHub. Installed software should keep working offline and independently of the launcher.

The first release targets Windows and macOS. GitHub Releases will host the downloadable files. A signed catalog on GitHub Pages will describe the available products and versions. This design requires no dedicated application server or user database.

## The user experience

Combine the artwork and product pages of a classic game launcher with the component selection and maintenance controls of an audio software manager. Steam and Battle.net provide useful references for browsing and downloads. Native Access and Arturia Software Center provide references for managing plugins and content.

| View | What users can do |
| --- | --- |
| Discover | Browse featured products, artwork, descriptions, screenshots, and release notes. |
| Library | Search and filter by category, favorites, installed status, or available updates. |
| Product | Check compatibility, review changes, select components, and install or manage a product. |
| Downloads | See queue order, progress, transfer speed, and errors. Pause, resume, cancel, or retry a download. |
| Settings | Choose installation locations, set update preferences, and see where plugins are installed. |

The primary action reflects the current state. An available product shows **Install**. An installed game shows **Play**, an application shows **Launch**, and a plugin shows **Manage**. When an update is available, users can review it and still run the installed version. An incompatible build explains which platform or architecture is missing.

### Three first-release journeys

- **Game** — Install Aegean Cities to a chosen library folder, launch it, and update it without touching saved games.
- **Desktop application** — Install a utility, launch it from the library or operating system, and repair missing program files while keeping preferences.
- **Audio plugin** — Install Cumulus as a VST3, select optional factory presets and documentation, and keep the installed version fixed while finishing a recording project.

These are illustrative workflows. Each product's published catalog entry determines which builds and components are available.

## Product and component model

A **product** is the item a user sees in the library. A **release** is a version of that product. A **component** is an installable part of a release, such as a VST3 bundle, standalone application, or factory preset pack. Each component can offer different downloads for each operating system and processor architecture.

Keep the product category separate from the installation method. Games and applications can share a portable archive installer. One audio product can use several installers while occupying a single library entry.

| Installation method | Initial use | Destination |
| --- | --- | --- |
| Portable archive | Game, desktop app, standalone audio app | User-selected library folder |
| VST3 bundle | Audio effect or instrument | Standard plugin directory supported by the platform and host |
| Content | Factory presets and documentation | Product-specific managed folder |

Show component sizes, destinations, and required disk space before installation. Remember selections on each device. Updates should include only installed components and their required dependencies. Offer newly available optional components separately.

### Audio workflow

- Display plugin format, supported architectures, tested DAWs, and preset locations when known. Distinguish tested hosts from general format compatibility.
- Support per-user installation where the host can discover it. Explain when a system-wide destination requires elevated permissions.
- Check for active hosts or locked files before replacing a plugin. If safe replacement is uncertain, defer the update and prompt the user to close the DAW. Never force a host to quit.
- Explain when a DAW restart or rescan may be needed. Keep user presets separate from managed factory content.
- Default plugin updates to manual approval. Allow version pinning and rollback so users can reopen older sessions with the same plugin build. Restoring binaries cannot undo changes already saved in a DAW project.

## Technical design

Use **Tauri 2 with a React and TypeScript interface and a Rust backend**. Tauri uses the system webview, which helps keep the launcher lightweight while a game or DAW is running. Rust owns downloads, file operations, verification, and process management.

| Area | Proposed technology |
| --- | --- |
| Desktop shell and launcher updates | Tauri 2 and Tauri Updater |
| Interface | React, TypeScript, Vite, Tailwind CSS, shadcn/ui |
| Downloads and asynchronous work | Rust, reqwest, Tokio |
| Local installation records | SQLite |
| Distribution | GitHub Releases and a signed JSON catalog on GitHub Pages |
| Publishing | GitHub Actions |
| Integrity and authenticity | SHA-256 artifact hashes and catalog signatures |

Keep three responsibilities independent.

1. The **interface** presents the library and sends narrowly scoped requests such as installing a product by ID.
2. The **application manager** owns installed versions, component selections, downloads, installation, repair, rollback, and launching.
3. The **distribution provider** retrieves catalog data and release files. A future provider could use object storage or a CDN without changing the installers or interface.

SQLite records installed components, versions, paths, managed files, update preferences, and pending operations. Cache the last verified catalog locally. If a refresh fails, show when the catalog was last updated and keep installed products accessible.

## Publishing and discovery

Maintain a separate catalog repository containing product metadata and artwork. Each launcher refresh retrieves one catalog for the entire library, avoiding a separate GitHub API request for every product. This also lets the group add products or withdraw an update without shipping a new launcher.

The release assets and catalog must be publicly readable for this account-free design. Source code can stay private by publishing compiled assets to a separate public distribution repository. Private binary distribution would require a separate access design.

### Release workflow

1. Tag a product release. Build and test each supported platform package in GitHub Actions or on an appropriate build machine.
2. Sign platform binaries and notarize macOS software as applicable. Package the final files and calculate their sizes and SHA-256 hashes.
3. Upload versioned assets to GitHub Releases. Verify that the published downloads are accessible without credentials.
4. Update the catalog with release notes, compatible builds, component metadata, and download details. Validate and sign the catalog before publishing it to GitHub Pages.
5. On startup, on a periodic schedule, or on request, the launcher verifies the catalog and compares available releases with installed versions and user preferences.

Each catalog entry needs a stable product ID, display name, category, artwork, and release history. Each downloadable component needs a stable ID, version, operating system, architecture, installer type, URL, size, hash, and an entry point when launchable. Keep previous assets available for rollback and distinguish withdrawn builds from valid older releases.

Launcher self-updates use [Tauri Updater](https://v2.tauri.app/plugin/updater/) and its own signed artifacts. Product updates use the application manager.

## Safe installation and recovery

Automatically check for updates. Let users choose whether eligible products update automatically, require approval, or stay pinned. Start with full component downloads and add incremental updates only if build sizes justify the complexity.

1. Check compatibility, permissions, and free space for the download, staged files, and backup.
2. Download to a temporary location. Resume interrupted transfers when supported and verify the completed file against the signed catalog.
3. Extract into a staging directory. Reject unsafe paths and links that escape the destination. Validate the expected executable or plugin bundle.
4. Wait for the application or host to close. Record the pending operation and retain the previous working files before switching versions.
5. Verify all selected components and commit the installation records. If a step fails or the launcher is interrupted, recover on restart and restore the previous consistent version.

Repair should verify managed files and restore damaged or missing components. Uninstall should remove only files owned by the product. Preserve saves, user presets, preferences, and projects by default.

Keep signing credentials in the publishing environment and embed only public verification keys in the launcher. Reject invalid catalog signatures and mismatched hashes. Restrict installers to known operations and approved destinations. The catalog must never supply arbitrary shell commands.

## First-release acceptance criteria

- A fresh Windows or macOS installation can discover and install a compatible game, standalone application, and VST3 without a login.
- Installed games and applications launch offline. An installed VST3 loads in a supported DAW with MG Launcher closed.
- An update respects component choices and version pins. A busy plugin update can be deferred and completed after the host closes.
- Interrupted downloads can be retried. A failed installation leaves the previous version usable or restores it on restart.
- Invalid signatures, corrupted archives, and unsafe extraction paths are rejected before replacing installed files.
- Repair, rollback, and uninstall preserve user data. The launcher can update itself independently of the products it manages.

## Future expansion

| Area | Candidates |
| --- | --- |
| Audio | Audio Units, CLAP, AAX where feasible, dry and processed audio previews |
| Content | Sample libraries, impulse responses, sound packs, game expansions, and modding tools |
| Distribution | Beta channels, incremental downloads, bandwidth limits, and alternative hosting |
| Desktop integration | Linux, native MSI and PKG installers, import of existing installations, and system tray controls |

## Decisions before implementation

Select the pilot products and confirm which binaries can be distributed publicly. Define the supported OS versions, CPU architectures, and DAW test matrix. Agree on signing responsibilities and how many previous releases to retain locally and on GitHub.

A useful first prototype would install, update, and roll back one portable application and one VST3 from a signed test catalog on both platforms. This would exercise the two most different installation workflows before expanding the library.
