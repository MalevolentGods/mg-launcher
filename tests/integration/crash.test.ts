import { execFileSync } from "node:child_process";
import { test } from "node:test";
import assert from "node:assert/strict";

test("journal recovery, conflicting claims and lost fixture helper replies", () => {
  for (const [pkg, suite, names] of [
    [
      "manager",
      "foundation",
      [
        "altered_stage_or_foreign_live_never_replaced",
        "unsafe_archives",
        "reverse_after_every_crash",
        "second_component_recovery_is_guarded_and_repeatable",
        "late_ownership_conflicts_stop_moves_and_reversal",
        "declined_authority_blocks_moves_until_reauthorized",
      ],
    ],
    [
      "vst3-helper",
      "ownership",
      [
        "linked_ledger_never_initializes_a_neighbor",
        "shared_slot_cannot_be_claimed_under_another_class",
        "rollback_requires_exact_previous_state_and_retires_the_nonce",
        "confirmed_removal_releases_only_the_current_slot_and_prevents_replay",
        "rejects_replay_and_preserves_pending_receipts",
        "lost_acknowledgement_is_read_only_and_bound_to_current_claim",
      ],
    ],
  ] as const) {
    const log = execFileSync(
      "cargo",
      [
        "test",
        "--manifest-path",
        "src-tauri/Cargo.toml",
        "--locked",
        "-p",
        pkg,
        "--test",
        suite,
      ],
      { encoding: "utf8" },
    );
    for (const name of names) assert.ok(log.includes(name + " ... ok"), name);
  }
});
