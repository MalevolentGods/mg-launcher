import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import type { pack } from "./portable.ts";

// Build under artifacts or in an isolated temp directory. No scan roots or host APIs.
export function audio(output: string, target: string, packageDir: typeof pack) {
  if (resolve(output) !== resolve("artifacts/fixtures"))
    throw Error("Fixture output only");
  const mac = target === "darwin-aarch64";
  const crate = resolve("tests/fixtures/gain");
  const assets: Record<string, ReturnType<typeof pack>> = {};
  for (const n of [1, 2, 3]) {
    const version = n + ".0.0";
    execFileSync("cargo", ["build", "--locked", "--release"], {
      cwd: crate,
      env: { ...process.env, MG_GAIN_VERSION: version },
    });
    const build = join(crate, "target", "release");
    for (const role of ["vst3", "portable", "presets", "docs"]) {
      const root = mkdtempSync(join(tmpdir(), "mg-audio-"));
      const vst = role === "vst3";
      const dir = join(
        root,
        vst
          ? "Gain.vst3"
          : role === "portable"
            ? mac
              ? "Gain.app"
              : "Gain-bin"
            : "Gain-" + role,
      );
      mkdirSync(dir);
      let binary = "";
      if (vst || role === "portable") {
        const bin = mac
          ? join(dir, "Contents", "MacOS")
          : vst
            ? join(dir, "Contents", "x86_64-win")
            : dir;
        mkdirSync(bin, { recursive: true });
        binary = join(bin, mac ? "Gain" : vst ? "Gain.vst3" : "Gain.exe");
        copyFileSync(
          join(
            build,
            vst
              ? mac
                ? "libmg_fixture_gain.dylib"
                : "mg_fixture_gain.dll"
              : "mg-gain-probe" + (mac ? "" : ".exe"),
          ),
          binary,
        );
        if (vst) {
          const resources = join(dir, "Contents", "Resources");
          mkdirSync(resources, { recursive: true });
          copyFileSync(
            join(crate, "LICENSE-MIT"),
            join(resources, "LICENSE-MIT"),
          );
        }
        if (mac) {
          writeFileSync(
            join(dir, "Contents", "Info.plist"),
            `<plist version="1.0"><dict><key>CFBundleExecutable</key><string>Gain</string><key>CFBundleIdentifier</key><string>com.malevolentgods.fixture.gain.${role}</string><key>CFBundlePackageType</key><string>${vst ? "BNDL" : "APPL"}</string><key>CFBundleVersion</key><string>${version}</string><key>CFBundleShortVersionString</key><string>${version}</string></dict></plist>`,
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
        if (!vst) {
          const result = execFileSync(binary, ["1", "-0.5"]).toString().trim();
          if (result !== "Fixture Gain " + version + " [0.5, -0.25]")
            throw Error("Gain probe failed");
          console.log(result);
        }
      } else if (role === "presets") {
        writeFileSync(
          join(dir, "Half.json"),
          JSON.stringify({ version, gain: 0.5 }),
        );
        writeFileSync(
          join(dir, "Unity.json"),
          JSON.stringify({ version, gain: 1 }),
        );
      } else
        writeFileSync(
          join(dir, "Guide.txt"),
          "Fixture Gain " +
            version +
            "\nUse a gain of 0.5 to halve the sample amplitude.\n",
        );
      const asset = ["fixture-gain", n, role, target].join("-") + ".zip";
      assets[asset] = packageDir(root, dir, binary, asset);
    }
  }
  return assets;
}
