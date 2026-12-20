import { updater } from "./updater.ts";
import { execFileSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  readFileSync,
  writeFileSync,
  mkdtempSync,
  readdirSync,
} from "node:fs";
import { audio } from "./audio.ts";
import { tmpdir } from "node:os";
import { join, relative, resolve } from "node:path";
import { zipSync, type Zippable } from "fflate";
import { sha, vectors, type Packages } from "./catalog.ts";

export const output = resolve("artifacts/fixtures");
export const target =
  process.platform === "darwin" ? "darwin-aarch64" : "windows-x86_64";
export function pack(root: string, dir: string, exe: string, asset: string) {
  const files: Zippable = {};
  let unpackedBytes = 0;
  const entries = readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile())
    .map((f) => {
      const full = join(f.parentPath, f.name);
      const path = relative(root, full).replaceAll("\\", "/");
      const data = readFileSync(full);
      unpackedBytes += data.length;
      files["payload/" + path] = [
        data,
        { os: 3, attrs: (full === exe ? 0o100755 : 0o100644) * 65536 },
      ];
      return {
        path,
        type: "file",
        size: data.length,
        sha256: sha(data),
        executable: full === exe,
      };
    });
  const inv = Buffer.from(JSON.stringify({ entries }));
  const archive = Buffer.from(
    zipSync(
      { "inventory.json": inv, ...files },
      { level: 0, mtime: new Date(2026, 0, 1) },
    ),
  );
  const result = {
    inventorySha256: sha(inv),
    unpackedBytes,
    fileCount: entries.length,
    archiveSha256: sha(archive),
  };
  writeFileSync(join(output, asset), archive);
  return result;
}
export function portable() {
  const mac = process.platform === "darwin";
  if (!(
    (mac && process.arch === "arm64") ||
    (process.platform === "win32" && process.arch === "x64")
  ))
    throw Error("Unsupported fixture target");
  mkdirSync(output, { recursive: true });
  const manifest: Record<
    string,
    {
      inventorySha256: string;
      unpackedBytes: number;
      fileCount: number;
      archiveSha256: string;
    }
  > = {};
  for (const name of ["Score", "Utility"])
    for (const n of [1, 2, 3]) {
      const version = n + ".0.0";
      const root = mkdtempSync(join(tmpdir(), "mg-pilot-"));
      const dir = join(root, name + (mac ? ".app" : "-bin"));
      const bin = mac ? join(dir, "Contents/MacOS") : dir;
      mkdirSync(bin, { recursive: true });
      const exe = join(bin, name + (mac ? "" : ".exe"));
      execFileSync(
        "rustc",
        [
          "--edition",
          "2024",
          "-C",
          "strip=symbols",
          "-O",
          "tests/fixtures/pilot.rs",
          "-o",
          exe,
        ],
        { env: { ...process.env, MG_PILOT: name, MG_VERSION: version } },
      );
      if (mac) {
        writeFileSync(
          join(dir, "Contents/Info.plist"),
          `<plist version="1.0"><dict><key>CFBundleExecutable</key><string>${name}</string><key>CFBundleIdentifier</key><string>com.malevolentgods.fixture.${name.toLowerCase()}</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleVersion</key><string>${version}</string><key>CFBundleShortVersionString</key><string>${version}</string></dict></plist>`,
        );
        execFileSync("/usr/bin/codesign", [
          "--force",
          "--sign",
          "-",
          "--timestamp=none",
          dir,
        ]);
        execFileSync("/usr/bin/codesign", ["--verify", "--strict", dir]);
      }
      const asset =
        ["fixture-" + name.toLowerCase(), n, "portable", target].join("-") +
        ".zip";
      manifest[asset] = pack(root, dir, exe, asset);
      for (const expected of [1, name === "Score" ? 2 : 0]) {
        const observed = execFileSync(exe, [], {
          env: { ...process.env, MG_TEST_PROBE: "1" },
        })
          .toString()
          .trim();
        if (observed !== [name, version, expected].join(" "))
          throw Error("Independent probe failed");
        console.log(observed);
      }
    }
  Object.assign(manifest, audio(output, target, pack));
  writeFileSync(join(output, "manifest.json"), JSON.stringify(manifest));
}
export function packages(): Packages {
  const manifest: Packages = JSON.parse(
    readFileSync(join(output, "manifest.json"), "utf8"),
  );
  for (const [name, entry] of Object.entries(manifest)) {
    if (
      !/^fixture-(score|utility|gain)-[123]-(portable|docs|vst3|presets)-(darwin-aarch64|windows-x86_64)\.zip$/.test(
        name,
      )
    )
      throw Error("Invalid fixture name");
    entry.data = readFileSync(join(output, name));
    if (sha(entry.data) !== entry.archiveSha256)
      throw Error("Changed fixture archive");
  }
  return manifest;
}
if (
  import.meta.main &&
  !(
    process.argv.includes("--reuse") &&
    existsSync(join(output, "manifest.json"))
  )
) {
  portable();
  const files = packages();
  for (const version of [1, 2, 3])
    writeFileSync(
      join(output, "catalog-" + version + ".json"),
      JSON.stringify(vectors(version, undefined, false, files).valid),
    );
}
if (import.meta.main) updater(output);
