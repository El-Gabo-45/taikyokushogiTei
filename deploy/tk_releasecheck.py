#!/usr/bin/env python3
"""deploy/tk_releasecheck.py — assert every manifest carries one version.

Checks the crate, the web package, the Tauri shell and Cargo.lock agree,
which is the usual cause of broken release artifacts.

    python3 deploy/tk_releasecheck.py
    python3 deploy/tk_releasecheck.py --root . --json
"""
import argparse
import json
import re
import sys
from pathlib import Path


def toml_package_version(path):
    text = path.read_text(encoding="utf-8")
    section = re.search(r"(?ms)^\[package\](.*?)(?=^\[|\Z)", text)
    if not section:
        return None
    match = re.search(r'^version\s*=\s*"([^"]+)"', section.group(1), re.MULTILINE)
    return match.group(1) if match else None


def json_top_version(path):
    data = json.loads(path.read_text(encoding="utf-8"))
    if isinstance(data.get("version"), str):
        return data["version"]
    package = data.get("package")
    if isinstance(package, dict) and isinstance(package.get("version"), str):
        return package["version"]
    return None


def lock_package_version(path, package_name):
    text = path.read_text(encoding="utf-8")
    match = re.search(
        rf'(?ms)^\[\[package\]\]\s*\nname\s*=\s*"{re.escape(package_name)}"\s*\nversion\s*=\s*"([^"]+)"',
        text,
    )
    return match.group(1) if match else None


def lock_version(path):
    return lock_package_version(path, "taikyokushogi-tei")


def main():
    parser = argparse.ArgumentParser(description="Check release version consistency.")
    parser.add_argument("--root", default=".", help="repository root (default .)")
    parser.add_argument("--expect", default="",
                        help="require every manifest to report this exact version")
    parser.add_argument("--allow-stale-tauri", action="store_true",
                        help="allow all Tauri manifests to share one older version "
                             "when the main manifests match --expect")
    parser.add_argument("--json", action="store_true", help="machine-readable output")
    args = parser.parse_args()

    if args.allow_stale_tauri and not args.expect:
        parser.error("--allow-stale-tauri requires --expect")

    root = Path(args.root)
    specs = [
        ("crate", root / "Cargo.toml", toml_package_version),
        ("web", root / "web" / "package.json", json_top_version),
        ("tauri-crate", root / "src-tauri" / "Cargo.toml", toml_package_version),
        ("tauri-conf", root / "src-tauri" / "tauri.conf.json", json_top_version),
        ("lock", root / "Cargo.lock", lock_version),
        ("tauri-app-lock", root / "src-tauri" / "Cargo.lock",
         lambda path: lock_package_version(path, "taikyokushogi-tauri")),
        ("tauri-engine-lock", root / "src-tauri" / "Cargo.lock", lock_version),
    ]
    rows = []
    errors = 0
    for label, path, reader in specs:
        if not path.is_file():
            rows.append({"name": label, "path": str(path), "version": None,
                         "error": "missing"})
            errors += 1
            continue
        try:
            version = reader(path)
        except (OSError, ValueError, json.JSONDecodeError) as exc:
            rows.append({"name": label, "path": str(path), "version": None,
                         "error": str(exc)})
            errors += 1
            continue
        if not version:
            rows.append({"name": label, "path": str(path), "version": None,
                         "error": "version not found"})
            errors += 1
            continue
        rows.append({"name": label, "path": str(path), "version": version,
                     "error": None})

    versions = {row["version"] for row in rows if row["version"]}
    mismatch = len(versions) > 1
    unexpected = bool(args.expect) and versions != {args.expect}
    stale_tauri_allowed = False
    if args.allow_stale_tauri and not errors:
        by_name = {row["name"]: row["version"] for row in rows}
        main_names = {"crate", "web", "lock"}
        tauri_names = {
            "tauri-crate", "tauri-conf", "tauri-app-lock", "tauri-engine-lock"
        }
        main_versions = {by_name[name] for name in main_names}
        tauri_versions = {by_name[name] for name in tauri_names}
        expected_parts = tuple(map(int, args.expect.split(".")))
        tauri_parts = {
            tuple(map(int, version.split(".")))
            for version in tauri_versions
            if re.fullmatch(r"\d+\.\d+\.\d+", version)
        }
        stale_tauri_allowed = (
            main_versions == {args.expect}
            and len(tauri_versions) == 1
            and len(tauri_parts) == 1
            and next(iter(tauri_parts)) < expected_parts
        )
    if stale_tauri_allowed:
        mismatch = False
        unexpected = False
    if args.json:
        print(json.dumps({"versions": rows,
                          "consistent": not (errors or mismatch or unexpected),
                          "expected": args.expect or None,
                          "stale_tauri_allowed": stale_tauri_allowed,
                          "unique": sorted(versions)}, indent=2))
    else:
        width = max(len(row["name"]) for row in rows)
        for row in rows:
            value = row["version"] or f"ERROR: {row['error']}"
            print(f"  {row['name']:<{width}}  {value}")
        if versions:
            print(f"unique version(s): {', '.join(sorted(versions))}")
        if args.expect:
            print(f"expected version: {args.expect}")
    if errors or mismatch or unexpected:
        if unexpected:
            print(f"✗ expected version {args.expect}, found "
                  f"{', '.join(sorted(versions)) or 'none'}", file=sys.stderr)
        print("✗ RELEASE CHECK: FAIL", file=sys.stderr)
        return 1
    if not args.json:
        print("✓ RELEASE CHECK: PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
