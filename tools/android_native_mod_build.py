#!/usr/bin/env python3
"""Validate and stage a pinned Horizon native-mod bundle without executing it."""
from __future__ import annotations
import argparse, json, pathlib, re, shutil, stat, subprocess, tomllib, zipfile

ID = re.compile(r"^[a-z0-9][a-z0-9_-]{0,63}$")
REV = re.compile(r"^[0-9a-f]{40}$")

def fail(message):
    raise SystemExit("android-native-mod: " + message)

def read_bundle(path):
    try:
        archive = zipfile.ZipFile(path)
    except (OSError, zipfile.BadZipFile) as exc:
        fail(f"cannot read bundle: {exc}")
    with archive:
        infos = [i for i in archive.infolist() if not i.is_dir()]
        if len(infos) > 512 or sum(i.file_size for i in infos) > 64 * 1024 * 1024:
            fail("bundle exceeds 512 files or 64 MiB expanded")
        files = {}
        for info in infos:
            name = info.filename
            parts = name.split("/")
            mode = (info.external_attr >> 16) & 0o170000
            if (not name or name.startswith("/") or "\\" in name or ":" in name
                    or any(p in ("", ".", "..") for p in parts)
                    or mode not in (0, stat.S_IFREG)):
                fail(f"unsafe archive entry: {name[:100]}")
            if name in files:
                fail(f"duplicate archive entry: {name[:100]}")
            files[name] = archive.read(info)
    try:
        meta = json.loads(files["horizon-native.json"])
    except (KeyError, ValueError, TypeError) as exc:
        fail(f"missing or invalid horizon-native.json: {exc}")
    mod_id, version = meta.get("id"), meta.get("version")
    horizon, mixins = meta.get("horizon"), meta.get("mixins")
    if not isinstance(mod_id, str) or not ID.fullmatch(mod_id):
        fail("invalid mod id")
    if not isinstance(version, str) or not version:
        fail("invalid mod version")
    if not isinstance(horizon, str) or not REV.fullmatch(horizon):
        fail("invalid Horizon commit pin")
    if not isinstance(mixins, str) or not REV.fullmatch(mixins):
        fail("invalid horizon-mixins commit pin")
    prefix = f"mixins/{mod_id}/"
    staged = {}
    for name, data in files.items():
        if name in ("horizon-native.json", "horizon-mod.toml"):
            continue
        if not name.startswith(prefix):
            fail(f"unexpected file outside {prefix}: {name[:100]}")
        rel = name[len(prefix):]
        text_file = "/" not in rel and rel.startswith(("README", "LICENSE", "LICENCE", "COPYING", "NOTICE"))
        if not (rel.endswith((".rs", ".toml")) or rel.startswith("data/") or text_file):
            fail(f"unsupported native bundle file: {name[:100]}")
        staged[rel] = data
    if "horizon-mixin.toml" not in staged:
        fail("missing mixins/<id>/horizon-mixin.toml")
    try:
        mixin = tomllib.loads(staged["horizon-mixin.toml"].decode("utf-8"))
    except Exception as exc:
        fail(f"invalid horizon-mixin.toml: {exc}")
    if mixin.get("mod", {}).get("id") != mod_id or mixin.get("mod", {}).get("version") != version:
        fail("mod id/version mismatch between manifests")
    if mixin.get("compatibility", {}).get("horizon_revision") != horizon:
        fail("Horizon revision mismatch between manifests")
    return meta, staged

def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest="command", required=True)
    inspect = sub.add_parser("inspect")
    inspect.add_argument("bundle", type=pathlib.Path)
    stage = sub.add_parser("stage")
    stage.add_argument("bundle", type=pathlib.Path)
    stage.add_argument("source", type=pathlib.Path)
    stage.add_argument("mods", type=pathlib.Path)
    args = parser.parse_args()
    meta, files = read_bundle(args.bundle)
    if args.command == "inspect":
        print(json.dumps({k: meta[k] for k in ("id", "version", "horizon", "mixins")} | {"files": len(files)}))
        return
    source = args.source.resolve()
    try:
        actual = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=source, text=True).strip()
    except (OSError, subprocess.CalledProcessError) as exc:
        fail(f"cannot read source commit: {exc}")
    if actual != meta["horizon"]:
        fail(f"mod targets {meta['horizon']}, source is {actual}")
    if not (source / "crates/horizon-android/Cargo.toml").is_file():
        fail("pinned source has no Android crate")
    target = args.mods.resolve() / meta["id"]
    shutil.rmtree(target, ignore_errors=True)
    target.mkdir(parents=True)
    for name, data in files.items():
        out = target / name
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(data)
    print(json.dumps({"id": meta["id"], "version": meta["version"], "staged": str(target)}))

if __name__ == "__main__":
    main()
