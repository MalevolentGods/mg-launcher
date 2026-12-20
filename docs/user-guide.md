# MG Launcher fixture guide

This build uses a disposable local profile. The software and test updates come
from the local fixture service. Follow [development setup](development.md)
before starting. Leave the service open for downloads.

## Install and launch

1. Open **Discover** or search **Library**. Favorites, category and the Installed
   and Updates filters combine. Open a product to read its release notes.
2. For Gain, select its parts. VST3 is required. Presets are initially checked.
   The standalone program and guide are optional. Leave your personal projects
   and presets outside these temporary directories.
3. Choose **Install** and check the paths and space estimate before **Confirm**.
   A different portable directory applies to that installation. **Settings**
   changes the default for future installations.
4. Choose **Play** for Score, **Launch** for Utility or the optional Gain
   standalone probe. These tiny console probes may exit without a visible window.
   Use **Manage** to add or remove Gain components at the installed version.

The plugin folder shown in **Settings** is a simulated destination. Keep it
out of all DAW scan paths. No host should rescan this build. For a future
approved native test, use the disposable account and verify the selected
folder in Settings. Close sessions voluntarily before changing versions.
After installation, enable the matching system or custom VST3 location in
the host, refresh its plugin list and verify the loaded path and version
before testing a disposable project.

## Change versions

Updates start in manual mode. **Update** opens a preview. Review it and
confirm once. **Update automatically** opts in one installed product.
**Pin current version** suspends automatic changes until unpinned. A pin
does not change the saved automatic preference. **Awaiting approval** means
a simulated destination change requires review. **Cancel** declines that
version. A manual update or switching automatic updates off and on permits
another attempt.

**Restore local backup** works offline. **Online** entries require the
service. A restore pins its destination. A healthy outgoing version becomes
the next backup, so a newer local return is possible. Damaged files never
replace the last good backup. **Check launcher** in Settings rehearses
a separate update using signed text. The executable remains unchanged.

## Recover or remove

Open **Downloads** for each transfer's controls. Pausing preserves verified
progress where possible. **Resume** checks the saved bytes and the server's
version of the file. If either changed, the launcher can restart the download.
A transfer paused in the earlier database-only build restarts once on resume.
After a failed part, **Retry** checks the catalog again and can reuse the
verified parts. Earlier attempts stay in the same download's history.
Cancel is unavailable during file replacement. If the service is unavailable,
restart it, refresh the catalog and retry. A changed selection or release
requires a new preview.

For **Recovery paused**, reconnect the original folder or clear the simulated
busy condition and choose **Retry**. Recovery may restore the prior state.
Check the product before requesting another change. Keep the journal, profile
and backup intact.

Use **Verify** to inspect managed files. **Repair** restores the same version.
If that version is unavailable, review and confirm the eligible local backup
separately. **Uninstall** removes managed files, the local backup and version
pin. Favorites and update preferences remain. Unknown files can prevent an
operation if they conflict with owned paths. Preserve those files separately
before trying again. Temporary fixture storage can be reclaimed by the OS.
