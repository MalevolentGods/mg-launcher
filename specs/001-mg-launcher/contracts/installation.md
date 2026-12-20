# Native installation and recovery contract

Implements FR-005 through FR-014 and FR-016. All operations use the
[local model](../data-model.md) and [signed inventory](distribution.md).

## Approved destinations

| Component | Windows 11 x64 | macOS 14+ Apple Silicon |
| --- | --- | --- |
| Game or standalone | Selected library, owned product directory and declared x64 executable | Selected library, owned product directory and signed .app containing arm64 |
| VST3 per user | `%LOCALAPPDATA%/Programs/Common/VST3` where the host scans it | `~/Library/Audio/Plug-Ins/VST3` where the host scans it |
| VST3 system | `%CommonProgramFiles%/VST3` using x64 known folder | `/Library/Audio/Plug-Ins/VST3` |
| Content | Product-specific managed data below local application data | Product-specific managed data below user Application Support |

Use the host-discoverable scope. Explain Live's system folder setting or explicit custom
location. Show actual resolved paths, including any product-specific factory preset
subfolder. Only offer locations the product can read. Keep user presets separate.
Validate the Mac bundle executable under `Contents/MacOS` and the Windows bundle under
`Contents/x86_64-win`. Reject duplicate VST3 class IDs or unmanaged copies shadowing
the same plugin in known search roots. Never adopt, move or delete someone else's plugin.
Put staging, transfers and backups outside scanned folders and application bundles.

## Privilege and busy checks

- For system VST3 changes, request elevation for a signed, short-lived native helper only.
  Use Windows UAC or macOS ServiceManagement authorization. Authenticate the caller and
  bind a single request to its authenticated OS principal, nonce, action and generation.
  The helper derives the fixed destination, verifies signed evidence and copies into
  protected staging before rechecking inventory. Refuse arbitrary paths, commands,
  unowned targets and stale requests. Record privileged changes in a protected journal.
  A denial leaves the live installation unchanged. Reconciliation can request consent again.
- Serialize mutations per product and overlapping destination across processes. Recheck
  ownership, running programs, host processes, scanners and loaded files immediately
  before each move, including repair, rollback, recovery and removal. On Windows register
  actual files with Restart Manager. On Mac use running-application observation plus
  a bounded, fixed-argument system open-file probe on resolved binaries. Never rely
  solely on a lock, a process name or the launcher's own process list.
- Treat positive results, conflicting signals, inadequate visibility, inaccessible
  shared sessions or probe failures as busy. Identify the host or obstruction and
  offer Retry. Never kill a process. Test against a real open project and a racing
  launch. If a host appears mid-change, hold recovery until safe. Operating systems
  cannot guarantee exclusion of all external launches across multiple file moves.

## Preflight and staging

1. Verify latest accepted policy and catalog, exact build, dependencies, available
   volume identity and permissions. Show download bytes and additional peak space
   by volume. Reserve remaining transfer bytes, staging output, any assembly copies,
   recovery copies requiring extra allocation and filesystem overhead. Existing
   installations and retained backups already occupy space. Do not credit future
   deletions. Recheck free space before expansion and replacement.
2. Resolve native roots through trusted directory handles. Reject traversal, absolute
   paths, device names, alternate streams, case or Unicode collisions, reparse points,
   hard links, conflicting owners, special files and writes through links. Recheck
   resolved ancestors during each operation. For Mac framework links only, validate
   the complete acyclic relative chain within the same signed bundle and create last.
3. The provider returns transport bytes, offsets and validators only. The native manager
   authenticates the descriptor through the catalog validator, checks part sizes and
   SHA-256 values, then checks the assembled length and SHA-256 before opening the archive.
   Verify the signed inventory digest before unpacking payloads. Bind verification to
   the same private file handle used for extraction. The helper independently repeats
   checks in protected staging. Bound inventory size, path depth, file count
   and output bytes against policy and signed totals. Reject mismatched inventories,
   missing entry points, unexpected files, inappropriate executable flags and incorrect
   architectures. Verify native code identity and platform trust. Never bypass platform
   security or clear quarantine to make a failed build run.
4. Compare the existing ownership list with actual files. Keep unrelated neighbors
   in place. Preserve unowned files inside a managed directory through a validated
   carry-forward copy or move to the same relative location, without claiming ownership.
   Stop on collisions or if doing so would invalidate a signed bundle. On uninstall
   remove only inventoried owned entries and empty owned directories. Never recursively
   delete an installation tree containing unknown files.

## Crash boundaries

| Boundary | Durable action | Restart rule |
| --- | --- | --- |
| Before mutation | Freeze selection and authorization. Verify working generations for backup. For a damaged source use the rescue procedure below. Stage each new root on its destination volume. Record paths, volume IDs, inventories and operation ID. | No active file changed. Reauthorize or discard owned staging. |
| Each move | Flush intent, move old entries to private recovery, flush affected directories where supported, move staged entries into place, record observations. Repeat in stable order. | Inspect original, staged and recovery contents even if no completion flag exists. Reverse uncommitted moves in reverse order using identities and hashes. |
| Complete set | Verify the live set and preserved personal files. Commit active generation, backup reference, pin, operation and ownership together in SQLite. | The durable commit selects the authoritative set. A committed change resumes cleanup. Earlier interruption restores the pre-change state. |
| Cleanup | Finalize helper receipt and discard only superseded, proven owned recovery data. | Idempotently finish cleanup. A second restart must produce identical records. |

For shared files the helper retains its recovery set and machine lock record until a
matching commit acknowledgement is reconciled. It never trusts a client-supplied
deletion list. If the owner database or volume is unavailable, block affected changes,
explain how to resume and keep both sets. A failed initial install returns to absent.
When recovery is blocked, retain the journal and copies, keep the affected product
unavailable, report the cause and offer Retry. Recheck the volume, ownership, host use
and consent on retry. Reversing uncommitted changes restores the exact pre-state and
never installs a new copy of a withdrawn release. Never silently overwrite ambiguous
or foreign data. Log the operation ID, phase and safe reason for support.

## Backup rotation and damaged-source recovery

- Same-version repair uses matching verified bytes and preserves the backup. For every
  successful version change from a healthy installation, retain exactly the verified
  outgoing generation, even when newer than the restoration target. Keep the previous
  backup until commit. For example, 3 → 2 leaves 3 available for explicit offline
  return, and 2 → 3 then leaves 2. Both restores pin their destination.
- Ordinary updates require a healthy source. If same-version repair cannot obtain eligible
  bytes, offer a separate user-confirmed restore from the good local copy. Verify signed
  evidence, file hashes, compatibility and latest known withdrawals for the **target**.
  A withdrawn damaged source is never used to rebuild software. Without an eligible
  backup, preserve the damaged state and offer retry or confirmed uninstall.
- Stage a copy, never consume the backup. Budget temporary space to retain damaged entries
  privately for undo, keep personal files intact and journal the pre-state as damaged.
  On interruption reverse or finish according to the commit record. A reversal leaves
  the installation damaged with the backup available for retry. On commit pin the restored
  version, keep its independently verified recovery copy and clean up only proven owned
  remnants. Never rotate a damaged generation into the recovery slot.
