import { execFileSync } from "node:child_process";

export function pixelCounts(pairs: string[][]) {
  const counts: [number, number][] = JSON.parse(
    execFileSync(
      "cargo",
      [
        "run",
        "--offline",
        "--quiet",
        "--locked",
        "--manifest-path",
        "src-tauri/Cargo.toml",
        "--release",
        "-p",
        "catalog",
        "--example",
        "review_diff",
      ],
      {
        encoding: "utf8",
        input: JSON.stringify(pairs),
      },
    ),
  );
  return counts;
}
