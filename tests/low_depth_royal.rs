//! Regression: a shallow search must not hang a royal.
//!
//! Taikyoku has no check, so the only losing move is allowing the opponent to
//! capture the last royal. A 1-ply search used to be blind to that reply and
//! happily played a move after which the opponent captured a royal. This
//! position is the 9-ply prefix of a real depth-2 game that lost this way; the
//! engine played (31,17)->(28,18) and Black answered (33,17)->(0,17).

use taikyokushogi::{Board, Move};

fn apply_coords(board: &mut Board, from: (usize, usize), to: (usize, usize)) {
    let mv: Move = board
        .legal_moves()
        .into_iter()
        .find(|m| {
            m.from().row == from.0
                && m.from().col == from.1
                && m.to().row == to.0
                && m.to().col == to.1
        })
        .unwrap_or_else(|| panic!("move {from:?}->{to:?} is not legal"));
    board.apply(&mv);
}

fn hangs_a_royal(board: &Board, mv: &Move) -> bool {
    let mut after = board.clone();
    after.apply(mv);
    after.legal_moves().iter().any(|reply| {
        let to = reply.to();
        after
            .get(to.row, to.col)
            .is_some_and(|piece| piece.is_royal())
    })
}

#[test]
fn depth_one_does_not_hang_a_royal() {
    let mut board = Board::initial();
    // The exact 9-ply prefix that led to the depth-2 blunder.
    apply_coords(&mut board, (32, 17), (1, 17));
    apply_coords(&mut board, (5, 16), (1, 17));
    apply_coords(&mut board, (32, 18), (31, 17));
    apply_coords(&mut board, (1, 17), (31, 17));
    apply_coords(&mut board, (33, 30), (3, 30));
    apply_coords(&mut board, (2, 29), (3, 30));
    apply_coords(&mut board, (33, 31), (2, 0));
    apply_coords(&mut board, (1, 0), (2, 0));
    apply_coords(&mut board, (34, 32), (2, 0));

    let result = board.search(1, 0);
    let best = result
        .best_move
        .unwrap_or_else(|| panic!("depth-1 search must return a move"));
    assert!(
        !hangs_a_royal(&board, &best),
        "depth-1 search played {best}, which allows an immediate royal capture"
    );
}
