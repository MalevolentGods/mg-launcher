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
        "second_component_recovery_is_guarded_and_repeatable",
        "late_ownership_conflicts_stop_moves_and_reversal",
      ],
    ],
    [
      "vst3-helper",
      "ownership",
      [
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
