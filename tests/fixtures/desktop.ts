import { mkdirSync, copyFileSync, writeFileSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { join } from "node:path";

const config = readFileSync("src-tauri/tauri.fixtures.conf.json", "utf8");
execFileSync(
  "cargo",
  [
    "build",
    "--manifest-path",
    "src-tauri/Cargo.toml",
    "--locked",
    "--features",
    "fixtures,custom-protocol",
  ],
  { env: { ...process.env, TAURI_CONFIG: config }, stdio: "inherit" },
);
const dir = "artifacts/desktop";
mkdirSync(dir, { recursive: true });
if (process.platform === "darwin") {
  const app = join(dir, "MG Launcher Fixtures.app");
  const contents = join(app, "Contents");
  for (const sub of ["MacOS", "Resources"])
    mkdirSync(join(contents, sub), { recursive: true });
  copyFileSync(
    "src-tauri/target/debug/mg-launcher",
    join(contents, "MacOS/mg-launcher"),
  );
  copyFileSync(
    "src-tauri/icons/icon.icns",
    join(contents, "Resources/icon.icns"),
  );
  writeFileSync(
    join(contents, "Info.plist"),
    `<plist version="1.0"><dict>
 <key>CFBundleName</key><string>MG Launcher Fixtures</string>
 <key>CFBundleIdentifier</key><string>${JSON.parse(config).identifier}</string>
 <key>CFBundleShortVersionString</key><string>0.1.0</string>
 <key>CFBundleVersion</key><string>1</string>
 <key>CFBundleExecutable</key><string>mg-launcher</string>
 <key>CFBundleIconFile</key><string>icon.icns</string>
 <key>CFBundlePackageType</key><string>APPL</string>
 <key>LSMinimumSystemVersion</key><string>14.0</string>
 </dict></plist>`,
  );
  execFileSync("/usr/bin/codesign", ["--force", "--sign", "-", app]);
  execFileSync("/usr/bin/codesign", ["--verify", "--strict", app]);
} else if (process.platform === "win32") {
  copyFileSync(
    "src-tauri/target/debug/mg-launcher.exe",
    join(dir, "MG Launcher Fixtures.exe"),
  );
}
