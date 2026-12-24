# Release and recovery runbook

For the distributed launcher use the [release procedure](developer-preview.md) and [user guide](../user-guide.md). Use regular `vMAJOR.MINOR.PATCH` tags and retain the existing application ID, bundle path and updater keys. Before publishing, compare fresh and upgraded installations on macOS and Windows. Check the four pages, product actions, preserved preferences, next signed offer and a single installed copy after restart. Stop on any discrepancy.

## Isolated publisher

The following checks exercise disposable packages. See the [pilot register](pilots.md) for
the missing identities and approvals. The local publisher supports `rehearse` and
`export-fixture`. Both use synthetic inputs and have no deployment credentials.

## Local rehearsal

From the checkout with [pinned tools](../development.md), run
`npm run test:distribution`, then `npm run test:journey` and
`npm run audit:fixtures`. Stop the interactive service first. The publisher
checks the three local catalog versions against the fixture registry,
revalidates the current platform's ZIP files, applies the sample withdrawal,
signs a disposable catalog and verifies it in memory. An unexpected release
count, archive failure or changed identity fails the command. Rebuild test
inputs from source and rerun. Never promote these synthetic keys, sample
repositories, class IDs or artifacts.

### Workflow rehearsals

The [product](../../distribution/templates/product/.github/workflows/release.yml)
and [catalog](../../distribution/templates/catalog/.github/workflows/catalog.yml)
templates assume a synthetic checkout of this entire workspace. They are
outside the active workflows directory. Each has a read-only validation job
followed by a fresh checkout of the same commit for rehearsal. Neither job
accepts signing secrets, uploads artifacts or writes to a repository.

`npm run test:product-release` builds and signs fixture descriptors and
checks this machine's archives. Each OS produces independent test data.
The other platform entries are placeholders. Never combine these outputs
or use them as a release. `npm run test:distribution` adds a paged export,
verifies signed releases and checks anonymous history reads on loopback
before replacing an in-memory root. Missing pages, altered bytes and a
bad root signature must leave the prior catalog available.

### Catalog reconciliation checks

The rehearsal reopens the assets for previously listed releases and verifies
their advertised digests. The journey requests all 18 platform archives
over anonymous loopback HTTP. Run it on both platforms to cover both sets.
The test service rejects cookies and authorization headers. No release
contents execute during validation.

The previous verified snapshot supplies the sequence and past withdrawals.
An unchanged listing set keeps its sequence, including when a source
reorders releases. The publisher warns when 10% or less of a size or
page budget remains. If new listings cannot be included, the assembly
test verifies a withdrawal-only snapshot against the last complete set.
The command fails closed on capacity or validation errors. The signing
tests use two public fixture seeds to check rotation. Neither seed is
suitable for deployment.

## Before live activation

1. Record owner approval, redistribution scope, permanent product ID, numeric
   repository ID, owner and name, component roles, platform publishers and
   responsible signers in the register. Review changes independently. Keep
   historical version, release and digest bindings. Refuse ID reuse.
2. Keep platform, product descriptor, catalog and launcher updater signers
   separate. Retain only public key IDs and fingerprints in evidence. Rotate
   by adding a new verification key before signing with it. Ship overlapping
   catalog trust in a signed launcher first. Preserve verification material
   for supported history. Verify both versions before retiring a key.
3. Validate the signed release descriptor against the exact stable tag and
   registration. Verify every advertised asset anonymously on each target,
   including platform identity, ordered parts, inventory and final digest.
   Never execute a downloaded product during publication checks.
4. Reconcile complete pages only. Retain the previous source on a temporary
   failure. Sign a new sequence only for changed content. Publish immutable
   digest-addressed pages and verify anonymous reads before switching roots.
   On overflow keep the last complete root, alert the maintainer and process
   withdrawals independently.
5. For a withdrawal, record the product, version, optional target, reason and
   new sequence. Keep the denial when the source returns. Publish corrected
   bytes under a new version. Confirm that an existing installation remains
   launchable and that restore, repair and queued installs reject denied bytes.
6. Before any launcher upgrade, verify both target signatures, signed versions
   and the higher version number. Require explicit confirmation and settled
   product mutations. Compare products, preferences, backups, queue and
   paths after restart. Stop on any mismatch.

## Support

Follow [safe retry and rollback](../fixture-guide.md) and the
[evidence rules](evidence.md). Record product and component IDs, operation
ID, version, phase, safe reason code and relative report path. Exclude user
paths, credentials, DAW output, projects, signed URLs and profile databases.
If ownership, platform signatures or the original volume cannot be verified,
preserve both generations and escalate to the responsible maintainer.
Follow the [native test plan](../../specs/001-mg-launcher/quickstart.md)
only after the required approvals. Missing evidence blocks release.
