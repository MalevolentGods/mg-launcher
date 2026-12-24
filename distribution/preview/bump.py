"""Keep the distributed Tauri version aligned with the Commitizen release tag."""
import json
import os
from pathlib import Path
import re
import subprocess


def release_tag(version):
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}", version):
        raise SystemExit("Expected a regular release version MAJOR.MINOR.PATCH")
    return "v" + version


def main():
    config = Path("src-tauri/tauri.preview.conf.json")
    data = json.loads(config.read_text())
    if os.environ["CZ_PRE_CURRENT_TAG_VERSION"] != "v" + data["version"]:
        raise SystemExit("Commitizen tag and Tauri version disagree")
    version = os.environ["CZ_PRE_NEW_VERSION"]
    if os.environ["CZ_PRE_NEW_TAG_VERSION"] != release_tag(version):
        raise SystemExit("Commitizen tag and new version disagree")
    data["version"] = version
    config.write_text(json.dumps(data, indent=2) + "\n")
    subprocess.run(["git", "add", str(config)], check=True)


if __name__ == "__main__":
    main()
