<!--
Sync Impact Report
Version change: unversioned scaffold → 1.0.0
Modified principles: none. Initial principles added:
I. Account-free access and offline use
II. Explicit authority boundaries
III. Component-based installation
IV. Verified distribution
V. Recoverable changes and user control
Added sections: Core Principles, Architecture and Platform Scope, Release Evidence, Governance
Removed sections: none
Deferred TODOs: none
Remove this review report before committing.
-->
# MG Launcher Constitution

## Core Principles

### I. Account-free access and offline use

Discovery, installation, updates, and repair MUST work without user accounts, tokens, or a
login service. The launcher MUST retain local installation records and the last verified
catalog, show when refresh fails, and allow offline use of installed products. Games and
applications MUST run independently of the launcher. Plugins MUST load in their hosts with
the launcher closed. A distribution outage must never lock users out of installed software.

### II. Explicit authority boundaries

The interface MUST request operations by product and component ID through narrowly scoped
native commands. The native application manager MUST validate requests, resolve destinations,
and control installation state, filesystem changes, and process launches. The distribution
provider MUST isolate catalog retrieval and artifact transport from installer logic.
Neither the interface nor catalog data may supply arbitrary commands to execute. These
boundaries keep a change of hosting provider independent of installation and launch policy.

### III. Component-based installation

Games, applications, and audio plugins MUST share a product, release, and component model.
The manager MUST select installers by component format and builds by platform and architecture.
It MUST show compatibility, destinations, disk requirements, and any need for elevated access
before installation. It MUST remember component selections and update only installed components
and required dependencies. New optional components require explicit selection. This allows a
single audio product to ship a standalone app, VST3, and presets without forcing a user to
install all three.

### IV. Verified distribution

The publisher MUST sign the catalog and keep signing secrets out of clients and public assets.
The manager MUST verify the signature against a trusted public key before accepting catalog
data and verify each final artifact against its signed SHA-256 digest before extraction.
It MUST reject invalid metadata, incompatible artifacts, and archive paths or links escaping
the staging area. Installers MUST write only to approved destinations. Launcher updates MUST
use a separate signed update mechanism. A compromised download location alone must never
authorize executable code.

### V. Recoverable changes and user control

The manager MUST respect version pins, require approval for plugin updates by default, and
offer rollback. It MUST defer replacement when a product is running or safe plugin replacement
is uncertain. It MUST never force a DAW to quit and MUST explain any required restart or rescan.

The manager MUST stage and validate files, record pending operations durably, and retain a
recoverable previous installation before replacement. It MUST verify the complete selected
component set before committing new installation records. After interruption it MUST reconcile
files and records on restart or restore the previous consistent state. Repair, rollback, and
uninstall MUST change only managed files and preserve projects, saves, preferences, and user
presets. An update must never put a user's creative work at risk.

## Architecture and Platform Scope

The initial release MUST support Windows and macOS, portable games and applications, VST3
bundles in host-discoverable locations, and managed content. Additional formats and providers
MUST follow the same authority, integrity, and recovery rules.

The baseline from PROPOSAL.md uses Tauri 2, React and TypeScript, a Rust application manager,
SQLite for durable local state, and Tauri Updater for the launcher. GitHub Actions publishes
public GitHub Releases and a signed catalog on GitHub Pages. Publishing MUST verify anonymous
access to final assets before advertising a release. Source repositories may remain private.

A plan changing a baseline tool MUST document the reason, migration impact, and equivalent
validation. Changing a tool alone does not require amending a principle.

## Release Evidence

Each release MUST identify supported OS versions, architectures, DAWs, pilot products, signing
responsibilities, and rollback retention. Release evidence MUST include the following checks.

- Automate rejection of invalid signatures, altered downloads, incompatible builds, and unsafe
  archive entries. Verify that the existing installation remains usable.
- Exercise interrupted downloads, failed component replacement, restart recovery, repair,
  rollback, and uninstall. Verify local records and preservation of user-created files.
- On Windows and macOS, demonstrate account-free installation and offline launch of a game and
  an application. Load a VST3 in a supported DAW with the launcher closed. Verify component
  selection, pinning, deferred updates during use, and successful replacement after host exit.
- Demonstrate a signed launcher self-update without changing installed product versions.

Record the build, environment, expected outcome, actual outcome, and unresolved failures.
Missing or failing required checks MUST block release until resolved.

## Governance

This constitution governs project specifications, plans, implementation, and release decisions.
Each plan MUST map affected principles to checks. Reviewers MUST verify compliance and record
evidence or identify gaps before merge. A conflicting change requires revision or an approved
amendment before adoption.

An amendment MUST describe the rationale, affected principles, compatibility consequences,
migration steps, and validation changes. A project maintainer MUST approve it and record the
new version and amendment date. Preserve the original ratification date.

Increment the major version for incompatible rule changes or principle removals, the minor
version for new principles or materially expanded guidance, and the patch version for
clarifications that leave obligations unchanged.

**Version**: 1.0.0 | **Ratified**: 2026-12-19 | **Last Amended**: 2026-12-19
