"""Exercise release routing without a network or production signing key."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import package
import release


class ReleaseRouting(unittest.TestCase):
    def test_transition_and_cutover(self):
        for number in (4, 5, 6):
            version = f"0.1.0-preview.{number}"
            tag = "v" + version
            current = release.notices(version)
            with self.subTest(tag=tag), tempfile.TemporaryDirectory() as folder:
                out = Path(folder)
                for name in current:
                    (out / name).write_bytes(b"notice")
                before = {name: {"sha": "old", "content": ""} for name in current}
                with patch.object(release, "publish_files") as files, \
                        patch.object(release, "wait_for_pages") as pages, \
                        patch.object(package, "run"):
                    release.publish(out, tag, before, "notes")
                calls = [(c.args[2], list(c.args[3])) for c in files.call_args_list]
                expected = [(package.SOURCE, release.ASSETS)]
                feeds = [package.NOTICE]
                if number <= 5:
                    expected.append((package.CATALOG, list(release.UPDATE_FILES.values())))
                    feeds.insert(0, package.LEGACY)
                self.assertEqual(calls, expected)
                self.assertEqual([c.args[0] for c in pages.call_args_list], feeds)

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
