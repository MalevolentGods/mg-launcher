"""Run on the trusted release Mac. GitHub runners only build unsigned artifacts."""
import argparse
import base64
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import time

sys.dont_write_bytecode = True
import package

SOURCE = package.SOURCE
CATALOG = package.CATALOG
DOCS = f"repos/{CATALOG}/contents/docs"
PAGES = "https://malevolentgods.github.io/mg-catalog"
ASSETS = ["MG-Launcher-macOS-arm64.zip", "MG-Launcher-Windows-x64-Setup.exe",
          "MG-Launcher-macOS-arm64.app.tar.gz", "SHA256SUMS", "SHA256SUMS.sig",
          "MG-Launcher-Windows-x64-Setup.exe.sig", "MG-Launcher-macOS-arm64.app.tar.gz.sig"]
UPDATE_FILES = {"windows-x86_64": ASSETS[1], "darwin-aarch64": ASSETS[2]}


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def wait_for_build(tag, commit):
    for _ in range(30):
        runs = json.loads(output("gh", "run", "list", "-R", SOURCE, "--workflow", "preview.yml",
                                 "--commit", commit, "--event", "push",
                                 "--json", "headBranch,databaseId"))
        for run in runs:
            if run["headBranch"] == tag:
                run_id = str(run["databaseId"])
                package.run("gh", "run", "watch", run_id, "-R", SOURCE, "--exit-status",
                            "--interval", "30", "--compact")
                return run_id
        time.sleep(5)
    raise SystemExit("No preview workflow for this tag and commit")


def prepare(out, tag, keys, notes):
    commit = output("git", "rev-parse", tag + "^{commit}")
    if commit != output("git", "rev-parse", "HEAD") or output("git", "diff", "HEAD", "--name-only"):
        raise SystemExit("Build from a clean checkout of the preview tag")
    run_id = wait_for_build(tag, commit)
    with tempfile.TemporaryDirectory() as d:
        package.run("gh", "run", "download", run_id, "-R", SOURCE, "--dir", d,
                    "--name", "preview-macOS", "--name", "preview-Windows")
        root = Path(d)
        with tarfile.open(root / "preview-macOS/mac.tar.gz") as archive:
            archive.extractall(root / "app", filter="data")
        out.mkdir(parents=True, exist_ok=True)
        (out / ASSETS[1]).write_bytes((root / "preview-Windows" / ASSETS[1]).read_bytes())
        package.main(out, keys, notes, root / "app/MG Launcher Preview.app")


def notices(version):
    files = {package.NOTICE: SOURCE}
    if package.needs_mirror(version):
        files[package.LEGACY] = CATALOG
    return files


def verify_notices(out, pub, version, notes):
    # The new client tests its own endpoint. Also authenticate the offer
    # for older clients and compare each URL and version-bound signature.
    for name, repo in notices(version).items():
        envelope = json.loads((out / name).read_bytes())
        raw = base64.b64decode(envelope["payload"], validate=True)
        if envelope["kind"] != "mg.launcher.preview.v1" or envelope["keyId"] != "launcher":
            raise SystemExit("Unexpected launcher notice")
        msg, sig = pub.parent / "message", pub.parent / "signature"
        msg.write_bytes(b"mg.launcher.preview.v1\0" + raw)
        sig.write_bytes(base64.b64decode(envelope["signature"], validate=True))
        package.run("openssl", "pkeyutl", "-verify", "-pubin", "-inkey", pub, "-rawin",
                    "-in", msg, "-sigfile", sig)
        payload = json.loads(raw)
        expected = {}
        for target, asset in UPDATE_FILES.items():
            expected[target] = dict(url=f"https://github.com/{repo}/releases/download/v{version}/{asset}",
                                    signature=(out / (asset + ".sig")).read_text().strip())
        if (payload["version"] != version or payload["notes"] != notes or
                payload["platforms"] != expected):
            raise SystemExit(f"Unexpected signed update metadata in {name}")


def verify(out, prior, notes):
    env = dict(os.environ, MG_PREVIEW_RELEASE=str(out), MG_PREVIEW_PREVIOUS=prior)
    subprocess.run(["cargo", "test", "--locked", "--manifest-path", "src-tauri/Cargo.toml",
                    "--features", "preview", "--lib", "release_pair", "--", "--ignored"],
                   check=True, env=env)
    with tempfile.TemporaryDirectory() as d:
        pub = Path(d) / "launcher.pub"
        encoded = output("gh", "api", f"repos/{CATALOG}/contents/launcher.pub", "--jq", ".content")
        pub.write_bytes(base64.b64decode(encoded))
        verify_notices(out, pub, package.VERSION, notes)
        package.run("openssl", "pkeyutl", "-verify", "-pubin", "-inkey", pub, "-rawin",
                    "-in", out / "SHA256SUMS", "-sigfile", out / "SHA256SUMS.sig")
    subprocess.run(["shasum", "-a", "256", "-c", "SHA256SUMS"], cwd=out, check=True)


def publish_files(out, tag, repo, files, title, body):
    releases = json.loads(output("gh", "release", "list", "-R", repo, "--json", "tagName",
                                 "--limit", "100"))
    if not any(item["tagName"] == tag for item in releases):
        guard = ["--verify-tag"] if repo == SOURCE else []
        package.run("gh", "release", "create", tag, "-R", repo, "--prerelease", *guard,
                    "--title", title, "--notes", body, *(out / name for name in files))
    for name in files:
        url = f"https://github.com/{repo}/releases/download/{tag}/{name}"
        data = subprocess.check_output(["curl", "-fsSL", "--retry", "4", "--retry-all-errors", url])
        if data != (out / name).read_bytes():
            raise SystemExit(f"Public file mismatch for {repo}/{tag}/{name}")
    print(f"Verified {len(files)} anonymous downloads from {repo} at {tag}")


def publish(out, tag, current, notes):
    version = tag[1:]
    body = f"""{notes}

**From Preview 2 or later** choose **Check for launcher updates**, then **Update and restart**.
Older installations may need to repeat this step after upgrading to Preview 5.
After restart, confirm the launcher reports {version} and your library and preferences are intact.

**Manual installation** — Quit the launcher first. On Apple Silicon Macs (macOS 14 or later),
extract the ZIP and replace MG Launcher Preview.app in Applications. On Windows 11 x64
with WebView2, run the Setup.exe and launch from Start. Preview 1 requires manual installation.

[Verify the downloads](https://github.com/{CATALOG}#verifying-preview-downloads).
These builds lack Apple notarization and a Windows publisher certificate. Follow your device policies.
"""
    title = f"MG Launcher {version.split('-')[0]} · Developer Preview {tag.split('.')[-1]}"
    publish_files(out, tag, SOURCE, ASSETS, title, body)
    if package.needs_mirror(version):
        link = f"https://github.com/{SOURCE}/releases/tag/{tag}"
        mirror = (f"For manual installation, verification and release notes, use "
                  f"[MG Launcher {version}]({link}). These two identical payloads keep "
                  "in-app upgrades working for Preview 2 through Preview 4.")
        publish_files(out, tag, CATALOG, UPDATE_FILES.values(), f"Compatibility update for {version}", mirror)
    # Advertise the modern feed last so interrupted rollouts can resume.
    for name in reversed(current):
        raw = (out / name).read_bytes()
        before = current[name]
        if raw != base64.b64decode(before["content"]):
            package.run("gh", "api", "--method", "PUT", f"{DOCS}/{name}", "--silent",
                        "-f", f"message=Offer MG Launcher {tag} via {name}", "-f", "sha=" + before["sha"],
                        "-f", "content=" + base64.b64encode(raw).decode())
        wait_for_pages(name, raw)


def wait_for_pages(name, raw):
    url = f"{PAGES}/{name}"
    for _ in range(60):
        live = subprocess.run(["curl", "-fsS", "--max-time", "20", url], capture_output=True)
        if live.returncode == 0 and live.stdout == raw:
            print(f"Verified {url}")
            return
        time.sleep(15)
    raise SystemExit(f"Check mg-catalog Pages deployment of {name} before retrying")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--resume", action="store_true", help="Use the existing pushed tag")
    parser.add_argument("--stage-only", action="store_true", help="Stop before public upload")
    parser.add_argument("--notes", required=True)
    args = parser.parse_args()
    os.chdir(package.ROOT)
    keys = Path(os.environ["KEY_DIRECTORY"]).resolve()
    if not all((keys / name).is_file() for name in ("launcher.pem", "preview-updater.key",
                                                    "preview-updater.key.pub")):
        raise SystemExit("Missing preview signing keys")
    if not args.resume:
        if output("git", "status", "--porcelain") or output("git", "branch", "--show-current") != "main":
            raise SystemExit("Start with a clean main branch")
        package.run("git", "fetch", "origin", "main")
        if output("git", "rev-parse", "HEAD") != output("git", "rev-parse", "origin/main"):
            raise SystemExit("Sync main before bumping")
        package.run("cz", "bump", "--increment", "PATCH", "--yes")
        tag = "v" + json.loads(Path("src-tauri/tauri.preview.conf.json").read_text())["version"]
        package.run("git", "push", "--atomic", "origin", "main", "refs/tags/" + tag)
        os.execv(sys.executable, [sys.executable, __file__, "--resume", *sys.argv[1:]])
    tag = "v" + package.VERSION
    out = package.ROOT / "artifacts" / tag
    current = {name: json.loads(output("gh", "api", f"{DOCS}/{name}"))
               for name in notices(package.VERSION)}
    envelope = json.loads(base64.b64decode(current[package.NOTICE]["content"]))
    prior = json.loads(base64.b64decode(envelope["payload"]))["version"]
    if prior == package.VERSION:
        for name, notice in current.items():
            wait_for_pages(name, base64.b64decode(notice["content"]))
        print(f"{tag} is already live")
        return
    if not (out / package.NOTICE).exists():
        prepare(out, tag, keys, args.notes)
    verify(out, prior, args.notes)
    if not args.stage_only:
        publish(out, tag, current, args.notes)


if __name__ == "__main__":
    main()
