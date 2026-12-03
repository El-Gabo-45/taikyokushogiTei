"""Export a saved PyTorch NNUE checkpoint as a validated TKN1 network."""

import argparse
import sys
from pathlib import Path

import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))

from arch import Arch
from export import export
from model import TKNet


def export_checkpoint(checkpoint_path, output_path, allow_clip=False):
    arch = Arch()
    model = TKNet(arch)
    state = torch.load(checkpoint_path, map_location="cpu", weights_only=True)
    model.load_state_dict(state, strict=True)
    model.eval()
    return export(model, arch, output_path, allow_clip=allow_clip)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkpoint", help="PyTorch state_dict checkpoint (.pt)")
    parser.add_argument("--out", required=True, help="output TKN1 network (.tkn)")
    parser.add_argument("--allow-clip", action="store_true",
                        help="allow saturated weights (normally treated as an error)")
    args = parser.parse_args()
    export_checkpoint(args.checkpoint, args.out, allow_clip=args.allow_clip)


if __name__ == "__main__":
    main()
