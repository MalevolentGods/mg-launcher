# MG Launcher pilot register

> The [developer preview](developer-preview.md) has a separate live game catalog. The fixture and production qualification notes below apply to the original release path.

Development uses the following synthetic identities. They are reserved for isolated
testing and cannot be promoted to published product IDs. These entries describe
planned fixtures. No existing project or binary has been authorized for distribution.

| Fixture ID | Behavior to exercise | Versions |
| --- | --- | --- |
| `fixture-score` | Portable game with a persistent score | 1.0.0, 2.0.0, 3.0.0 |
| `fixture-utility` | Standalone utility with a saved preference | 1.0.0, 2.0.0, 3.0.0 |
| `fixture-gain` | VST3 gain effect, standalone app, factory presets and documentation | 1.0.0, 2.0.0, 3.0.0 |

The native integration profile uses distinct `native-score`, `native-utility` and
`native-gain` IDs, a separate signing identity and a unique VST3 class ID stable
across its versions. Record actual class IDs, native signer identities and approved
test locations before native runs. The fixture profile cannot use native locations.

Plugin work is limited to isolated fixtures until approvals are recorded. The
fixture Gain processor uses `4D47544553544741494E303030303031` for all three
versions. Reserve a different ID for the native pilot. Neither machine has an
approved test signer, disposable account or test location on record.

## Native test approvals

The register tracks public references only. Each decision covers the test signer,
disposable account, allowed discovery and recovery locations, and distinct native
class ID. Keep the scope unapproved until its evidence is reviewed.

| Scope | Test environment | Current authorization |
| --- | --- | --- |
| Mac native pilot | Apple Silicon with OpenStudio and REAPER | Unapproved |
| Windows native pilot | Zeus with Ableton Live | Unapproved |

## Public release inputs

| Scope | Responsible role | Current authorization |
| --- | --- | --- |
| Game | Game maintainer | Unapproved |
| Utility | Application maintainer | Unapproved |
| Audio product | Plugin maintainer | Unapproved |
| Catalog registration and signing | Catalog maintainer | Unassigned |
| Launcher binary and updater signing | Launcher maintainer | Unassigned |

Before enabling any public workflow, record each real product ID, owner/name and
numeric repository ID, redistribution approval reference, named responsible signer,
approved public key IDs and platform identities. Record the separate catalog and
launcher repositories, signing owners and public trust roots as well. Never record
private keys here. A missing entry keeps live publication and release qualification
blocked. Synthetic rehearsal can proceed independently.

## Evidence and retention

- Target Windows 11 x64 with Ableton Live and macOS 14+ Apple Silicon with OpenStudio.
  The local REAPER evaluation covers discovery, insertion, playback and bypass only.
- Retain all eligible public stable versions online. Keep one verified local backup
  after a healthy version change. A damaged source never replaces it.
- Require the signed candidate pair and platform results in the
  [qualification guide](../../specs/001-mg-launcher/quickstart.md).
