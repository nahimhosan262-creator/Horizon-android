#!/usr/bin/env python3
"""Validate a Horizon .hmod archive before any native build is attempted."""
from __future__ import annotations
import argparse, hashlib, io, re, sys, tomllib, zipfile
from pathlib import PurePosixPath

HEX40 = re.compile(r"^[0-9a-f]{40}$")

def fail(message: str) -> None:
    raise SystemExit(f"native-mod-preflight: ERROR: {message}")

def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("archive")
    args = parser.parse_args()
    try:
        raw = open(args.archive, "rb").read()
        zf = zipfile.ZipFile(io.BytesIO(raw))
    except Exception as exc:
        fail(f"cannot read .hmod archive: {exc}")
    names = zf.namelist()
    if len(names) > 10000:
        fail("archive contains too many entries")
    for name in names:
        p = PurePosixPath(name)
        if p.is_absolute() or ".." in p.parts:
            fail(f"unsafe archive path: {name}")
    if "horizon-mod.toml" not in names:
        fail("horizon-mod.toml is missing")
    try:
        manifest = tomllib.loads(zf.read("horizon-mod.toml").decode("utf-8"))
    except Exception as exc:
        fail(f"invalid horizon-mod.toml: {exc}")
    native = manifest.get("native")
    if not isinstance(native, dict):
        fail("this archive has no [native] section; it is not a native mixin bundle")
    horizon = native.get("horizon")
    mixins = native.get("mixins")
    if not isinstance(horizon, str) or not HEX40.fullmatch(horizon):
        fail("native.horizon must be a full 40-character commit SHA")
    if not isinstance(mixins, str) or not HEX40.fullmatch(mixins):
        fail("native.mixins must be a full 40-character commit SHA")
    mixin_entries = native.get("mixin", [])
    module_entries = native.get("module", [])
    if not isinstance(mixin_entries, list) or not isinstance(module_entries, list):
        fail("native.mixin/native.module must be arrays of tables")
    if not mixin_entries and not module_entries:
        fail("no native mixins or modules were declared")
    print("Native bundle manifest: OK")
    print(f"Horizon revision: {horizon}")
    print(f"horizon-mixins revision: {mixins}")
    print(f"Mixin entries: {len(mixin_entries)}")
    print(f"Module entries: {len(module_entries)}")
    print(f"Archive SHA-256: {hashlib.sha256(raw).hexdigest()}")
    print("NOTE: manifest validation is not an Android compatibility or build result.")

if __name__ == "__main__":
    main()
