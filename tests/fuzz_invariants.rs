//! Deterministic fuzz-style invariants for the board core.
//!
//! These are property tests without a property-testing crate: a tiny LCG
//! drives thousands of random legal moves and the test asserts the properties
//! the engine relies on everywhere (incremental Zobrist hash, undo,
//! TSFEN round-trip). They are deliberately cheap enough to run in CI.
//!
//! Taikyoku Shogi is a good fuzz target: range captures, igui, lion
//! mid-captures and promotions all take different apply/undo paths, so a
//! random game hits far more special cases than a hand-written case list.

// Tests are allowed to fail loudly; the production `unwrap_used`/`expect_used`
// lints are aimed at libraries, not at assertion helpers in test code.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use taikyokushogi::{Board, Color};

/// SplitMix-like LCG: same sequence on every platform.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() >> 33) as usize % n
        }
    }
}

fn assert_hash_oracle(board: &Board, context: &str) {
    assert_eq!(
        board.hash(),
        board.recompute_hash(),
        "incremental hash diverged from full recompute ({context})"
    );
}

/// Every random move must apply and undo cleanly, and the incremental hash
/// must match a from-scratch recomputation at every step.
#[test]
fn random_apply_undo_preserves_hash_and_position() {
    let mut board = Board::initial();
    let mut rng = Rng::new(0x51A7_2026);
    let mut applied = 0u32;

    for step in 0..1_200 {
        if board.game_result().is_some() {
            board = Board::initial();
        }
        let moves = board.legal_moves();
        if moves.is_empty() {
            board = Board::initial();
            continue;
        }
        let mv = moves[rng.below(moves.len())];
        let before_tsfen = board.to_tsfen();
        let before_hash = board.hash();

        board.apply(&mv);
        applied += 1;
        assert_hash_oracle(&board, &format!("after applying `{mv}` at step {step}"));
        board.undo();

        assert_eq!(
            board.to_tsfen(),
            before_tsfen,
            "undo did not restore the position at step {step}"
        );
        assert_eq!(board.hash(), before_hash, "undo did not restore the hash");
    }

    assert!(
        applied > 500,
        "fuzz did not exercise enough moves ({applied})"
    );
}

/// TSFEN serialisation must round-trip the position hash (cells + side to
/// move). This catches promotion/igui encodings the apply/undo path might
/// accept but the serializer drops.
#[test]
fn tsfen_roundtrip_preserves_hash() {
    let mut board = Board::initial();
    let mut rng = Rng::new(0xF00D_1234);

    for _ in 0..120 {
        if board.game_result().is_some() {
            board = Board::initial();
        }
        let moves = board.legal_moves();
        if moves.is_empty() {
            board = Board::initial();
            continue;
        }
        board.apply(&moves[rng.below(moves.len())]);

        let tsfen = board.to_tsfen();
        let restored = Board::from_tsfen(&tsfen).expect("generated TSFEN must parse");
        assert_eq!(restored.hash(), restored.recompute_hash());
        assert_eq!(
            restored.hash(),
            board.hash(),
            "TSFEN round-trip changed the position hash:\n{tsfen}"
        );
        assert_eq!(restored.side_to_move(), board.side_to_move());
        assert_eq!(
            restored.piece_count(Color::Black),
            board.piece_count(Color::Black)
        );
        assert_eq!(
            restored.piece_count(Color::White),
            board.piece_count(Color::White)
        );
    }
}

/// A full-length random game (with restarts) must never leave the board in an
/// inconsistent state, and replaying its move list from the start must reach
/// the same hash.
#[test]
fn replaying_a_random_game_reaches_the_same_hash() {
    let mut board = Board::initial();
    let mut rng = Rng::new(0xBADC_0FFE);
    let mut played = Vec::new();

    for _ in 0..250 {
        if board.game_result().is_some() {
            break;
        }
        let moves = board.legal_moves();
        if moves.is_empty() {
            break;
        }
        let mv = moves[rng.below(moves.len())];
        board.apply(&mv);
        played.push(mv);
        assert_hash_oracle(&board, "during random game");
    }

    let mut replay = Board::initial();
    for (i, mv) in played.iter().enumerate() {
        replay.apply(mv);
        assert_hash_oracle(&replay, &format!("replay ply {i}"));
    }
    assert_eq!(replay.hash(), board.hash());
    assert_eq!(replay.to_tsfen(), board.to_tsfen());
}
