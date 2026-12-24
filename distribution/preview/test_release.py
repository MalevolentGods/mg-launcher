"""Exercise release routing without a network or production signing key."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import package
import release


class ReleaseRouting(unittest.TestCase):
    def test_bump_hook_stages_only_the_matching_app_version(self):
        hook = package.ROOT / "distribution/preview/bump.py"
        with tempfile.TemporaryDirectory() as folder:
            config = Path(folder) / "src-tauri/tauri.preview.conf.json"
            config.parent.mkdir()
            data = {"version": "0.1.0-preview.7", "identifier": "unchanged"}
            config.write_text(json.dumps(data))
            subprocess.run(["git", "init", "-q"], cwd=folder, check=True)
            for previous, version, valid in [
                ("0.1.0-preview.6", "0.2.0", False),
                ("0.1.0-preview.7", "0.2.0-preview.0", False),
                ("0.1.0-preview.7", "0.2.0", True),
                ("0.2.0", "0.2.1", True),
                ("0.2.1", "1.0.0", True),
            ]:
                with self.subTest(previous=previous, version=version):
                    env = dict(os.environ, CZ_PRE_CURRENT_TAG_VERSION="v" + previous,
                               CZ_PRE_NEW_TAG_VERSION="v" + version, CZ_PRE_NEW_VERSION=version)
                    result = subprocess.run([sys.executable, hook], cwd=folder, env=env,
                                            capture_output=True, text=True)
                    self.assertEqual(result.returncode == 0, valid, result.stderr)
                    if valid:
                        data["version"] = version
                        staged = subprocess.check_output(
                            ["git", "show", ":src-tauri/tauri.preview.conf.json"], cwd=folder)
                        self.assertEqual(json.loads(staged), data)
                    self.assertEqual(json.loads(config.read_text()), data)

    def test_regular_release_before_updater_notice(self):
        tag = "v0.2.0"
        with tempfile.TemporaryDirectory() as folder:
            out = Path(folder)
            for name in [*release.ASSETS, package.NOTICE]:
                (out / name).write_bytes(b"data")
            before = {package.NOTICE: {"sha": "old", "content": ""}}
            with patch.object(release, "output", return_value="[]"), \
                    patch.object(release, "wait_for_pages") as pages, \
                    patch.object(release.subprocess, "check_output", return_value=b"data") as downloads, \
                    patch.object(package, "run") as run:
                release.publish(out, tag, before, "notes")
            create, update = [call.args for call in run.call_args_list]
            self.assertEqual(create[:6], ("gh", "release", "create", tag, "-R", package.SOURCE))
            self.assertIn("--verify-tag", create)
            self.assertIn("--latest", create)
            self.assertNotIn("--prerelease", create)
            self.assertEqual(create[create.index("--title") + 1], "MG Launcher 0.2.0")
            self.assertEqual(downloads.call_count, len(release.ASSETS))
            self.assertIn(f"{release.DOCS}/{package.NOTICE}", update)
            pages.assert_called_once_with(package.NOTICE, b"data")

    def test_reject_preview_and_noncanonical_tags(self):
        for tag in ("v0.2.0-preview.0", "v1.0.0-rc.1", "v0.02.0", "v1.2", "x1.2.3"):
            with self.subTest(tag=tag), self.assertRaises(SystemExit):
                release.publish(None, tag, {}, "notes")

    def test_resume_rejects_drafts_and_prereleases(self):
        for draft in (True, False):
            existing = [{"tagName": "v0.2.0", "isDraft": draft, "isPrerelease": not draft}]
            with patch.object(release, "output", return_value=json.dumps(existing)), \
                    self.assertRaises(SystemExit):
                release.publish(None, "v0.2.0", {}, "notes")

    def test_legacy_notices_stay_separate(self):
        self.assertEqual(release.notices("0.1.0-preview.5"),
                         {package.NOTICE: package.SOURCE, package.LEGACY: package.CATALOG})
        self.assertEqual(release.notices("0.2.0"), {package.NOTICE: package.SOURCE})

    def test_notice_binds_both_platforms_to_their_repository(self):
        version = "0.1.0-preview.5"
        with tempfile.TemporaryDirectory() as folder, patch.object(package, "VERSION", version):
            out = Path(folder)
            pub = out / "launcher.pub"
            package.run("openssl", "genpkey", "-algorithm", "ED25519", "-out", out / "launcher.pem")
            package.run("openssl", "pkey", "-in", out / "launcher.pem", "-pubout", "-out", pub)
            data = {"version": version, "notes": "test", "platforms": {}}
            for target, filename in release.UPDATE_FILES.items():
                (out / (filename + ".sig")).write_text(target)
                data["platforms"][target] = {"url": filename, "signature": target}
            for repo in (package.SOURCE, package.CATALOG):
                package.write_notice(out, out, data, repo)
            release.verify_notices(out, pub, version, "test")
            primary = (out / package.NOTICE).read_bytes()
            (out / package.LEGACY).write_bytes(primary)
            with self.assertRaises(SystemExit):
                release.verify_notices(out, pub, version, "test")
