#!/usr/bin/env python3
"""Convert a Horizon unified native .hmod archive to a source-only .hnmod bundle.

This is a format conversion only. It does not claim that the mod compiles or runs on
an Android fork; horizon-mixins must still validate/apply it against the pinned source.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import tomllib
import zipfile
from pathlib import PurePosixPath


def safe_name(name: str) -> str:
    p = PurePosixPath(name)
    if not name or p.is_absolute() or "\\" in name or ":" in name or any(x in ("", ".", "..") for x in p.parts):
        raise ValueError(f"unsafe archive path: {name}")
    return str(p)


def q(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def convert(source: str, output: str) -> dict:
    with zipfile.ZipFile(source) as zin:
        infos = zin.infolist()
        if len(infos) > 512:
            raise ValueError("archive has more than 512 entries")
        files: dict[str, bytes] = {}
        total = 0
        for info in infos:
            if info.is_dir():
                continue
            name = safe_name(info.filename)
            if name in files:
                raise ValueError(f"duplicate archive path: {name}")
            mode = (info.external_attr >> 16) & 0o170000
            if mode not in (0, 0o100000):
                raise ValueError(f"non-regular archive entry: {name}")
            data = zin.read(info)
            total += len(data)
            if total > 64 * 1024 * 1024:
                raise ValueError("archive expands beyond 64 MiB")
            files[name] = data

    raw = files.get("horizon-mod.toml")
    if raw is None:
        raise ValueError("missing horizon-mod.toml")
    meta = tomllib.loads(raw.decode("utf-8"))
    native = meta.get("native")
    if not isinstance(native, dict):
        raise ValueError("archive has no [native] table")
    mod_id, version = meta.get("id"), meta.get("version")
    horizon, mixins = native.get("horizon"), native.get("mixins")
    if not isinstance(mod_id, str) or not re.fullmatch(r"[a-zA-Z0-9_-]+", mod_id):
        raise ValueError("invalid mod id")
    if not isinstance(version, str) or not version:
        raise ValueError("invalid mod version")
    for label, rev in (("horizon", horizon), ("mixins", mixins)):
        if not isinstance(rev, str) or not re.fullmatch(r"[0-9a-f]{40}", rev):
            raise ValueError(f"native.{label} must be a full 40-character lowercase commit")

    mixin_entries = native.get("mixin", [])
    module_entries = native.get("module", [])
    if not isinstance(mixin_entries, list) or not isinstance(module_entries, list):
        raise ValueError("native.mixin and native.module must be arrays of tables")
    out: dict[str, bytes] = {}
    base = f"mixins/{mod_id}/"
    lines = [
        "[mod]", f"id = {q(mod_id)}", f"version = {q(version)}",
        "", "[compatibility]", f"horizon_revision = {q(horizon)}", "",
    ]
    for item in mixin_entries:
        if not isinstance(item, dict):
            raise ValueError("invalid native.mixin entry")
        for key in ("id", "kind", "target", "helper", "bindings"):
            if key not in item:
                raise ValueError(f"mixin missing {key}")
        helper = safe_name(item["helper"])
        if helper not in files:
            raise ValueError(f"missing helper source: {helper}")
        if not helper.endswith(".rs"):
            raise ValueError(f"helper is not Rust source: {helper}")
        lines += ["[[injection]]", f"id = {q(item['id'])}", f"kind = {q(item['kind'])}",
                  f"target = {q(item['target'])}", f"helper = {q(helper)}"]
        if "priority" in item:
            lines.append(f"priority = {int(item['priority'])}")
        if "cancellable" in item:
            lines.append(f"cancellable = {str(bool(item['cancellable'])).lower()}")
        if "selector" in item:
            lines.append(f"selector = {q(item['selector'])}")
        if "ordinal" in item:
            lines.append(f"ordinal = {int(item['ordinal'])}")
        if "require" in item:
            lines.append(f"require = {int(item['require'])}")
        if "result" in item:
            lines.append(f"result = {q(item['result'])}")
        lines.append("bindings = [" + ", ".join(
            "{ name = " + q(b["name"]) + ", ty = " + q(b["ty"]) + ", value = " + q(b["value"]) + " }"
            for b in item["bindings"]
        ) + "]")
        lines.append("")
        out[base + helper] = files[helper]

    for item in module_entries:
        if not isinstance(item, dict):
            raise ValueError("invalid native.module entry")
        for key in ("id", "file", "name", "source"):
            if key not in item:
                raise ValueError(f"module missing {key}")
        src = safe_name(item["source"])
        if src not in files:
            raise ValueError(f"missing module source: {src}")
        if not src.endswith(".rs"):
            raise ValueError(f"module source is not Rust: {src}")
        lines += ["[[module]]", f"id = {q(item['id'])}", f"file = {q(item['file'])}",
                  f"name = {q(item['name'])}", f"source = {q(src)}", ""]
        out[base + src] = files[src]

    # Preserve mod-owned assets as data. Runtime/resource wiring is intentionally not guessed.
    for name, data in files.items():
        if name.startswith("assets/") or name in ("icon.png",):
            rel = name if name.startswith("assets/") else name
            out[base + "data/" + rel] = data
    out[base + "horizon-mixin.toml"] = ("\n".join(lines).rstrip() + "\n").encode()

    manifest = {
        "schema": 1, "id": mod_id, "version": version, "game": native.get("game", ""),
        "horizon": horizon, "mixins": mixins,
    }
    if not manifest["game"]:
        raise ValueError("native.game is required")
    out["horizon-native.json"] = json.dumps(manifest, separators=(",", ":")).encode() + b"\n"

    with zipfile.ZipFile(output, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zout:
        for name in sorted(out):
            zout.writestr(name, out[name])
    return {
        "id": mod_id, "version": version, "injections": len(mixin_entries),
        "modules": len(module_entries), "files": len(out),
        "source_sha256": hashlib.sha256(open(source, "rb").read()).hexdigest(),
        "output_sha256": hashlib.sha256(open(output, "rb").read()).hexdigest(),
        "note": "Format conversion only; compile/runtime compatibility is not established.",
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("input")
    ap.add_argument("output")
    args = ap.parse_args()
    print(json.dumps(convert(args.input, args.output), indent=2))


if __name__ == "__main__":
    main()
