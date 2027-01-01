# MG Launcher

Use [the latest release](https://github.com/MalevolentGods/mg-launcher/releases) for Apple Silicon on macOS 14 or later or Windows 11 x64 with WebView2. Follow the [download verification instructions](https://github.com/MalevolentGods/mg-catalog#verifying-preview-downloads). The Mac app has an ad hoc signature. Neither package has verified publisher signing. Follow your device policies if installation is blocked.

On macOS, extract the ZIP and put **MG Launcher Preview.app** in Applications. Keep the original bundle name so updates can replace it. On Windows, use the per-user setup program and launch from Start. The app name still includes “Preview” so existing installations can upgrade in place. Everyone gets the same catalog, features and launcher updates.

## Find and install products

Use **Discover** to browse games, standalone applications and VST3 plugins. Select a title for details. Search and filters work together. **Favorite** saves a title for later. **Library** lists installed products. To see uninstalled favorites, use Discover.

Choose the version, select **Install** and review the unsigned build warning. Only accept software you trust. Prereleases require a separate opt-in per product. A gray card explains when a product has no compatible release. If a refresh fails, the last verified catalog stays available. Check **Settings** for the status of each catalog.

Select **Applications** in Discover or Library to find standalone software. Choose **Launch** to open an installed application. Applications share the games catalog and use the same download, verification, repair and update controls. MG Connect multiplayer controls only appear on eligible games.

## MG Connect and online play

Choose **MG Connect** in the top bar to sign in, create an account or reset your password. You can do this before installing a game. If the launcher has no verified games catalog yet, choose **Refresh catalog**.

**Keep me signed in** is selected by default. Open **MG Connect** to sign out. Choose **Manage profile** to see when the session expires or change your display name. On the original service, sign-in lasts up to 12 hours and can end earlier if the service restarts. **Session saved** means the launcher will confirm it when you host. On the updated service, a new remembered sign-in lasts up to 30 days and the launcher checks it in the background at startup. Reopening the launcher never extends either deadline. Uncheck the box on a shared computer.

Open **MG Connect** from any page to copy your friend ID, add a friend by ID or respond to requests. **New** means a friend request or game invitation is waiting. To remove a friend, choose **…** beside their name and select **Remove friend**.

For a **Dan’s Grove** invitation, choose **Join** and load your Grove. If the game isn’t installed, **View game** opens its page so you can review the installation. If you’re already hosting a Grove, open **MG Connect** and choose **Invite** beside a friend.

On a compatible installation of **Dan’s Grove**, choose **Host online** after signing in, then open Party with **P** to host and copy your invite. To join, choose **Play online** when signed in or **Join by invite** as a guest and enter the code in Party. **Play** always starts a local game.

On a compatible installation of **Heavy Ordnance**, sign in and choose **Host online** to open a private battle lobby. Select **Copy invite** and share the code privately. Guests can choose **Join by invite** or **Play online** on the card, or **Play Online** in the game. Up to eight people can join including the host and spectators. If you disconnect, rejoin with the same code on the same device within two minutes to reclaim your tank. Leaving deliberately releases your seat. The session ends when the host leaves.

If a check fails, open MG Connect and choose **Retry**. You can still play locally or join by invite. If the session has expired, choose **Sign in again** to host.

## Downloads and recovery

**Downloads** shows progress, queued work and recent results. Two transfers can run at once. Pause or cancel a transfer, resume it later, or retry a failed item. Verification and replacement must finish before another change. If approval expires or the release changes, cancel the old job and review the build again.

Close the game, application or plugin host before changing installed files. Use **Show folder** to inspect the installation and **Verify** to check it. When a local package is available, **Repair** can restore missing files. Changed or extra files block repair. Preserve personal files before resolving a conflict. If recovery pauses, close any application using the files and choose **Retry recovery** in Downloads, even if the product has disappeared from the catalog.

If an update or uninstall reports an unexpected installation folder, move the folder shown in the message outside the installation and retry. You can still launch a verified game or application if the extra folder is empty.

## Updates and rollback

Back up saves, projects and presets before changing versions. Older builds may not read newer data. Select an older published release for an online rollback. **Restore … offline** uses a retained local backup and can work after a release disappears. If the installed game or application is damaged, offline restore keeps the old files in a separate recovery folder and shows its path. Older installations may have no saved archive. You can still launch or uninstall verified games and applications.

**Update all** includes eligible stable updates across filters. Review each selection and check individual results in Downloads. **Skip** excludes that build from batch and automatic updates. Choose **Allow** to include it again.

To keep a game or application current, select **Automatically update stable releases** on its card or in Settings. If an automatic update is deferred, check the message on the product card. Rolling back or restoring a game or application selects **Pin installed version**. Clear that setting when you're ready to update again.

## VST3 plugins

Close your DAW and plugin scanners. Check **Installation details** before installing. **Adopt** lets MG Launcher manage and remove a matching existing copy. Resolve duplicate or modified copies first. System-wide plugins stay unmanaged.

The per-user folders are `~/Library/Audio/Plug-Ins/VST3` on macOS and `%LOCALAPPDATA%\Programs\Common\VST3` on Windows. Enable the folder in your host if needed, then rescan or restart the host. In **Manage**, pin a version, enable automatic updates, restore a backup or uninstall. Automatic updates require approval for the exact stable build and platform. Restoring a backup pins that version.

## Update MG Launcher

The launcher checks at startup and every six hours. Use **Settings → Check for launcher updates** to check again, including after choosing **Later**. Read the notes and choose **Update and restart**. The launcher pauses queued transfers and waits for active file changes. Resume paused work in Downloads after restart. If the offer changed, check again and review the new release.
