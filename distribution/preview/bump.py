"""Commitizen pre-bump hook. Preserve the public preview.N version spelling."""
import json
import os
from pathlib import Path
import re
import subprocess

config = Path("src-tauri/tauri.preview.conf.json")
data = json.loads(config.read_text())
previous = os.environ["CZ_PRE_CURRENT_TAG_VERSION"]
tag = os.environ["CZ_PRE_NEW_TAG_VERSION"]
if previous != "v" + data["version"] or not re.fullmatch(r"v0\.1\.0-preview\.\d+", tag):
    raise SystemExit("Commitizen counter and preview config disagree")
if int(tag.split(".")[-1]) != int(previous.split(".")[-1]) + 1:
    raise SystemExit("Use cz bump --increment PATCH")
data["version"] = tag[1:]
config.write_text(json.dumps(data, indent=2) + "\n")
subprocess.run(["git", "add", str(config)], check=True)
