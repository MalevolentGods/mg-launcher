import { test } from "node:test";
import { execFileSync } from "node:child_process";
import assert from "node:assert/strict";

test("signed publication, registration history, key overlap, archive validation and anonymous asset failures", () => {
  const groups = [
    [
      "publisher",
      ["--test", "reconcile"],
      [
        "source_and_history",
        "changes_rotation_and_emergency_withdrawal",
        "overlapping_signers_and_signed_invalid_artifacts",
      ],
    ],
    [
      "provider",
      ["--lib", "expired_redirect"],
      ["expired_redirect_restarts_at_original_anonymous_asset"],
    ],
    [
      "catalog",
      ["--test", "vectors"],
      [
        "authenticates_before_decode",
        "validates_dependencies_totals_and_retained_identities",
      ],
    ],
  ] as const;
  for (const [pkg, flags, cases] of groups) {
    const result = execFileSync(
      "cargo",
      [
        "test",
        "--locked",
        "--manifest-path",
        "src-tauri/Cargo.toml",
        "-p",
        pkg,
        ...flags,
      ],
      { encoding: "utf8" },
    );
    for (const name of cases)
      assert.ok(result.includes(name + " ... ok"), name);
  }
});
