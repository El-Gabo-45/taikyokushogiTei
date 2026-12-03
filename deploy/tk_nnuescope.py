#!/usr/bin/env python3
"""Report the NNUE tests currently present in the Rust and Python suites.

    python3 deploy/tk_nnuescope.py
"""
import argparse
import ast
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def python_tests(path):
    tree = ast.parse(path.read_text(encoding="utf-8"), filename=str(path))
    return [
        node.name
        for node in ast.walk(tree)
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef))
        and node.name.startswith("test_")
    ]


def rust_tests(path):
    source = path.read_text(encoding="utf-8")
    return re.findall(r"#\[test\]\s*fn\s+([A-Za-z0-9_]+)", source)


def main():
    ap = argparse.ArgumentParser(description="NNUE test scope report.")
    ap.parse_args()
    sources = (
        ("Rust evaluator", ROOT / "src/eval/nnue/tests.rs", rust_tests),
        ("Python training/export", ROOT / "training/test_pipeline.py", python_tests),
    )
    print("==> NNUE tests present")
    for label, path, discover in sources:
        tests = discover(path)
        if not tests:
            raise SystemExit(f"✗ no tests discovered in {path.relative_to(ROOT)}")
        print(f"    {label}: {len(tests)} tests ({path.relative_to(ROOT)})")
    print("✓ scope reported from test sources")


if __name__ == "__main__":
    main()
