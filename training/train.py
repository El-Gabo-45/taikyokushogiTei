#!/usr/bin/env python3
"""Train the NNUE "S" network from self-play data and export a TKN1 file.

  cargo run --release --bin selfplay -- 200 3 0 4 500 --out data --opening-plies 8
  python training/calibrate_buckets.py data --apply      # once, then rebuild the engine
  python training/train.py data --out net.tkn

Target: MSE between sigmoid(prediction / SC) and
        lambda * sigmoid(search_score / SC) + (1 - lambda) * (result + 1) / 2
with SC chosen from the data (median |score| -> 75 % win probability). The unit gate runs first and refuses to train on
labels whose scale does not match the engine.
"""

import argparse
import csv
import time
from pathlib import Path

import bucket_lock
import check_label_units
import dataset
import numpy as np
import torch
import warm_start
from arch import OUT_BUCKETS, Arch
from export import export
from features import feature_indices
from model import TKNet


def auto_scale(scores):
    """Sigmoid scale SC such that the median |score| maps to a 75 % win
    probability: SC = median / ln(3). Taikyoku piece values span 500..20000, so
    a fixed "N pawns" rule would saturate most labels; the data decides."""
    med = float(np.median(np.abs(scores)))
    return float(np.clip(med / np.log(3.0), 2000.0, 200000.0))


def make_batch(arch, d, ids, device: str | torch.device = "cpu"):
    """EmbeddingBag inputs for the samples `ids` (vectorised, no per-piece loops)."""
    starts, lens = d.off[ids], d.npieces[ids]
    ent = dataset.gather_entries(starts, lens)
    i0, i1 = feature_indices(arch, d.sq[ent], d.pt[ent], d.color[ent])
    off = np.concatenate([[0], np.cumsum(lens)[:-1]])
    bucket = np.array([arch.bucket(int(n)) for n in lens])

    def t(a, dt=torch.long):
        return torch.as_tensor(a, dtype=dt, device=device)
    return t(i0), t(off), t(i1), t(off), t(d.stm[ids]), t(bucket)


def targets(d, ids, lam, sc, device: str | torch.device = "cpu"):
    score = torch.as_tensor(d.score[ids], dtype=torch.float32, device=device)
    res = torch.as_tensor((d.result[ids] + 1) / 2.0, dtype=torch.float32, device=device)
    return lam * torch.sigmoid(score / sc) + (1 - lam) * res


def resolve_device(name):
    """`auto` picks cuda, then Apple MPS, then cpu; explicit devices must exist."""
    if name == "auto":
        if torch.cuda.is_available():
            return torch.device("cuda")
        if getattr(torch.backends, "mps", None) and torch.backends.mps.is_available():
            return torch.device("mps")
        return torch.device("cpu")
    d = torch.device(name)
    if d.type == "cuda" and not torch.cuda.is_available():
        raise SystemExit("--device cuda requested but torch.cuda is not available")
    if d.type == "mps" and not (
        getattr(torch.backends, "mps", None) and torch.backends.mps.is_available()
    ):
        raise SystemExit("--device mps requested but torch.backends.mps is not available")
    return d


def device_check(model, arch, d, ids, batch, device):
    """Equivalence guard: one fixed batch evaluated on cpu and on `device`.

    Catches wrong-dtype/wrong-device transfer mistakes before they silently
    ruin a paid GPU training run. Run it once on the rented box:
    `python training/train.py data --device cuda --device-check ...`.
    """
    if device.type == "cpu":
        print("device check: cpu-only, nothing to compare")
        return
    state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}
    ref = TKNet(arch)
    ref.load_state_dict(state)
    ref.eval()
    with torch.no_grad():
        b = ids[:batch]
        pred_cpu = ref(*make_batch(arch, d, b, device="cpu"))
        pred_dev = model(*make_batch(arch, d, b, device=device)).detach().cpu()
    diff = float((pred_dev - pred_cpu).abs().max())
    print(f"device check: max |pred_cpu - pred_{device.type}| = {diff:.2e}")
    if diff > 1e-2:
        raise SystemExit(
            f"device check FAILED (diff {diff:.2e}) — cpu/{device.type} transfers are inconsistent"
        )


def tactical_mask(d):
    """Capture or promotion best moves, only present in TKD1 v2 files."""
    return d.has_move & ((d.best_capture != 0) | (d.best_promo != 0))


def bucket_ids(arch, d, ids):
    lens = d.npieces[ids]
    return np.array([arch.bucket(int(n)) for n in lens])


def bucket_balanced_probabilities(arch, d, ids):
    """Per-sample draw probability that gives every output bucket equal mass."""
    buckets = bucket_ids(arch, d, ids)
    counts = np.bincount(buckets, minlength=OUT_BUCKETS).astype(np.float64)
    weights = np.zeros(len(ids), dtype=np.float64)
    for k in range(OUT_BUCKETS):
        sel = buckets == k
        weights[sel] = 1.0 / counts[k] if counts[k] else 0.0
    return weights / weights.sum() if weights.sum() else None


def evaluate_loss(model, arch, d, ids, lam, sc, batch, device: str | torch.device = "cpu"):
    model.eval()
    tot, n = 0.0, 0
    with torch.no_grad():
        for s in range(0, len(ids), batch):
            b = ids[s:s + batch]
            pred = model(*make_batch(arch, d, b, device=device))
            loss = ((torch.sigmoid(pred / sc) - targets(d, b, lam, sc, device)) ** 2).sum().item()
            tot, n = tot + loss, n + len(b)
    model.train()
    return tot / max(n, 1)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("data", nargs="+", help="samples_*.bin files or directories")
    ap.add_argument("--out", default="net.tkn")
    ap.add_argument("--epochs", type=int, default=10)
    ap.add_argument("--batch", type=int, default=512)
    ap.add_argument("--lr", type=float, default=2e-3)
    ap.add_argument("--lambda", dest="lam", type=float, default=0.7, help="weight of the search score vs the game result")
    ap.add_argument("--scale", type=float, default=None, help="sigmoid scale SC (default: from the data)")
    ap.add_argument("--psqt-lr", type=float, default=2.0, help="learning rate of the PSQT (engine units, ~thousands)")
    ap.add_argument("--bias-lr", type=float, default=1.0, help="learning rate of the output bias (engine units)")
    ap.add_argument("--no-material-init", action="store_true", help="start the PSQT at zero instead of material values")
    ap.add_argument("--max-abs-score", type=int, default=100_000, help="drop mate-like scores")
    ap.add_argument("--val-fraction", type=float, default=0.05)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--skip-unit-gate", action="store_true")
    ap.add_argument("--allow-clip", action="store_true")
    ap.add_argument("--checkpoint", default=None, help="save the float model here after every epoch")
    ap.add_argument("--checkpoint-best", default=None, help="save the best-validation state here")
    ap.add_argument("--init", default=None,
                    help="warm-start the weights from a TKN1 network or a PyTorch checkpoint")
    ap.add_argument("--resume", default=None,
                    help="resume weights + optimizer + scheduler from a --save-state checkpoint")
    ap.add_argument("--save-state", default=None,
                    help="save a resumable state (model, optimizer, scheduler, epoch) after every epoch")
    ap.add_argument("--keep-tactical", action="store_true",
                    help="keep capture/promotion best moves (TKD1 v2); default drops them")
    ap.add_argument("--no-dedup", action="store_true",
                    help="keep duplicate positions (TKD1 v2 stores a Zobrist hash)")
    ap.add_argument("--bucket-balance", action="store_true",
                    help="oversample rare piece-count buckets while training")
    ap.add_argument("--log-csv", default=None, help="append epoch loss rows to this CSV file")
    ap.add_argument("--no-bucket-lock", action="store_true",
                    help="skip the rules/nnue_buckets.lock.json architecture check")
    ap.add_argument("--device", default="auto", choices=["cpu", "cuda", "mps", "auto"],
                    help="training device (auto = cuda, then Apple MPS, then cpu)")
    ap.add_argument("--device-check", action="store_true",
                    help="compare one batch cpu vs the chosen device before training")
    args = ap.parse_args()

    device = resolve_device(args.device)
    print(f"device: {device}")

    torch.manual_seed(args.seed)
    rng = np.random.default_rng(args.seed)
    arch = Arch()
    if not args.no_bucket_lock:
        # Bucket thresholds are part of the architecture hash: a stale lock
        # means every warm start is invalid, so refuse before hours of training.
        bucket_lock.check(arch)

    d = dataset.load(args.data)
    print(f"loaded {len(d)} samples ({int(d.npieces.mean())} pieces on average)")
    if not args.skip_unit_gate:
        ok, slope, corr = check_label_units.check(d)
        if not ok:
            raise SystemExit("unit gate failed: labels are not on the engine's scale (see check_label_units.py)")

    # TKD1 v2 stores the searched best move and a Zobrist hash. Drop tactical
    # labels (noisy as static-eval targets) and duplicate positions before the
    # game split so validation never sees a near-copy of a training position.
    if not args.keep_tactical and d.has_move.any():
        tact = tactical_mask(d)
        d = d.subset(~tact)
        print(f"{int(tact.sum())} tactical samples dropped (capture/promotion best moves)")
    if not args.no_dedup:
        before = len(d)
        d = d.subset(d.dedup_mask())
        if len(d) != before:
            print(f"{before - len(d)} duplicate positions dropped")

    d = d.subset(np.abs(d.score) < args.max_abs_score)
    if len(d) == 0:
        raise SystemExit(
            "no samples left after filtering "
            "(try --keep-tactical, --no-dedup or a higher --max-abs-score)"
        )
    sc = args.scale or auto_scale(d.score)
    print(f"{len(d)} samples after filtering; sigmoid scale SC = {sc:.0f}")

    # ── Split by game, not by position ──────────────────────────────
    # Positions from the same game are highly correlated. Splitting by
    # individual positions would leak training data into validation.
    # Instead, group samples by game_id, shuffle games, and allocate
    # whole games to train or validation.
    game_ids = np.unique(d.game_id)
    rng.shuffle(game_ids)
    nval_games = max(1, int(len(game_ids) * args.val_fraction))
    val_game_ids = set(game_ids[:nval_games].tolist())
    train_game_ids = set(game_ids[nval_games:].tolist())

    val_mask = np.isin(d.game_id, list(val_game_ids))
    train_mask = np.isin(d.game_id, list(train_game_ids))

    val_ids = np.flatnonzero(val_mask)
    train_ids = np.flatnonzero(train_mask)
    if len(train_ids) == 0:
        raise SystemExit(
            "the game split left no training samples (generate data from more than one game)"
        )
    model = TKNet(arch)
    model.to(device)
    special = {id(model.psqt.weight), id(model.fc2_b)}
    opt = torch.optim.Adam([
        {"params": [p for p in model.parameters() if id(p) not in special], "lr": args.lr},
        {"params": [model.psqt.weight], "lr": args.psqt_lr},
        {"params": [model.fc2_b], "lr": args.bias_lr},
    ])
    sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=max(1, args.epochs))

    start_epoch = 0
    best_val = float("inf")
    best_epoch = 0
    best_state = None
    init_meta = {}
    if args.resume:
        init_meta = warm_start.restore_training(model, args.resume, arch, opt, sched)
        # `--epochs` is the total budget; resuming with a larger value extends
        # the cosine schedule instead of pinning it to the old T_max.
        sched.T_max = max(1, args.epochs)
        start_epoch = warm_start.count_epoch(init_meta)
        best_val = float(init_meta.get("best_val", best_val))
        best_epoch = int(init_meta.get("best_epoch", 0) or 0)
        saved_best = init_meta.get("best_model")
        if isinstance(saved_best, dict):
            best_state = {k: v.detach().cpu() for k, v in saved_best.items()}
        else:
            # Older checkpoints have no saved best model: let the remaining
            # epochs decide what to export.
            best_val, best_epoch = float("inf"), start_epoch
        print(f"resumed {args.resume} at epoch {start_epoch} (best val {best_val:.5f})")
    elif args.init:
        init_meta = warm_start.load_weights(model, args.init, arch)
        print(f"warm-started weights from {args.init} ({init_meta['source']})")
    elif not args.no_material_init:
        model.init_material(arch.class_values)

    if args.device_check:
        device_check(model, arch, d, train_ids, args.batch, device)

    balance = None
    if args.bucket_balance:
        balance = bucket_balanced_probabilities(arch, d, train_ids)
        if balance is None:
            print("bucket balance: no samples, disabled")
        else:
            print("bucket balance: enabled (rare piece counts oversampled)")

    csv_writer = None
    if args.log_csv:
        path = Path(args.log_csv)
        path.parent.mkdir(parents=True, exist_ok=True)
        new = not path.exists()
        fh = path.open("a", newline="", encoding="utf-8")
        csv_writer = csv.writer(fh)
        if new:
            csv_writer.writerow(["epoch", "train", "val", "lr", "seconds"])
        fh.flush()

    t0 = time.time()
    for ep in range(start_epoch, args.epochs):
        if balance is None:
            perm = rng.permutation(train_ids)
        else:
            perm = rng.choice(train_ids, size=len(train_ids), replace=True, p=balance)
        run, cnt = 0.0, 0
        for s in range(0, len(perm), args.batch):
            b = perm[s:s + args.batch]
            pred = model(*make_batch(arch, d, b, device=device))
            loss = torch.mean(
                (torch.sigmoid(pred / sc) - targets(d, b, args.lam, sc, device)) ** 2
            )
            opt.zero_grad()
            loss.backward()
            opt.step()
            model.clamp_to_quant_range()
            run, cnt = run + loss.item() * len(b), cnt + len(b)
        lr_used = sched.get_last_lr()[0]
        sched.step()
        val = evaluate_loss(model, arch, d, val_ids, args.lam, sc, args.batch, device)
        elapsed = time.time() - t0
        print(f"epoch {ep + 1}/{args.epochs}  train {run / cnt:.5f}  val {val:.5f}  ({elapsed:.0f}s)")
        if csv_writer is not None:
            csv_writer.writerow([ep + 1, f"{run / cnt:.6f}", f"{val:.6f}",
                                 f"{lr_used:.6g}", f"{elapsed:.1f}"])
            fh.flush()
        if args.checkpoint:
            # Keep checkpoints device-agnostic so they can be resumed anywhere.
            torch.save({k: v.detach().cpu() for k, v in model.state_dict().items()}, args.checkpoint)
        if val < best_val:
            best_val, best_epoch = val, ep + 1
            best_state = {k: v.detach().cpu().clone() for k, v in model.state_dict().items()}
            if args.checkpoint_best:
                torch.save(best_state, args.checkpoint_best)
        if args.save_state:
            # Full resumable state: weights, optimizer moments, LR schedule and
            # which epoch/validation result the run reached.
            torch.save({
                "model": {k: v.detach().cpu() for k, v in model.state_dict().items()},
                "optimizer": opt.state_dict(),
                "scheduler": sched.state_dict(),
                "epoch": ep + 1,
                "best_val": best_val,
                "best_epoch": best_epoch,
                "best_model": best_state,
                "arch_hash": arch.arch_hash().hex(),
            }, args.save_state)

    if csv_writer is not None:
        fh.close()

    # Export the BEST validation state, not the last epoch: later epochs can
    # overfit and validate strictly worse, and the TKN file is what ships.
    if best_state is not None:
        model.load_state_dict(best_state)
        print(f"exporting best-validation state (epoch {best_epoch}, val {best_val:.5f})")
    model.to("cpu")
    export(model, arch, args.out, allow_clip=args.allow_clip)


if __name__ == "__main__":
    main()
