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

SOURCE = "MalevolentGods/mg-launcher"
CATALOG = "MalevolentGods/mg-catalog"
NOTICE = f"repos/{CATALOG}/contents/docs/launcher.json"
FEED = "https://malevolentgods.github.io/mg-catalog/launcher.json"
ASSETS = ["MG-Launcher-macOS-arm64.zip", "MG-Launcher-Windows-x64-Setup.exe",
          "MG-Launcher-macOS-arm64.app.tar.gz", "SHA256SUMS", "SHA256SUMS.sig",
          "MG-Launcher-Windows-x64-Setup.exe.sig", "MG-Launcher-macOS-arm64.app.tar.gz.sig"]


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


def verify(out, prior):
    env = dict(os.environ, MG_PREVIEW_RELEASE=str(out), MG_PREVIEW_PREVIOUS=prior)
    subprocess.run(["cargo", "test", "--locked", "--manifest-path", "src-tauri/Cargo.toml",
                    "--features", "preview", "--lib", "release_pair", "--", "--ignored"],
                   check=True, env=env)
    with tempfile.TemporaryDirectory() as d:
        pub = Path(d) / "launcher.pub"
        encoded = output("gh", "api", f"repos/{CATALOG}/contents/launcher.pub", "--jq", ".content")
        pub.write_bytes(base64.b64decode(encoded))
        package.run("openssl", "pkeyutl", "-verify", "-pubin", "-inkey", pub, "-rawin",
                    "-in", out / "SHA256SUMS", "-sigfile", out / "SHA256SUMS.sig")
    subprocess.run(["shasum", "-a", "256", "-c", "SHA256SUMS"], cwd=out, check=True)


def publish(out, tag, notice, notes):
    version = tag[1:]
    body = f"""{notes}

**From Preview 2 or later** choose **Check for launcher updates**, then **Update and restart**.
After restart, confirm the launcher reports {version} and your library and preferences are intact.

**Manual installation** — Quit the launcher first. On Apple Silicon Macs (macOS 14 or later),
extract the ZIP and replace MG Launcher Preview.app in Applications. On Windows 11 x64
with WebView2, run the Setup.exe and launch from Start. Preview 1 requires manual installation.

[Verify the downloads](https://github.com/{CATALOG}#verifying-preview-downloads).
These builds lack Apple notarization and a Windows publisher certificate. Follow your device policies.
"""
    tags = json.loads(output("gh", "release", "list", "-R", CATALOG, "--json", "tagName"))
    if not any(item["tagName"] == tag for item in tags):
        package.run("gh", "release", "create", tag, "-R", CATALOG, "--prerelease",
                    "--title", f"MG Launcher {version.split('-')[0]} · Developer Preview {tag.split('.')[-1]}",
                    "--notes", body, *(out / name for name in ASSETS))
    for name in ASSETS:
        data = subprocess.check_output(["curl", "-fsSL", "--retry", "4", "--retry-all-errors",
                                        package.BASE + name])
        if data != (out / name).read_bytes():
            raise SystemExit(f"Public file mismatch for {name}")
    raw = (out / "launcher.json").read_bytes()
    if raw != base64.b64decode(notice["content"]):
        package.run("gh", "api", "--method", "PUT", NOTICE, "--silent",
                    "-f", f"message=Offer MG Launcher {tag}", "-f", "sha=" + notice["sha"],
                    "-f", "content=" + base64.b64encode(raw).decode())
    for _ in range(60):
        live = subprocess.run(["curl", "-fsS", "--max-time", "20", FEED], capture_output=True)
        if live.returncode == 0 and live.stdout == raw:
            print(f"Verified {tag} on {FEED}")
            return
        time.sleep(15)
    raise SystemExit("Check mg-catalog Pages deployment before retrying")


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
    notice = json.loads(output("gh", "api", NOTICE))
    current = json.loads(base64.b64decode(notice["content"]))
    prior = json.loads(base64.b64decode(current["payload"]))["version"]
    if prior == package.VERSION:
        live = subprocess.check_output(["curl", "-fsS", FEED])
        if live != base64.b64decode(notice["content"]):
            raise SystemExit("Check the pending catalog Pages deployment")
        print(f"{tag} is already live")
        return
    if not (out / "launcher.json").exists():
        prepare(out, tag, keys, args.notes)
    payload = json.loads(base64.b64decode(json.loads((out / "launcher.json").read_text())["payload"]))
    if payload["notes"] != args.notes or payload["version"] != package.VERSION:
        raise SystemExit("Staged release does not match the requested version or notes")
    verify(out, prior)
    if not args.stage_only:
        publish(out, tag, notice, args.notes)


if __name__ == "__main__":
    main()
