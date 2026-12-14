#!/usr/bin/env python3
r"""Create a portable Linux Amis Browser package from a matching Gecko Nightly.

The Windows build compiles our own toolkit-only Gecko application.  There is
no Linux build host on this Windows machine, so this packager uses the matching
official Gecko 164 runtime as the engine and installs the Amis chrome, prefs
and launcher on top of it.  It does not use Firefox's browser chrome.

Usage:
    py -3.12 scripts\make-linux.py
    py -3.12 scripts\make-linux.py --engine F:\gecko\linux\nightly-linux\firefox
"""

from __future__ import annotations

import argparse
import glob
import os
import re
import shutil
import struct
import sys
import tarfile
import tempfile
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
AMIS = ROOT / "gecko-app" / "amis"
CHROME = AMIS / "chrome"
PREFS = AMIS / "app" / "profile" / "amis-prefs.js"
ICONS = AMIS / "branding" / "icons"
DEFAULT_ENGINE = Path(r"F:\gecko\linux\nightly-linux\firefox")
DEFAULT_OUT = Path(r"F:\gecko\linux\AmisBrowser-linux-x86_64")
VERSION = "164.0a1"
BUILD_ID = "20261209191449"
# Keep Firefox's application id so signed AMO add-ons (uBlock Origin) remain
# compatible.  The visible name, vendor and chrome are Amis.
APP_ID = "{ec8030f7-c20a-464f-9b0e-13a3a9e97384}"


def fail(message: str) -> "NoReturn":
    raise SystemExit("make-linux: " + message)


def read_omni(path: Path) -> dict[str, bytes]:
    data = path.read_bytes()
    if data[:4] == b"PK\x03\x04":
        with zipfile.ZipFile(path) as zf:
            return {name: zf.read(name) for name in zf.namelist()}
    if data[4:8] != b"PK\x01\x02":
        fail(f"unrecognized omni.ja header in {path}")
    entries: dict[str, bytes] = {}
    offset = 4
    while offset + 46 <= len(data) and data[offset : offset + 4] == b"PK\x01\x02":
        (
            _sig,
            _vermade,
            _verneed,
            _flags,
            compress,
            _mtime,
            _mdate,
            _crc,
            csize,
            _usize,
            nlen,
            xlen,
            clen,
            _disk,
            _iattr,
            _eattr,
            local_offset,
        ) = struct.unpack_from("<IHHHHHHIIIHHHHHII", data, offset)
        name = data[offset + 46 : offset + 46 + nlen].decode("utf-8", "replace")
        if data[local_offset : local_offset + 4] != b"PK\x03\x04":
            fail(f"bad local header for {name}")
        (
            _lsig,
            _lver,
            _lflags,
            _lcomp,
            _lmt,
            _lmd,
            _lcrc,
            _lcsize,
            _lusize,
            lnlen,
            lxlen,
        ) = struct.unpack_from("<IHHHHHIIIHH", data, local_offset)
        start = local_offset + 30 + lnlen + lxlen
        payload = data[start : start + csize]
        if compress == 8:
            payload = zlib.decompress(payload, -15)
        elif compress != 0:
            fail(f"unsupported zip compression {compress} for {name}")
        entries[name] = payload
        offset += 46 + nlen + xlen + clen
    return entries


def write_omni(path: Path, entries: dict[str, bytes]) -> None:
    tmp = path.with_suffix(path.suffix + ".new")
    with zipfile.ZipFile(tmp, "w", compression=zipfile.ZIP_STORED) as zf:
        for name, data in entries.items():
            zf.writestr(name, data)
    os.replace(tmp, path)


def add_chrome_entries(entries: dict[str, bytes]) -> None:
    manifest = entries.get("chrome.manifest", b"").decode("utf-8", "replace")
    line = "content amis chrome/amis/content/\n"
    if "content amis " not in manifest:
        manifest += ("" if manifest.endswith("\n") else "\n") + line
    entries["chrome.manifest"] = manifest.encode("utf-8")

    for name in ("browser.xhtml", "amis.css", "amis.js", "store.html"):
        source = CHROME / name
        if not source.is_file():
            fail(f"missing chrome file {source}")
        entries[f"chrome/amis/content/{name}"] = source.read_bytes()

    if PREFS.is_file():
        entries["defaults/preferences/amis-prefs.js"] = PREFS.read_bytes()


def app_ini() -> str:
    return f"""[App]
Vendor=Amis
Name=Amis Browser
RemotingName=amis
Version={VERSION}
BuildID={BUILD_ID}
ID={APP_ID}

[Gecko]
MinVersion={VERSION}
MaxVersion={VERSION}

[XRE]
EnableProfileMigrator=0

[Crash Reporter]
Enabled=0
"""


def user_prefs() -> str:
    text = PREFS.read_text(encoding="utf-8") if PREFS.is_file() else ""
    text = re.sub(r"(?m)^\s*pref\(", "user_pref(", text)
    # Do not set toolkit.defaultChromeURI: AmisContentHandler owns the
    # initial window so the browser opens exactly one window.
    return text


def launcher_script() -> str:
    return """#!/bin/sh
set -eu

SELF="$0"
while [ -h "$SELF" ]; do
  LINK=$(readlink "$SELF")
  case "$LINK" in
    /*) SELF="$LINK" ;;
    *)  SELF="$(dirname -- "$SELF")/$LINK" ;;
  esac
done
DIR=$(CDPATH= cd -- "$(dirname -- "$SELF")" && pwd)
PROFILE="${AMIS_PROFILE:-$DIR/profile}"
mkdir -p "$PROFILE"

if [ ! -f "$PROFILE/.amis-initialized" ]; then
  cp "$DIR/user.js" "$PROFILE/user.js"
  : > "$PROFILE/.amis-initialized"
fi

exec "$DIR/firefox/firefox" -no-remote -profile "$PROFILE" \\
  -chrome "chrome://amis/content/browser.xhtml" "$@"
"""


def desktop_file() -> str:
    return """[Desktop Entry]
Type=Application
Name=Amis Browser
Comment=Amis Browser on Gecko
Exec="@APPDIR@/AmisBrowser" %u
Icon=@APPDIR@/amis-512.png
Terminal=false
Categories=Network;WebBrowser;
StartupNotify=true
"""


def install_script() -> str:
    return """#!/bin/sh
set -eu
DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
BIN="$HOME/.local/bin"
mkdir -p "$APPS" "$BIN"
sed "s|@APPDIR@|$DIR|g" "$DIR/AmisBrowser.desktop.in" > "$APPS/amis-browser.desktop"
chmod +x "$APPS/amis-browser.desktop" 2>/dev/null || true
ln -sf "$DIR/AmisBrowser" "$BIN/amis"
printf 'Amis Browser installed. Run: amis\\n'
"""


def make_stage(engine: Path, stage: Path) -> None:
    if not (engine / "firefox").is_file() or not (engine / "browser" / "omni.ja").is_file():
        fail(f"not a Gecko Linux directory: {engine}")
    if stage.exists():
        shutil.rmtree(stage)
    shutil.copytree(engine, stage / "firefox")

    omni = stage / "firefox" / "browser" / "omni.ja"
    entries = read_omni(omni)
    add_chrome_entries(entries)
    write_omni(omni, entries)

    # Keep an application directory for `-app` based builds, but the shipped
    # launcher uses the repacked browser omni so it also works with the stock
    # Nightly runtime.
    app = stage / "amis"
    (app / "chrome" / "amis" / "content").mkdir(parents=True, exist_ok=True)
    (app / "defaults" / "preferences").mkdir(parents=True, exist_ok=True)
    for name in ("browser.xhtml", "amis.css", "amis.js", "store.html"):
        shutil.copy2(CHROME / name, app / "chrome" / "amis" / "content" / name)
    (app / "application.ini").write_text(app_ini(), encoding="utf-8", newline="\n")
    (app / "chrome.manifest").write_text("content amis chrome/amis/content/\n", encoding="ascii")
    shutil.copy2(PREFS, app / "defaults" / "preferences" / "amis-prefs.js")
    # No toolkit.defaultChromeURI: AmisContentHandler creates the single window.

    (stage / "user.js").write_text(user_prefs(), encoding="utf-8", newline="\n")
    (stage / "AmisBrowser").write_text(launcher_script(), encoding="utf-8", newline="\n")
    (stage / "AmisBrowser.desktop.in").write_text(desktop_file(), encoding="utf-8", newline="\n")
    (stage / "install.sh").write_text(install_script(), encoding="utf-8", newline="\n")

    for size in (16, 32, 48, 64, 128, 256, 512):
        icon = ICONS / f"amis-{size}.png"
        if icon.is_file():
            shutil.copy2(icon, stage / f"amis-{size}.png")

    (stage / "README-LINUX.txt").write_text(
        "Amis Browser for Linux\n"
        "=====================\n\n"
        "Run:  ./AmisBrowser\n\n"
        "Optional desktop entry/symlink:  ./install.sh\n"
        "Then:  amis\n\n"
        "The first run creates a private profile in ./profile.\n"
        "No telemetry; uBlock Origin can be installed from the in-app Store.\n",
        encoding="utf-8",
        newline="\n",
    )

    for path in (stage / "AmisBrowser", stage / "install.sh"):
        path.chmod(0o755)


def tar_stage(stage: Path, target: Path) -> None:
    target.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(target, "w:xz", preset=9) as tf:
        for current, dirs, files in os.walk(stage):
            dirs.sort()
            files.sort()
            rel_dir = os.path.relpath(current, stage)
            if rel_dir != ".":
                info = tf.gettarinfo(current, arcname=rel_dir)
                info.mode = 0o755
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                tf.addfile(info)
            for name in files:
                source = Path(current) / name
                rel = os.path.relpath(source, stage).replace(os.sep, "/")
                info = tf.gettarinfo(str(source), arcname=rel)
                info.mode = 0o755
                info.uid = info.gid = 0
                info.uname = info.gname = ""
                with source.open("rb") as fh:
                    tf.addfile(info, fh)


def make_self_extractor(tar_path: Path, run_path: Path) -> None:
    header = """#!/bin/sh
set -eu
DATA="${XDG_DATA_HOME:-$HOME/.local/share}/amis-browser/app-164.0a1"
if [ ! -x "$DATA/AmisBrowser" ]; then
  mkdir -p "$DATA"
  LINE=$(awk '/^__AMIS_PAYLOAD_BELOW__$/{print NR+1; exit}' "$0")
  tail -n +"$LINE" "$0" | tar -xJ -C "$DATA"
fi
exec "$DATA/AmisBrowser" "$@"
__AMIS_PAYLOAD_BELOW__
"""
    with run_path.open("wb") as out, tar_path.open("rb") as payload:
        out.write(header.encode("ascii"))
        shutil.copyfileobj(payload, out)
    run_path.chmod(0o755)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--engine", type=Path, default=DEFAULT_ENGINE)
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    args = parser.parse_args()

    engine = args.engine
    if not engine.is_dir():
        fail(f"engine directory not found: {engine}")

    work = Path(r"F:\gecko\amis-linux-work")
    stage = work / "stage"
    print(f"staging from {engine}")
    make_stage(engine, stage)

    tar_path = args.out.with_suffix(".tar.xz")
    run_path = args.out.with_suffix(".run")
    tar_path.parent.mkdir(parents=True, exist_ok=True)
    print(f"creating {tar_path}")
    tar_stage(stage, tar_path)
    print(f"creating {run_path}")
    make_self_extractor(tar_path, run_path)
    print(f"tar: {tar_path} ({tar_path.stat().st_size / 1024 / 1024:.1f} MB)")
    print(f"run: {run_path} ({run_path.stat().st_size / 1024 / 1024:.1f} MB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
