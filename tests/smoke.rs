// In tests, panic-on-failure is intentional: unwrap/expect turn a broken
// invariant into a failing test instead of silently passing.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    clippy::type_complexity,
    clippy::unreadable_literal,
    clippy::items_after_statements,
    clippy::format_push_string,
    clippy::similar_names
)]

//! Production smoke tests for the Taikyoku Shogi engine library.
//!
//! These tests exercise the public API directly, verifying the audit-fix items:
//!   1. igui `mid_sq` identity — `apply_by_coord` distinguishes moves from the
//!      same coordinates via `mid_sq`
//!   2. out-of-bounds coordinate rejection — returns `false`, no panic
//!   3. piece info — `piece_info("P")` returns valid data
//!   4. board state — `Board::initial()` is well-formed
//!   5. search — `Board::search()` returns a legal move at various depths
//!
//! Additionally, every search technique can be independently enabled/disabled
//! via `SearchConfig`, mirroring the CLI `--no-*` flags for ablation testing.
//!
//! Run with: `cargo test --test smoke`

use taikyokushogi::search::params::SearchConfig;
use taikyokushogi::{Board, Color};
// ── Tests ────────────────────────────────────────────────────────

#[test]
fn piece_info_p_returns_valid_data() {
    let info = piece_info("P").expect("piece P must exist");
    assert_eq!(info.abbrev, "P");
    assert_ne!(info.name, "");
    assert!(info.value > 0);
    assert_eq!(info.slides, vec![(0, 1)]);
    assert_eq!(info.jumps, Vec::<taikyokushogi::JumpDelta>::new());
    assert!(info.hook.is_none());
    assert_eq!(info.area, 0);
    assert_eq!(info.range_capture, Vec::<u8>::new());
}

#[test]
fn piece_info_unknown_returns_none() {
    assert!(piece_info("ZZZ").is_none());
}

#[test]
fn board_initial_is_well_formed() {
    let board = Board::initial();
    assert_eq!(board.side_to_move(), Color::Black);
    assert_eq!(board.move_number(), 1);
    assert_eq!(
        board.piece_count(Color::Black),
        board.piece_count(Color::White)
    );
    assert!(board.piece_count(Color::Black) > 0);
    assert!(board.game_result().is_none());
}

#[test]
fn board_has_36x36_cells() {
    let board = Board::initial();
    for r in 0..36 {
        for c in 0..36 {
            let _ = board.get(r, c);
        }
    }
}

#[test]
fn search_depth_two_returns_move() {
    let mut board = Board::initial();
    let r = board.search(2, 0);
    assert!(r.best_move.is_some(), "depth-2 search must return a move");
    assert!(r.nodes > 0);
    // Score should not be a mate score (position is not terminal).
    assert!(r.score.abs() < 1_000_000);
}

#[test]
fn search_depth_four_returns_move() {
    let mut board = Board::initial();
    let r = board.search(4, 0);
    assert!(r.best_move.is_some(), "depth-4 search must return a move");
    assert!(r.nodes > 0);
}

// ── Repetition handling ──────────────────────────────────────────

#[test]
fn search_short_circuits_a_completed_repetition_to_the_draw() {
    let mut ranks = String::new();
    for r in 0..35 {
        if r > 0 {
            ranks.push('/');
        }
        ranks.push_str("36");
    }
    ranks.push('/');
    ranks.push_str("4K15k15");
    let ts = format!("{ranks} b 1");
    let mut board = Board::from_tsfen(&ts).expect("valid TSFEN shuttle position");

    // Quiet king shuttle: each cycle moves both kings one square and back,
    // returning to the same position with Black to move. Three cycles complete
    // a threefold repetition, which must end as a draw.
    for _ in 0..3 {
        board
            .apply_by_coord((35, 4), (34, 4), false, None)
            .expect("black king shuffle must be legal");
        board
            .apply_by_coord((35, 20), (34, 20), false, None)
            .expect("white king shuffle must be legal");
        board
            .apply_by_coord((34, 4), (35, 4), false, None)
            .expect("black king shuffle must be legal in reverse");
        board
            .apply_by_coord((34, 20), (35, 20), false, None)
            .expect("white king shuffle must be legal in reverse");
    }
    assert!(
        board.repetition_reached(),
        "three-fold repetition must be detected"
    );
    assert_eq!(board.game_result(), Some(taikyokushogi::GameResult::Draw));
    let r = board.search(2, 0);
    assert_eq!(r.score, 0, "a completed repetition must score as a draw");
}

#[test]
fn search_prefers_a_continuation_over_an_immediate_repetition_draw() {
    let mut ranks = String::new();
    for r in 0..35 {
        if r > 0 {
            ranks.push('/');
        }
        ranks.push_str("36");
    }
    ranks.push('/');
    ranks.push_str("4K15k15");
    let mut board =
        Board::from_tsfen(&format!("{ranks} b 1")).expect("valid TSFEN shuttle position");

    board.apply_by_coord((35, 4), (34, 4), false, None).unwrap();
    board
        .apply_by_coord((35, 20), (34, 20), false, None)
        .unwrap();
    board.apply_by_coord((34, 4), (35, 4), false, None).unwrap();
    board
        .apply_by_coord((34, 20), (35, 20), false, None)
        .unwrap();
    board.apply_by_coord((35, 4), (34, 4), false, None).unwrap();
    board
        .apply_by_coord((35, 20), (34, 20), false, None)
        .unwrap();
    board.apply_by_coord((34, 4), (35, 4), false, None).unwrap();
    assert_eq!(board.repetition_count(), 2);

    let result = board.search(1, 0);
    let best_move = result.best_move.expect("search must return a move");
    assert_ne!(
        (best_move.from(), best_move.to()),
        (
            taikyokushogi::Square::new(34, 20),
            taikyokushogi::Square::new(35, 20)
        ),
        "the engine should prefer continuing over causing an immediate draw"
    );
}

#[test]
fn apply_by_coord_out_of_bounds_returns_false_no_panic() {
    let mut board = Board::initial();
    for &(fr, fc, tr, tc) in &[
        (36, 0, 35, 0),
        (0, 36, 35, 0),
        (35, 0, 36, 0),
        (35, 0, 35, 36),
        (100, 100, 101, 101),
    ] {
        assert!(
            board
                .apply_by_coord((fr, fc), (tr, tc), false, None)
                .is_err(),
            "apply_by_coord({fr},{fc}->{tr},{tc}) must return an error"
        );
    }
    assert_eq!(board.side_to_move(), Color::Black);
}

#[test]
fn apply_by_coord_legal_move_returns_true() {
    let mut board = Board::initial();
    let moves = board.legal_moves();
    assert_ne!(moves, [] as [taikyokushogi::Move; 0]);
    let m = &moves[0];
    let raw = m.raw();
    let fr = raw.from_sq as usize / 36;
    let fc = raw.from_sq as usize % 36;
    let tr = raw.to_sq as usize / 36;
    let tc = raw.to_sq as usize % 36;
    assert!(
        board
            .apply_by_coord((fr, fc), (tr, tc), false, None)
            .is_ok(),
        "legal move must be accepted"
    );
    assert_eq!(board.side_to_move(), Color::White);
}

#[test]
fn apply_by_coord_mid_sq_rejects_mismatch() {
    let mut board = Board::initial();
    let moves = board.legal_moves();
    assert_ne!(moves, [] as [taikyokushogi::Move; 0]);
    let m = &moves[0];
    let raw = m.raw();
    let fr = raw.from_sq as usize / 36;
    let fc = raw.from_sq as usize % 36;
    let tr = raw.to_sq as usize / 36;
    let tc = raw.to_sq as usize % 36;
    assert!(
        board
            .apply_by_coord((fr, fc), (tr, tc), false, None)
            .is_ok(),
        "mid_sq=None must match a normal move"
    );
    board.undo();
    assert!(
        board
            .apply_by_coord((fr, fc), (tr, tc), false, Some(500))
            .is_err(),
        "mid_sq=Some(500) must not match a normal move"
    );
    assert_eq!(board.side_to_move(), Color::Black);
}
// ── SearchConfig technique toggle tests ──────────────────────────────

/// Every technique flag can be independently disabled; a search still returns
/// a move. Mirrors the CLI `--no-*` flags.
#[test]
fn search_config_all_toggles_work() {
    // Production config: everything on.
    let mut board = Board::initial();
    let cfg = SearchConfig::production();
    let mut s = taikyokushogi::search::Searcher::with_config(cfg);
    let r = board.search_with(&mut s, 1, 0);
    assert!(r.best_move.is_some());

    // Disable each technique one at a time — none may crash.
    type Technique = (fn(&mut SearchConfig), &'static str);
    let techniques: Vec<Technique> = vec![
        (|c| c.set_razoring(false), "razoring"),
        (|c| c.set_reverse_futility(false), "rfp"),
        (|c| c.set_futility(false), "futility"),
        (|c| c.set_null_move_pruning(false), "null-move"),
        (|c| c.set_static_eval_prune(false), "static-eval-prune"),
        (|c| c.set_transposition_table(false), "tt"),
        (|c| c.set_killer_moves(false), "killers"),
        (|c| c.set_history_heuristic(false), "history"),
        (|c| c.set_counter_moves(false), "counter"),
        (|c| c.set_internal_iterative_deepening(false), "iid"),
        (|c| c.set_late_move_reductions(false), "lmr"),
        (|c| c.set_late_move_pruning(false), "lmp"),
        (|c| c.set_capture_beam(false), "beam"),
        (|c| c.set_hash_move_extension(false), "hash-ext"),
        (|c| c.set_quiescence(false), "quiescence"),
    ];

    for (disable, name) in techniques {
        let mut board = Board::initial();
        let mut cfg = SearchConfig::production();
        disable(&mut cfg);
        let mut s = taikyokushogi::search::Searcher::with_config(cfg);
        let r = board.search_with(&mut s, 1, 0);
        assert!(
            r.best_move.is_some(),
            "search with {name} disabled must return a move"
        );
    }
}
/// All techniques off (minimal config) still produces a best move — plain
/// alpha-beta is always correct.
#[test]
fn search_config_minimal_produces_move() {
    let mut board = Board::initial();
    let mut s = taikyokushogi::search::Searcher::with_config(SearchConfig::minimal());
    let r = board.search_with(&mut s, 3, 0);
    assert!(r.best_move.is_some());
    assert!(r.nodes > 0);
}

/// The board is not mutated by a search — side to move is unchanged.
#[test]
fn search_does_not_mutate_board() {
    let mut board = Board::initial();
    let before = board.side_to_move();
    let mut s = taikyokushogi::search::Searcher::with_config(SearchConfig::production());
    let _ = board.search_with(&mut s, 3, 0);
    assert_eq!(board.side_to_move(), before);
}
use taikyokushogi::piece_info;

// ── Piece database enumeration (used by GET /api/pieces) ─────────────

#[test]
fn all_pieces_matches_num_piece_types() {
    let all = taikyokushogi::all_pieces();
    assert_eq!(all.len(), taikyokushogi::num_piece_types());
    assert_eq!(all.len(), 301);

    let unique: std::collections::HashSet<&str> = all.iter().map(|p| p.abbrev).collect();
    assert_eq!(
        unique.len(),
        all.len(),
        "piece abbreviations must be unique"
    );

    assert!(all.iter().filter(|p| p.flags.is_royal()).count() >= 2);
    assert!(
        all.iter().filter(|p| p.betza.is_some()).count() > 100,
        "most pieces carry Betza movement notation"
    );
    assert!(all.iter().all(|p| !p.name.is_empty()));
}

#[test]
fn piece_info_by_id_matches_abbrev_lookup() {
    for id in [1u16, 2, 150, 300, 301] {
        let by_id = taikyokushogi::piece_info_by_id(id);
        let by_abbrev = piece_info(by_id.abbrev).expect("abbrev must resolve");
        assert_eq!(by_abbrev.name, by_id.name, "id {id}");
        assert_eq!(by_abbrev.value, by_id.value, "id {id}");
        assert_eq!(
            by_abbrev.flags.is_royal(),
            by_id.flags.is_royal(),
            "id {id}"
        );
        assert_eq!(by_abbrev.betza, by_id.betza, "id {id}");
        assert_eq!(
            by_abbrev.slide_directions, by_id.slide_directions,
            "id {id}"
        );
    }
}

#[test]
fn king_piece_info_has_royal_flag_and_betza() {
    let king = piece_info("K").expect("K exists");
    assert!(king.flags.is_royal());
    assert_eq!(king.name, "King");
    assert_eq!(king.betza, Some("Q2"));
    // The same entry appears in the full enumeration served by /api/pieces.
    let all = taikyokushogi::all_pieces();
    let from_list = all.iter().find(|p| p.abbrev == "K").expect("K in list");
    assert_eq!(from_list.name, "King");
    assert!(from_list.flags.is_royal());
    assert_eq!(from_list.betza, king.betza);
}

#[test]
fn version_constant_matches_package() {
    // build.rs keeps `git describe` metadata only when its base tag matches
    // the package version; otherwise VERSION is exactly CARGO_PKG_VERSION.
    assert!(
        taikyokushogi::VERSION.starts_with(env!("CARGO_PKG_VERSION")),
        "VERSION {} must start with CARGO_PKG_VERSION {}",
        taikyokushogi::VERSION,
        env!("CARGO_PKG_VERSION")
    );
    // The suffix, when present, must be a valid `-<count>-g<hash>` tail.
    let rest = &taikyokushogi::VERSION[env!("CARGO_PKG_VERSION").len()..];
    if !rest.is_empty() {
        let tail = rest
            .strip_prefix('-')
            .expect("version suffix starts with -");
        let (count, hash) = tail.split_once("-g").expect("suffix is -N-gHASH");
        assert!(count.chars().all(|c| c.is_ascii_digit()), "commit count");
        assert!(
            !hash.is_empty() && hash.chars().all(|c| c.is_ascii_hexdigit()),
            "git hash"
        );
    }
}

#[test]
fn build_info_is_populated() {
    let b = taikyokushogi::build_info();
    assert!(b.version.contains('.'), "{b:?}");
    assert!(!b.sha.is_empty(), "{b:?}");
    assert!(!b.date.is_empty(), "{b:?}");
    assert!(!b.rustc.is_empty(), "{b:?}");
    assert!(!b.target.is_empty(), "{b:?}");
    let banner = taikyokushogi::compiler_info();
    assert!(banner.contains(b.version));
    assert!(banner.contains(b.sha));
}
