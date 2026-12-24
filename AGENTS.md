# MG Launcher

## Build and run

Work from the repository root. Use the Node version in `.nvmrc`, npm from
`package.json` → `engines`, and Rust from `rust-toolchain.toml`. See
[development setup](docs/development.md) for local tool paths and SDKs.
Run general checks on the Mac and use Zeus for Windows-specific checks.

```sh
rustup show active-toolchain
npm ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml
```

- **Live launcher** — Use `npm run dev:launcher` after quitting the installed
  app. Both share the library lock, real installation paths and saved update
  preferences. Startup can reconcile pending work and apply automatic updates.
- **Shipping UI** — `index.html` loads `src/main.tsx` → `src/App.tsx`.
  Games and plugins share `src/Shell.tsx`, the catalog in `src/bridge/` and
  `src/views/ProductCard.tsx`. Make live UI changes here. `npm run build`
  type-checks and emits the renderer in `dist/`. Use Tauri for native IPC.
- **Isolated fixtures** — Start `npm run fixtures:serve`, then run
  `npm run dev:fixtures` in another terminal. Vite's fixtures mode selects
  `src/fixtures.tsx` → `src/FixtureLibrary.tsx` at build time.
  `npm run build:fixture-ui` writes to `artifacts/fixture-ui/`. Keep fixture
  commands, assets and profiles separate from the shipped app. Exercise live
  card behavior with mocked desktop calls in `tests/desktop/`.

## Validate changes

```sh
npm run check
npm test
npm run build
```

Catalog changes arrive asynchronously. Wait for the resulting UI in tests
before interacting with it. For the full platform-specific checks follow
[Locked desktop checks](.github/workflows/check.yml), including the fixture
build, feature audit and separate Rust tests for `fixtures` and `preview`.
The workspace build with `custom-protocol` checks compilation. Use the
packaging commands below to produce installable release builds.

## Package and release

Releases use **vMAJOR.MINOR.PATCH**. The legacy `preview` Cargo feature,
script names, Tauri overlay and “MG Launcher Preview” bundle name still
identify the distributed app. Preserve the app identifier, updater keys,
library location and per-user installer so existing installations upgrade
in place.

| Target | Command | Output |
| --- | --- | --- |
| Apple Silicon macOS | `npm run build:preview` | App bundle under `src-tauri/target/release/bundle/macos/` |
| Windows x64 MSVC | `npm run build:preview:windows` | NSIS installer under `src-tauri/target/release/bundle/nsis/` |

Run `node --test tests/integration/release-boundary.test.ts` and
`npm run audit:launcher` after packaging, before another Cargo build can
replace the executable.

For an explicitly requested release, follow the
[release procedure](docs/release/developer-preview.md) on the signing Mac.

1. Start on clean, current `main`. Check `cz bump --dry-run`. Commitizen uses
   conventional commits and `.cz.toml`. Its hook in `distribution/preview/bump.py`
   synchronizes `src-tauri/tauri.preview.conf.json` with the new tag. The
   base Tauri config and npm package version serve development builds.
2. With signing keys outside the checkout, run
   `python3 distribution/preview/release.py --notes "Release notes"`.
   This bumps the version and pushes main and the tag atomically.
   [Build launcher release](.github/workflows/preview.yml) checks the tag
   against the overlay and builds unsigned artifacts for both platforms.
3. The script signs and tests locally, publishes a regular GitHub release
   marked Latest, verifies downloads and updates the signed Pages notice.
   `--stage-only` still pushes and builds the tag, stopping before public
   upload. Preserve `artifacts/v<VERSION>/` and use `--resume` with the same
   notes at the pushed tag to finish without a second bump.
