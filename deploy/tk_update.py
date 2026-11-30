#!/usr/bin/env python3
"""deploy/tk_update.py — check for engine updates and apply them.

Compares the local engine version against a remote manifest and
downloads a new binary if available. (Download step is a stub.)

    python3 deploy/tk_update.py --check
    python3 deploy/tk_update.py --apply
"""
import argparse


def main():
    ap = argparse.ArgumentParser(description="Engine update checker.")
    ap.add_argument("--check", action="store_true", help="check for updates only")
    ap.add_argument("--apply", action="store_true", help="download and apply update")
    args = ap.parse_args()

    if args.check:
        ap.error("automatic updates are unavailable: configure a real update manifest first")
    elif args.apply:
        ap.error("automatic updates are unavailable: download and install are not implemented")
    else:
        ap.error("choose --check or --apply")


if __name__ == "__main__":
    main()
