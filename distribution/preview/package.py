"""Assemble and sign the two built developer previews on the release Mac."""
import base64
import datetime
import hashlib
import json
import os
import plistlib
from pathlib import Path
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[2]
CONFIG = json.loads((ROOT / 'src-tauri/tauri.preview.conf.json').read_text())
VERSION = CONFIG['version']
APP = ROOT / 'src-tauri/target/release/bundle/macos/MG Launcher Preview.app'
BASE = f'https://github.com/MalevolentGods/mg-catalog/releases/download/v{VERSION}/'


def run(*args):
    subprocess.run(args, check=True)


def main(out, keys, notes, app=APP):
    windows = out / 'MG-Launcher-Windows-x64-Setup.exe'
    mac = out / 'MG-Launcher-macOS-arm64.app.tar.gz'
    archive = out / 'MG-Launcher-macOS-arm64.zip'
    if not windows.is_file() or not app.is_dir():
        raise SystemExit("Build both targets first")
    info = plistlib.loads((app / 'Contents/Info.plist').read_bytes())
    if (info['CFBundleShortVersionString'] != VERSION or
            info['CFBundleIdentifier'] != CONFIG['identifier']):
        raise SystemExit("Unexpected Mac app version or identifier")
    pub = (keys / 'preview-updater.key.pub').read_text().strip()
    if pub != CONFIG['plugins']['updater']['pubkey']:
        raise SystemExit("Wrong updater key")
    run('codesign', '--force', '--sign', '-', app)
    run('codesign', '--verify', '--deep', '--strict', app)
    run('ditto', '-c', '-k', '--keepParent', '--norsrc', app, archive)
    subprocess.run(['tar', '-czf', mac, '-C', app.parent, app.name],
                   env=dict(os.environ, COPYFILE_DISABLE='1'), check=True)
    platforms = {}
    for target, file in [('darwin-aarch64', mac), ('windows-x86_64', windows)]:
        subprocess.run([ROOT / 'node_modules/.bin/tauri', 'signer', 'sign',
                        '--private-key-path', keys / 'preview-updater.key',
                        '--app-version', VERSION, file], check=True,
                       env=dict(os.environ, TAURI_SIGNING_PRIVATE_KEY_PASSWORD=''),
                       stdout=subprocess.DEVNULL)
        platforms[target] = dict(url=BASE + file.name,
                                 signature=Path(str(file)+'.sig').read_text().strip())
    stamp = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec='seconds')
    payload = json.dumps(dict(version=VERSION, notes=notes, pub_date=stamp, platforms=platforms),
                         separators=(',', ':')).encode()
    kind = 'mg.launcher.preview.v1'
    def sign(src, dst):
        run('openssl', 'pkeyutl', '-sign', '-rawin', '-inkey', keys / 'launcher.pem',
            '-in', src, '-out', dst)
    with tempfile.TemporaryDirectory() as tmp:
        msg, sig = Path(tmp)/'message', Path(tmp)/'signature'
        msg.write_bytes(kind.encode()+b'\0'+payload)
        sign(msg, sig)
        envelope = dict(kind=kind, keyId='launcher', payload=base64.b64encode(payload).decode(),
                        signature=base64.b64encode(sig.read_bytes()).decode())
        (out/'launcher.json').write_text(json.dumps(envelope))
    sums = out / 'SHA256SUMS'
    sums.write_text(''.join(f'{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.name}\n'
                            for p in [archive, windows, mac]))
    sign(sums, out/'SHA256SUMS.sig')


if __name__ == '__main__':
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3])
