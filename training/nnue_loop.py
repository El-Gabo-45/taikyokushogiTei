#!/usr/bin/env python3
"""Run the NNUE iterative loop: self-play -> train -> SPRT -> promote.

Each generation writes its data and challenger network into
``WORK_DIR/gen_NNNN/``, then plays a match against the current best network.
The challenger replaces ``--out-net`` only when the SPRT accepts H1 (or when
there is no incumbent yet). A small JSON state file makes the loop resumable,
and a sliding window deletes generation directories older than ``--keep``.

    python3 training/nnue_loop.py --generations 5 --games 400 --depth 3
    python3 training/nnue_loop.py --generations 3 --dry-run   # print commands
    python3 training/nnue_loop.py --generations 1 --calibrate-first-gen \
        --work-dir gens/test --out-net nets/tk-test.tkn \
        --games 400 --dry-run   # calibrate from scratch (no baseline)

The bucket lock is checked before training starts; a forced first-generation
calibration re-freezes it first, otherwise changing the frozen thresholds
invalidates both the incumbent and the warm start.
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "training"))
sys.path.insert(0, str(ROOT / "deploy"))

import bucket_lock  # noqa: E402
import tk_regmodel  # noqa: E402
from arch import Arch  # noqa: E402

GEN_RE = re.compile(r"^gen_(\d{4,})$")
SPRT_EXIT = {0: "accepted", 1: "rejected", 3: "inconclusive"}


def generation_dir(work, gen):
    return Path(work) / f"gen_{gen:04d}"


def generation_dirs(work):
    work = Path(work)
    if not work.is_dir():
        return []
    found = []
    for path in work.iterdir():
        match = GEN_RE.match(path.name)
        if path.is_dir() and match:
            found.append((int(match.group(1)), path))
    found.sort(key=lambda item: item[0])
    return [path for _, path in found]


def prune_generations(work, keep, dry_run=False):
    """Delete old ``gen_NNNN`` directories, keeping the newest `keep`."""
    if keep <= 0:
        return []
    dirs = generation_dirs(work)
    doomed = dirs[:-keep] if len(dirs) > keep else []
    for path in doomed:
        print(f"prune {path}")
        if not dry_run:
            shutil.rmtree(path)
    return doomed


def sprt_verdict(returncode):
    """Map match_race's exit code; anything unexpected is an error."""
    return SPRT_EXIT.get(returncode, f"error({returncode})")


def load_state(path):
    path = Path(path)
    if not path.exists():
        return {}
    return json.loads(path.read_text(encoding="utf-8"))


def save_state(path, state):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(state, indent=2) + "\n", encoding="utf-8")


def selfplay_command(args, gen, data_dir, net=None):
    # A node budget is reproducible across machines; a wall-clock budget is
    # not. When `--nodes` is set it is the only limit (the positional time is
    # forced to 0 so the clock cannot cut a different iteration on a slower
    # host).
    nodes = getattr(args, "nodes", 0)
    time_ms = 0 if nodes else args.time_ms
    cmd = [
        args.cargo, "run", "--release", "--bin", "selfplay", "--",
        str(args.games), str(args.depth), str(args.max_moves),
        str(args.workers), str(time_ms),
        "--out", str(data_dir),
        "--opening-plies", str(args.opening_plies),
        "--seed", str(args.seed + gen),
        "--adjudicate",
        "--adjudicate-margin", str(args.adjudicate_margin),
        "--adjudicate-plies", str(args.adjudicate_plies),
        "--diversity-plies", str(args.diversity_plies),
        "--top-k", str(args.top_k),
        "--temperature", str(args.temperature),
    ]
    if nodes:
        cmd += ["--nodes", str(nodes)]
    if net is not None:
        cmd += ["--net", str(net)]
    return cmd


def generation_number(path):
    match = GEN_RE.match(path.name)
    return int(match.group(1)) if match else -1


def training_data_dirs(work, current, window):
    """Data directories for the newest `window` generations (0 = all kept)."""
    generations = set(generation_dirs(work))
    generations.add(Path(current))
    ordered = sorted(generations, key=generation_number)
    if window > 0:
        ordered = ordered[-window:]
    # Newest first: dataset.load keeps the first duplicate position, so this
    # makes a fresh label win over the older copy of the same position.
    return [p / "data" for p in reversed(ordered)]


def validate_baseline(path):
    """Refuse a baseline that is missing or not a raw TKN1 network."""
    path = Path(path)
    if not path.exists():
        raise SystemExit(f"baseline network not found: {path}")
    with path.open("rb") as f:
        magic = f.read(4)
    if magic != b"TKN1":
        raise SystemExit(
            f"baseline is not a raw TKN1 network: {path} "
            "(a .tkn.zst must be decompressed for train.py --init)"
        )


def calibrate_command(args, data_dir):
    """Recalibrate the output-bucket thresholds from a fresh data directory.

    Changing thresholds changes the architecture hash, so it is only valid
    before the first generation and only when training starts from scratch.
    """
    return [
        args.python, str(ROOT / "training" / "calibrate_buckets.py"),
        str(data_dir), "--apply", "--force",
    ]


def train_command(args, gen, data_dirs, challenger, state_path, incumbent):
    if isinstance(data_dirs, (str, Path)):
        data_dirs = [data_dirs]
    cmd = [
        args.python, str(ROOT / "training" / "train.py"),
        *[str(d) for d in data_dirs],
        "--out", str(challenger),
        "--epochs", str(args.epochs),
        "--device", args.device,
        "--seed", str(args.seed + gen),
        "--save-state", str(state_path),
    ]
    if incumbent is not None:
        cmd += ["--init", str(incumbent)]
        # A warm start must not overwrite the incumbent with a fresh full-size
        # step; use the smaller warm-start rate for every later generation.
        warm_lr = getattr(args, "warm_lr", 0.0)
        if warm_lr and warm_lr > 0:
            cmd += ["--lr", str(warm_lr)]
    if args.bucket_balance:
        cmd += ["--bucket-balance"]
    return cmd


def sprt_command(args, challenger, incumbent):
    # match_race's SPRT is one-sided for side A: accepting H1 means A is
    # stronger by at least elo1. Put the challenger on side A so exit code 0
    # is exactly "promote the challenger".
    #
    # `--sprt-nodes` defaults to the self-play node budget so the gate is as
    # reproducible as the data it judges. Pass `--sprt-nodes 0` to use the
    # wall clock instead (faster on a busy machine, but machine-dependent).
    nodes = args.nodes if args.sprt_nodes is None else args.sprt_nodes
    time_ms = 0 if nodes else args.time_ms
    cmd = [
        args.cargo, "run", "--release", "--example", "match_race", "--",
        str(args.sprt_games), str(args.depth), str(args.depth),
        str(time_ms), str(args.opening_plies),
        f"netA={challenger}", f"netB={incumbent}",
        f"sprt={args.sprt_elo0}:{args.sprt_elo1}",
    ]
    if nodes:
        cmd.append(f"nodes={nodes}")
    return cmd


def run(cmd, dry_run=False):
    print("$ " + " ".join(map(str, cmd)))
    if dry_run:
        return 0
    return subprocess.call([str(c) for c in cmd], cwd=ROOT)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--generations", type=int, default=1, help="generations to run (including a resumed one)")
    ap.add_argument("--work-dir", default="gens", help="generation directories live here")
    ap.add_argument("--keep", type=int, default=3, help="sliding window: generation dirs to keep (0 = all)")
    ap.add_argument("--out-net", default="nets/tk.tkn", help="promoted network path")
    ap.add_argument("--baseline", default=None,
                    help="incumbent network for generation 0 (default: --out-net if it exists)")
    ap.add_argument("--calibrate-first-gen", action="store_true",
                    help="calibrate output buckets from generation 0 data before training "
                         "(changes the architecture hash, so training must start from scratch)")
    ap.add_argument("--manifest", default="models/manifest.json")
    ap.add_argument("--no-register", action="store_true",
                    help="do not append promoted networks to --manifest (pipeline tests)")
    ap.add_argument("--state", default=None, help="resume state JSON (default WORK_DIR/loop_state.json)")
    ap.add_argument("--dry-run", action="store_true", help="print the commands without running them")

    sp = ap.add_argument_group("self-play")
    sp.add_argument("--games", type=int, default=400)
    sp.add_argument("--depth", type=int, default=3)
    sp.add_argument("--max-moves", type=int, default=500)
    sp.add_argument("--workers", type=int, default=4)
    sp.add_argument("--time-ms", type=int, default=500,
                    help="wall-clock limit per move when --nodes is 0; "
                         "used as the SPRT gate limit only when --sprt-nodes 0")
    sp.add_argument("--nodes", type=int, default=100_000,
                    help="node budget per move; 0 = use --time-ms instead. "
                         "Node-limited self-play is reproducible across machines")
    sp.add_argument("--opening-plies", type=int, default=8)
    sp.add_argument("--adjudicate-margin", type=int, default=200_000,
                    help="material lead for adjudication (pawn = 500); the default "
                         "is large so games still reach endgames")
    sp.add_argument("--adjudicate-plies", type=int, default=8)
    sp.add_argument("--diversity-plies", type=int, default=16)
    sp.add_argument("--top-k", type=int, default=3)
    sp.add_argument("--temperature", type=float, default=150.0,
                    help="softmax temperature in engine units (pawn = 500)")
    sp.add_argument("--seed", type=int, default=1)

    tr = ap.add_argument_group("training")
    tr.add_argument("--epochs", type=int, default=10)
    tr.add_argument("--device", default="auto", choices=["auto", "cpu", "cuda", "mps"])
    tr.add_argument("--train-window", type=int, default=3,
                    help="train on the newest N generation directories (0 = all kept)")
    tr.add_argument("--warm-lr", type=float, default=5e-4,
                    help="learning rate when warm-starting from an incumbent (0 = train.py default)")
    tr.add_argument("--bucket-balance", action="store_true",
                    help="pass --bucket-balance to train.py in every generation")

    ga = ap.add_argument_group("gate")
    ga.add_argument("--sprt-games", type=int, default=400,
                    help="maximum games per gate (SPRT usually stops earlier)")
    ga.add_argument("--sprt-elo0", type=float, default=0.0)
    ga.add_argument("--sprt-elo1", type=float, default=50.0,
                    help="minimum gain the gate must prove; lower values need more games")
    ga.add_argument("--sprt-nodes", type=int, default=None,
                    help="node budget for the gate (default: --nodes; 0 = use --time-ms)")

    ap.add_argument("--cargo", default="cargo")
    ap.add_argument("--python", default=sys.executable)
    ap.add_argument("--no-bucket-lock", action="store_true")
    args = ap.parse_args()

    work = Path(args.work_dir)
    state_path = Path(args.state) if args.state else work / "loop_state.json"
    state = load_state(state_path)
    gen = int(state.get("next_generation", 0))
    best = state.get("best_net")
    if args.baseline is not None:
        # An explicit empty --baseline disables the --out-net auto-detection.
        best = args.baseline or None
    elif args.calibrate_first_gen and gen == 0:
        # Recalibrating changes the architecture hash, so any existing
        # network (including --out-net) is invalid for a warm start.
        best = None
    elif best is None and Path(args.out_net).exists():
        best = args.out_net
    best = str(best) if best else None

    if args.calibrate_first_gen:
        if args.baseline:
            raise SystemExit(
                "--calibrate-first-gen changes the bucket architecture; "
                "do not warm-start from --baseline in the same run"
            )
        if gen > 0:
            print("warning: --calibrate-first-gen only applies before generation 0; "
                  "the architecture was already calibrated")
        elif Path(args.out_net).exists():
            print(f"warning: --calibrate-first-gen ignores the existing {args.out_net} "
                  "(new bucket thresholds cannot warm-start an old network)")

    if best is not None:
        validate_baseline(best)
    else:
        print("warning: no incumbent network; generation 0 trains from scratch "
              "and is promoted without a SPRT gate. Pass --baseline to start "
              "from a verified network.")

    # A first-generation forced calibration re-freezes the lock itself, so it
    # is allowed to start from a stale lock.
    if not args.no_bucket_lock and not (args.calibrate_first_gen and gen == 0):
        bucket_lock.check(Arch())

    for _ in range(args.generations):
        gdir = generation_dir(work, gen)
        data_dir = gdir / "data"
        challenger = gdir / "challenger.tkn"
        checkpoint = gdir / "train_state.pt"
        if not args.dry_run:
            data_dir.mkdir(parents=True, exist_ok=True)

        print(f"\n=== generation {gen}: data -> {data_dir}"
              + (f" (self-play with {best})" if best else ""))
        if run(selfplay_command(args, gen, data_dir, best), args.dry_run) != 0:
            raise SystemExit(f"self-play failed in generation {gen}")

        if args.calibrate_first_gen and gen == 0:
            print("=== generation 0: calibrate output buckets from this data")
            if run(calibrate_command(args, data_dir), args.dry_run) != 0:
                raise SystemExit("bucket calibration failed")
            if not args.dry_run and not args.no_bucket_lock:
                bucket_lock.check(Arch())

        train_dirs = training_data_dirs(work, gdir, args.train_window)
        print(f"=== generation {gen}: train -> {challenger}"
              + (f" (warm start {best})" if best else " (from scratch)")
              + f" on {len(train_dirs)} generation dir(s)")
        if run(train_command(args, gen, train_dirs, challenger, checkpoint, best), args.dry_run) != 0:
            raise SystemExit(f"training failed in generation {gen}")

        if best is None:
            verdict = "promoted"
            promote = True
            print(f"=== generation {gen}: no incumbent, promoting the first network")
        else:
            print(f"=== generation {gen}: SPRT {challenger} vs {best}")
            rc = run(sprt_command(args, challenger, best), args.dry_run)
            verdict = sprt_verdict(rc)
            promote = verdict == "accepted"
            print(f"=== generation {gen}: verdict {verdict}")

        if args.dry_run:
            # Assume the gate accepts so the next generation's commands show
            # the real warm-start and self-play shape.
            verdict, promote = "dry-run", True

        if promote:
            if not args.dry_run:
                out = Path(args.out_net)
                out.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(challenger, out)
                if not args.no_register:
                    tk_regmodel.register(out, f"loop-gen-{gen:04d}", manifest_path=args.manifest)
            best = str(Path(args.out_net))
            state["best_net"] = best
            state["best_generation"] = gen
            print(f"=== generation {gen}: promoted -> {args.out_net}")
        else:
            print(f"=== generation {gen}: keeping {best}")

        state.setdefault("history", []).append({"generation": gen, "verdict": verdict})
        state["next_generation"] = gen + 1
        if not args.dry_run:
            save_state(state_path, state)
            prune_generations(work, args.keep)
        gen += 1

    print(f"\nloop done: {gen} generation(s) processed, best = {best}")


if __name__ == "__main__":
    main()
