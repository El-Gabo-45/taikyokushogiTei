"""Freeze the output-bucket thresholds used by every generation.

The bucket thresholds are part of the architecture hash embedded in TKN1, so
changing them invalidates every network and defeats a warm start. Calibrate
them once on long games, freeze the result in `rules/nnue_buckets.lock.json`,
and let generation/training refuse to run against a different architecture.

    python3 training/bucket_lock.py --show
    python3 training/bucket_lock.py --freeze     # freeze current arch JSON
    python3 training/bucket_lock.py --check      # exit 1 on mismatch
"""

import argparse
import json
import sys
from pathlib import Path

from arch import Arch

ROOT = Path(__file__).resolve().parent.parent
LOCK_PATH = ROOT / "rules" / "nnue_buckets.lock.json"


def snapshot(arch):
    return {
        "thresholds_pieces": list(arch.thresholds),
        "num_classes": arch.num_classes,
        "arch_hash": arch.arch_hash().hex(),
    }


def freeze(arch, path=LOCK_PATH):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(snapshot(arch), indent=2) + "\n", encoding="utf-8")
    print(f"froze {len(arch.thresholds)} bucket thresholds in {path}")
    return path


def check(arch, path=LOCK_PATH, strict=True):
    """Return True when the lock matches `arch`.

    With `strict=True` a missing or stale lock raises `SystemExit`: training
    against unfrozen buckets silently breaks warm starts across generations.
    """
    path = Path(path)
    if not path.exists():
        message = (
            f"{path} is missing; run `python3 training/bucket_lock.py --freeze` "
            "before generating data (bucket thresholds must stay fixed across generations)"
        )
        if strict:
            raise SystemExit(message)
        print(f"warning: {message}")
        return False
    locked = json.loads(path.read_text(encoding="utf-8"))
    got = snapshot(arch)
    if locked != got:
        message = (
            f"{path} does not match rules/nnue_arch.json\n"
            f"  locked thresholds: {locked.get('thresholds_pieces')}\n"
            f"  current thresholds: {got['thresholds_pieces']}\n"
            "recalibrating buckets changes the architecture hash and invalidates every "
            "network; if this is intentional, recalibrate with --force and retrain from scratch"
        )
        if strict:
            raise SystemExit(message)
        print(f"warning: {message}")
        return False
    return True


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--freeze", action="store_true", help="write the lock from rules/nnue_arch.json")
    ap.add_argument("--check", action="store_true", help="exit non-zero if the lock is missing or stale")
    ap.add_argument("--show", action="store_true", help="print the frozen snapshot")
    ap.add_argument("--path", default=str(LOCK_PATH), help="lock file (default rules/nnue_buckets.lock.json)")
    args = ap.parse_args()
    arch = Arch()
    if args.freeze:
        freeze(arch, args.path)
        return
    if args.show:
        print(json.dumps(snapshot(arch), indent=2))
        return
    if args.check:
        check(arch, args.path, strict=True)
        print("bucket lock: OK")
        return
    ap.print_help()
    sys.exit(2)


if __name__ == "__main__":
    main()
