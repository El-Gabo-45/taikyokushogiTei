#!/usr/bin/env python3
"""Write NNUE feature metadata derived from the shared architecture.

    python3 deploy/tk_nnuefield.py --out data/nnue_field.json
"""
import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))

def prepare(out_path):
    from training.arch import Arch

    arch = Arch()
    out = Path(out_path)
    out.parent.mkdir(parents=True, exist_ok=True)
    field = {
        "format": arch.spec["format"],
        "version": arch.spec["version"],
        "feature_count": arch.dims,
        "planes": arch.planes,
        "num_squares": arch.spec["num_squares"],
        "num_classes": arch.num_classes,
        "l1": arch.spec["l1"],
        "out_buckets": arch.spec["out_buckets"],
        "thresholds_pieces": arch.thresholds,
        "arch_hash": arch.arch_hash().hex(),
    }
    out.write_text(json.dumps(field, indent=2) + "\n", encoding="utf-8")
    print(f"✓ NNUE field written to {out_path}")


def main():
    ap = argparse.ArgumentParser(description="Prepare NNUE feature field.")
    ap.add_argument("--out", default="data/nnue_field.json", help="output JSON path")
    args = ap.parse_args()
    prepare(args.out)


if __name__ == "__main__":
    main()
