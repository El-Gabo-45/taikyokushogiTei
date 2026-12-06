"""Warm-start or resume a training run from an existing network/checkpoint.

Two sources are understood:

* a ``.tkn`` (or any file starting with the ``TKN1`` magic) is dequantised back
  to float tensors using the same scales as ``export.py`` (``x64`` for the
  feature transformer and the dense layers, ``x16`` for PSQT and the output);
* a PyTorch checkpoint: either a plain ``state_dict`` (what ``train.py
  --checkpoint`` writes) or the wrapped dictionary written by
  ``train.py --save-state`` / ``--resume``, which also carries the optimizer,
  the scheduler and the epoch counter.

``--init`` only copies the weights. ``--resume`` additionally restores the
optimizer/scheduler so a run continues exactly where it stopped. A TKN file
can only warm-start (there is no optimizer state to restore).
"""

import argparse
from pathlib import Path

import torch

from arch import FT_SCALE, FV_SCALE, Arch
from model import TKNet
import tkn

TKN_MAGIC = b"TKN1"


def is_tkn(path):
    with open(path, "rb") as f:
        return f.read(4) == TKN_MAGIC


def tkn_to_state(arch, net):
    """Float ``state_dict`` whose quantised round-trip loses almost nothing."""
    return {
        "ft.weight": torch.from_numpy(net.ft.astype("float32")) / FT_SCALE,
        "ft_bias": torch.from_numpy(net.ft_bias.astype("float32")) / FT_SCALE,
        "psqt.weight": torch.from_numpy(net.psqt.astype("float32")) / FV_SCALE,
        "fc0_w": torch.from_numpy(net.fc0_w.astype("float32")) / FT_SCALE,
        "fc0_b": torch.from_numpy(net.fc0_b.astype("float32")) / FT_SCALE,
        "fc1_w": torch.from_numpy(net.fc1_w.astype("float32")) / FT_SCALE,
        "fc1_b": torch.from_numpy(net.fc1_b.astype("float32")) / FT_SCALE,
        "fc2_w": torch.from_numpy(net.fc2_w.astype("float32")) / FV_SCALE,
        "fc2_b": torch.from_numpy(net.fc2_b.astype("float32")) / FV_SCALE,
    }


def _unwrap(obj):
    """Split a checkpoint into (state_dict, {optimizer, scheduler, epoch, ...}).

    Plain state_dicts are detected by having tensor values; anything else with
    a ``model``/``state_dict`` key is treated as a wrapped training state.
    """
    if isinstance(obj, dict):
        for key in ("model", "state_dict"):
            inner = obj.get(key)
            if isinstance(inner, dict):
                return inner, {k: v for k, v in obj.items() if k != key}
        if obj and all(torch.is_tensor(v) for v in obj.values()):
            return obj, {}
    raise ValueError("not a PyTorch state_dict or a train.py --save-state file")


def load_state(path, arch=None):
    """Return ``(state_dict, extra)`` from a TKN network or a checkpoint."""
    arch = arch or Arch()
    path = Path(path)
    if not path.exists():
        raise FileNotFoundError(path)
    if is_tkn(path):
        net = tkn.read(path, arch)  # validates arch hash, dimensions, thresholds
        return tkn_to_state(arch, net), {"source": "tkn", "path": str(path)}
    obj = torch.load(path, map_location="cpu", weights_only=True)
    state, extra = _unwrap(obj)
    extra.setdefault("source", "checkpoint")
    extra.setdefault("path", str(path))
    return {k: v.detach().cpu() for k, v in state.items()}, extra


def load_weights(model, path, arch=None):
    """Copy weights from `path` into `model`, returning the checkpoint extras."""
    state, extra = load_state(path, arch)
    model.load_state_dict(state, strict=True)
    return extra


def restore_training(model, path, arch, optimizer=None, scheduler=None):
    """Resume weights + optimizer + scheduler; returns metadata (``epoch``...)."""
    state, extra = load_state(path, arch)
    model.load_state_dict(state, strict=True)
    if optimizer is not None and "optimizer" in extra:
        optimizer.load_state_dict(extra["optimizer"])
    if scheduler is not None and "scheduler" in extra:
        scheduler.load_state_dict(extra["scheduler"])
    return extra


def count_epoch(extra):
    return int(extra.get("epoch", 0) or 0)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("source", help="TKN1 network or PyTorch checkpoint")
    ap.add_argument("--check", action="store_true", help="load into a fresh model and print a summary")
    args = ap.parse_args()

    arch = Arch()
    if not args.check:
        state, extra = load_state(args.source, arch)
        print(f"{args.source}: {extra['source']}, {len(state)} tensors")
        for name, value in state.items():
            print(f"  {name:12s} {tuple(value.shape)}")
        return

    model = TKNet(arch)
    extra = load_weights(model, args.source, arch)
    print(f"{args.source}: loaded ({extra['source']})")
    if "epoch" in extra:
        print(f"  epoch: {extra['epoch']}")
    if "best_val" in extra:
        print(f"  best validation loss: {extra['best_val']:.5f} (epoch {extra.get('best_epoch')})")


if __name__ == "__main__":
    main()
