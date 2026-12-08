"""Tests of the Python side of the NNUE pipeline.

  python -m unittest training/test_pipeline.py        (from the repo root)
  python -m unittest test_pipeline                    (from training/)

Set NNUE_BIN=target/release/nnue to also check the architecture hash against
the Rust build.
"""

import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))

import dataset
import tkn
from arch import NSQ, Arch
from export import quantize
from export_checkpoint import export_checkpoint
from features import feature_indices
from model import TKNet
from quantized_forward import evaluate, tdiv
from train import auto_scale, make_batch

ARCH = Arch()


def random_position(rng, n=300):
    sq = rng.choice(NSQ, size=n, replace=False)
    pt = rng.integers(1, len(ARCH.class_map), size=n)
    color = rng.integers(0, 2, size=n)
    return sq, pt, color


def as_data(positions, stm):
    """Wrap positions into a `dataset.Data` so make_batch can be reused.

    Every synthetic position counts as its own game (`game_id = i`): the
    train/val split in `train.py` groups samples by game, and independent
    positions must not be correlated through a shared id."""
    lens = np.array([len(p[0]) for p in positions])
    z = np.zeros(len(positions), dtype=np.int64)
    return dataset.Data(
        sq=np.concatenate([p[0] for p in positions]), pt=np.concatenate([p[1] for p in positions]),
        color=np.concatenate([p[2] for p in positions]), off=np.concatenate([[0], np.cumsum(lens)]),
        stm=np.asarray(stm), result=z, score=z, classic=z, ply=z,
        game_id=np.arange(len(positions), dtype=np.int64),
        best_from=-np.ones(len(positions), dtype=np.int32),
        best_to=-np.ones(len(positions), dtype=np.int32),
        best_promo=np.zeros(len(positions), dtype=np.int8),
        best_capture=np.zeros(len(positions), dtype=np.int8),
        hash=np.zeros(len(positions), dtype=np.uint64),
        has_move=np.zeros(len(positions), dtype=bool))


class FeatureTests(unittest.TestCase):
    def test_white_view_is_a_180_degree_rotation(self):
        # White's view of (square, own piece) == Black's view of the rotated square.
        for r, c in [(0, 0), (3, 17), (35, 35), (12, 30)]:
            sq, rot = r * 36 + c, (35 - r) * 36 + (35 - c)
            _, white = feature_indices(ARCH, [sq], [20], [1])
            black, _ = feature_indices(ARCH, [rot], [20], [0])
            self.assertEqual(white[0], black[0])

    def test_indices_in_range_and_unique(self):
        rng = np.random.default_rng(1)
        for _ in range(20):
            for idx in feature_indices(ARCH, *random_position(rng, 500)):
                self.assertTrue(idx.min() >= 0 and idx.max() < ARCH.dims)
                self.assertEqual(len(np.unique(idx)), len(idx))

    def test_bucket_boundaries(self):
        t = ARCH.thresholds
        self.assertEqual(ARCH.bucket(0), 0)
        self.assertEqual(ARCH.bucket(t[0] - 1), 0)
        self.assertEqual(ARCH.bucket(t[0]), 1)
        self.assertEqual(ARCH.bucket(t[-1]), 7)
        self.assertEqual(ARCH.bucket(804), 7)

    def test_tdiv_truncates_toward_zero(self):
        self.assertEqual([tdiv(-7, 2), tdiv(7, 2), tdiv(-8, 16), tdiv(15, 16)], [-3, 3, 0, 0])

    def test_arch_hash_matches_rust(self):
        exe = os.environ.get("NNUE_BIN")
        if not exe:
            self.skipTest("NNUE_BIN not set")
        with tempfile.TemporaryDirectory() as d:
            net = Path(d) / "r.tkn"
            subprocess.run([exe, "random-net", str(net)], check=True, capture_output=True)
            info = subprocess.run([exe, "info", str(net)], check=True, capture_output=True, text=True).stdout
            self.assertIn(ARCH.arch_hash().hex(), info)


class ModelTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        torch.manual_seed(0)
        m = TKNet(ARCH)
        with torch.no_grad():
            # Wide, non-trivial activations so every layer is exercised.
            m.ft.weight.normal_(0, 0.4)
            m.ft_bias.fill_(30.0)
            m.psqt.weight.zero_()
            m.fc0_b.normal_(0, 5.0)
            m.fc1_b.normal_(0, 5.0)
            m.fc2_b.normal_(0, 50.0)
        m.clamp_to_quant_range()
        cls.model = m
        rng = np.random.default_rng(3)
        cls.positions = [random_position(rng, int(rng.integers(40, 700))) for _ in range(30)]
        cls.stm = rng.integers(0, 2, size=len(cls.positions))

    def test_float_model_matches_integer_reference(self):
        """Quantisation must cost almost nothing: float forward vs integer forward."""
        d = as_data(self.positions, self.stm)
        batch = make_batch(ARCH, d, np.arange(len(self.positions)))
        with torch.no_grad():
            f = self.model(*batch).numpy()
        net, rep = quantize(self.model)
        self.assertFalse(any(rep.values()), rep)
        ints = np.array([evaluate(ARCH, net, *self.positions[i], int(self.stm[i]))["total"]
                         for i in range(len(self.positions))], dtype=np.float64)
        self.assertGreater(f.std(), 20.0, "test would be trivial: outputs do not vary")
        err = np.abs(f - ints)
        self.assertLess(err.mean(), 0.05 * f.std(), f"mean error {err.mean():.2f}, output std {f.std():.2f}")
        self.assertGreater(np.corrcoef(f, ints)[0, 1], 0.999)

    def test_export_roundtrip(self):
        net, _ = quantize(self.model)
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "n.tkn"
            tkn.write(p, ARCH, net)
            back = tkn.read(p, ARCH)
            for name in net.__dataclass_fields__:
                np.testing.assert_array_equal(getattr(net, name), getattr(back, name), err_msg=name)
            raw = p.read_bytes()
            for bad, what in [(raw[:-1], "truncated"), (raw + b"\0", "trailing"), (b"XXXX" + raw[4:], "magic")]:
                q = Path(d) / "bad.tkn"
                q.write_bytes(bad)
                with self.assertRaises(ValueError, msg=what):
                    tkn.read(q, ARCH)

    def test_checkpoint_exports_tkn(self):
        with tempfile.TemporaryDirectory() as d:
            checkpoint = Path(d) / "checkpoint.pt"
            network = Path(d) / "checkpoint.tkn"
            torch.save(self.model.state_dict(), checkpoint)
            export_checkpoint(checkpoint, network)
            loaded = tkn.read(network, ARCH)
            self.assertEqual(loaded.ft.shape[0], ARCH.dims)

    def test_material_init_equals_material_count(self):
        m = TKNet(ARCH)
        m.init_material(ARCH.class_values)
        with torch.no_grad():
            m.ft.weight.zero_()
            m.ft_bias.zero_()
            m.fc2_b.zero_()
            m.fc2_w.zero_()
        pos = self.positions[0]
        vals = np.minimum(np.array(ARCH.class_values, dtype=float), 30000)
        cls = np.array(ARCH.class_map)[pos[2 * 0 + 1]]
        for stm in (0, 1):
            d = as_data([pos], [stm])
            with torch.no_grad():
                got = m(*make_batch(ARCH, d, np.array([0]))).item()
            mine = pos[2] == stm
            want = vals[cls[mine]].sum() - vals[cls[~mine]].sum()
            self.assertAlmostEqual(got, want, delta=1.0)


class DatasetTests(unittest.TestCase):
    def test_auto_scale_maps_median_to_75_percent(self):
        s = auto_scale(np.array([-30000, 30000, 30000, -30000, 30000]))
        self.assertAlmostEqual(1 / (1 + np.exp(-30000 / s)), 0.75, places=2)

    def test_v2_roundtrip_and_dedup(self):
        import struct

        def record(pieces, hash, capture=0, promo=0):
            return (struct.pack("<BbiiHIHHBBQH", 1, 0, 1234, 5678, 9, 3,
                                10, 11, promo, capture, hash, len(pieces))
                    + b"".join(struct.pack("<HH", sq, pt | (color << 9))
                               for sq, pt, color in pieces))

        # A real Zobrist hash is an unsigned 64-bit value; the second one
        # overflows int64 on purpose (the reader used to reject it).
        high = 0xFEDC_BA98_7654_3210
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "samples_000.bin"
            body = record([(1, 2, 0), (3, 4, 1)], 111)
            body += record([(5, 6, 0)], high, capture=1)
            body += record([(7, 8, 1)], 111)  # duplicate position
            p.write_bytes(b"TKD1" + struct.pack("<HH", 2, 0) + body)
            data = dataset.load([d])
            self.assertEqual(len(data), 3)
            self.assertTrue(data.has_move.all())
            self.assertEqual(data.best_from.tolist()[1], 10)
            self.assertEqual(int(data.best_capture[1]), 1)
            self.assertEqual(data.hash.tolist()[:2], [111, high])
            self.assertEqual(data.dedup_mask().tolist(), [True, True, False])

    def test_multi_directory_game_ids_do_not_collide(self):
        import struct

        def record(game_id, hash):
            return (struct.pack("<BbiiHIHHBBQH", 1, 0, 1234, 5678, 9, game_id,
                                10, 11, 0, 0, hash, 1)
                    + struct.pack("<HH", 1, 2))

        # Each self-play output directory reserves its own id range, so the
        # same id can appear in two generation directories. Loading both for
        # training must remap them to disjoint ranges (otherwise the by-game
        # split mixes unrelated games).
        with tempfile.TemporaryDirectory() as d:
            first = Path(d) / "gen_0000" / "data"
            second = Path(d) / "gen_0001" / "data"
            for path, hash in ((first, 101), (second, 202)):
                path.mkdir(parents=True)
                (path / "samples_000.bin").write_bytes(
                    b"TKD1" + struct.pack("<HH", 2, 0) + record(3, hash)
                )
            data = dataset.load([first, second])
            self.assertEqual(len(data), 2)
            self.assertEqual(len(set(data.game_id.tolist())), 2)
            # Files from one directory still share the run's id space.
            (first / "samples_001.bin").write_bytes(
                b"TKD1" + struct.pack("<HH", 2, 0) + record(4, 303)
            )
            data = dataset.load([first])
            self.assertEqual(sorted(data.game_id.tolist()), [3, 4])

    def test_v1_is_still_readable(self):
        import struct

        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "samples_000.bin"
            rec = struct.pack("<BbiiHIH", 0, 1, 500, 400, 2, 7, 1) + struct.pack("<HH", 5, 3)
            p.write_bytes(b"TKD1" + struct.pack("<HH", 1, 0) + rec)
            data = dataset.load([d])
            self.assertEqual(len(data), 1)
            self.assertFalse(bool(data.has_move[0]))
            self.assertEqual(int(data.hash[0]), 0)
            self.assertTrue(data.dedup_mask().all())


class WarmStartTests(unittest.TestCase):
    def test_tkn_dequantises_to_the_same_weights(self):
        import warm_start

        torch.manual_seed(2)
        model = TKNet(ARCH)
        net, rep = quantize(model)
        self.assertFalse(any(rep.values()), rep)
        state = warm_start.tkn_to_state(ARCH, net)
        other = TKNet(ARCH)
        other.load_state_dict(state, strict=True)
        for (name, a), (_, b) in zip(model.state_dict().items(), other.state_dict().items(), strict=True):
            np.testing.assert_allclose(a.detach().numpy(), b.detach().numpy(),
                                       atol=1.0 / 16.0, err_msg=name)

    def test_load_tkn_weights(self):
        import warm_start

        torch.manual_seed(3)
        model = TKNet(ARCH)
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "n.tkn"
            net, _ = quantize(model)
            tkn.write(p, ARCH, net)
            target = TKNet(ARCH)
            extra = warm_start.load_weights(target, p, ARCH)
            self.assertEqual(extra["source"], "tkn")
            np.testing.assert_allclose(
                target.fc2_b.detach().numpy(), model.fc2_b.detach().numpy(),
                atol=1.0 / 16.0,
            )

    def test_resume_restores_optimizer_and_epoch(self):
        import warm_start

        model = TKNet(ARCH)
        opt = torch.optim.Adam(model.parameters(), lr=1e-3)
        sched = torch.optim.lr_scheduler.CosineAnnealingLR(opt, T_max=4)
        opt.zero_grad()
        model.fc2_b.sum().backward()
        opt.step()
        sched.step()
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "state.pt"
            torch.save({"model": model.state_dict(), "optimizer": opt.state_dict(),
                        "scheduler": sched.state_dict(), "epoch": 2,
                        "best_val": 0.25, "best_epoch": 1}, p)
            fresh = TKNet(ARCH)
            fresh_opt = torch.optim.Adam(fresh.parameters(), lr=1e-3)
            fresh_sched = torch.optim.lr_scheduler.CosineAnnealingLR(fresh_opt, T_max=4)
            extra = warm_start.restore_training(fresh, p, ARCH, fresh_opt, fresh_sched)
            self.assertEqual(warm_start.count_epoch(extra), 2)
            self.assertAlmostEqual(float(extra["best_val"]), 0.25)
            self.assertEqual(fresh_sched.last_epoch, sched.last_epoch)
            np.testing.assert_allclose(fresh.fc2_b.detach().numpy(), model.fc2_b.detach().numpy())


class BucketLockTests(unittest.TestCase):
    def test_freeze_and_mismatch(self):
        import bucket_lock

        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / "lock.json"
            bucket_lock.freeze(ARCH, path)
            self.assertTrue(bucket_lock.check(ARCH, path, strict=True))
            locked = path.read_text()
            bad = locked.replace(str(ARCH.thresholds[0]), str(ARCH.thresholds[0] + 1), 1)
            path.write_text(bad)
            with self.assertRaises(SystemExit):
                bucket_lock.check(ARCH, path, strict=True)

    def test_committed_lock_matches_arch(self):
        import bucket_lock

        self.assertTrue(bucket_lock.check(ARCH, strict=True))


class LoopTests(unittest.TestCase):
    def test_prune_keeps_the_newest_dirs(self):
        import tempfile

        import nnue_loop

        with tempfile.TemporaryDirectory() as d:
            for g in range(5):
                nnue_loop.generation_dir(d, g).mkdir()
            (Path(d) / "gen_bad").mkdir()
            nnue_loop.prune_generations(d, 2)
            names = [p.name for p in nnue_loop.generation_dirs(d)]
            self.assertEqual(names, ["gen_0003", "gen_0004"])
            self.assertTrue((Path(d) / "gen_bad").exists())

    def test_training_window_uses_the_newest_generations(self):
        import tempfile

        import nnue_loop

        with tempfile.TemporaryDirectory() as d:
            for g in range(5):
                (nnue_loop.generation_dir(d, g) / "data").mkdir(parents=True)
            current = nnue_loop.generation_dir(d, 4)
            dirs = nnue_loop.training_data_dirs(d, current, 3)
            # Newest first, so dataset.load keeps a fresh duplicate label.
            self.assertEqual([p.parent.name for p in dirs],
                             ["gen_0004", "gen_0003", "gen_0002"])
            self.assertEqual(len(nnue_loop.training_data_dirs(d, current, 0)), 5)

    def test_baseline_must_be_a_raw_tkn1_network(self):
        import tempfile

        import nnue_loop

        with tempfile.TemporaryDirectory() as d:
            fake = Path(d) / "teacher.tkn"
            fake.write_text("winner\n", encoding="utf-8")
            with self.assertRaises(SystemExit):
                nnue_loop.validate_baseline(fake)
            with self.assertRaises(SystemExit):
                nnue_loop.validate_baseline(Path(d) / "missing.tkn")
            real = Path(d) / "real.tkn"
            real.write_bytes(b"TKN1" + b"\x00" * 16)
            nnue_loop.validate_baseline(real)

    def test_sprt_exit_codes(self):
        import nnue_loop

        self.assertEqual(nnue_loop.sprt_verdict(0), "accepted")
        self.assertEqual(nnue_loop.sprt_verdict(1), "rejected")
        self.assertEqual(nnue_loop.sprt_verdict(3), "inconclusive")
        self.assertTrue(nnue_loop.sprt_verdict(2).startswith("error"))

    def test_commands_include_warm_start_and_diversity(self):
        from argparse import Namespace

        import nnue_loop

        args = Namespace(cargo="cargo", python="python", games=10, depth=3,
                         max_moves=500, workers=2, time_ms=100, nodes=100_000,
                         opening_plies=6, seed=4, adjudicate=False,
                         adjudicate_margin=200_000, adjudicate_plies=8,
                         diversity_plies=12, top_k=3, temperature=150.0,
                         epochs=2, device="cpu", warm_lr=5e-4, train_window=2,
                         bucket_balance=True, sprt_games=50, sprt_elo0=0.0,
                         sprt_elo1=10.0, sprt_nodes=None)
        data = Path("/tmp/gen/data")
        sp = nnue_loop.selfplay_command(args, 2, data, "best.tkn")
        self.assertIn("--seed", sp)
        self.assertEqual(sp[sp.index("--seed") + 1], "6")
        self.assertEqual(sp[sp.index("--diversity-plies") + 1], "12")
        self.assertEqual(sp[sp.index("--adjudicate-margin") + 1], "200000")
        self.assertEqual(sp[sp.index("--nodes") + 1], "100000")
        # The clock is disabled so the node budget is the only limit.
        self.assertEqual(sp[10], "0")
        self.assertEqual(sp[sp.index("--net") + 1], "best.tkn")

        dirs = [Path("/tmp/gen_0001/data"), data]
        tr = nnue_loop.train_command(args, 2, dirs, Path("ch.tkn"), Path("s.pt"), "best.tkn")
        self.assertIn("--init", tr)
        self.assertEqual(tr[tr.index("--init") + 1], "best.tkn")
        self.assertEqual(tr[2:4], [str(d) for d in dirs])
        # A warm start uses the smaller rate instead of train.py's 2e-3.
        self.assertEqual(tr[tr.index("--lr") + 1], "0.0005")
        self.assertIn("--bucket-balance", tr)
        cold = nnue_loop.train_command(args, 0, data, Path("ch.tkn"), Path("s.pt"), None)
        self.assertNotIn("--lr", cold)
        self.assertNotIn("--init", cold)
        gate = nnue_loop.sprt_command(args, "ch.tkn", "best.tkn")
        # match_race's SPRT is one-sided for A: the challenger must be A, so
        # exit 0 (H1 accepted) means "promote the challenger".
        self.assertIn("netA=ch.tkn", gate)
        self.assertIn("netB=best.tkn", gate)
        self.assertIn("sprt=0.0:10.0", gate)
        # By default the gate uses the same reproducible node budget as the
        # self-play data, not the wall clock.
        self.assertEqual(gate[9], "0")
        self.assertIn("nodes=100000", gate)
        args.sprt_nodes = 0
        clock_gate = nnue_loop.sprt_command(args, "ch.tkn", "best.tkn")
        self.assertEqual(clock_gate[9], "100")
        self.assertFalse(any(g.startswith("nodes=") for g in clock_gate))

    def test_calibration_only_comes_from_generation_zero(self):
        from argparse import Namespace

        import nnue_loop

        args = Namespace(python="python")
        cmd = nnue_loop.calibrate_command(args, Path("/tmp/gen/data"))
        self.assertEqual(cmd[1:3], [str(nnue_loop.ROOT / "training" / "calibrate_buckets.py"),
                                    "/tmp/gen/data"])
        self.assertEqual(cmd[-2:], ["--apply", "--force"])


if __name__ == "__main__":
    unittest.main()
