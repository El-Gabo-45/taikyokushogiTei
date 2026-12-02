// Temporary diagnostic: play depth-1 self-play and check royal bookkeeping.
use taikyokushogi::{Board, Color};

fn royals(board: &Board, color: Color) -> usize {
    board
        .pieces(color)
        .iter()
        .filter(|(_, p)| p.is_royal())
        .count()
}

fn main() {
    let depth: u32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    let mut board = Board::initial();
    println!(
        "start royals B={} W={}",
        royals(&board, Color::Black),
        royals(&board, Color::White)
    );
    for ply in 1..=200 {
        if let Some(result) = board.game_result() {
            println!(
                "game over ply {ply}: {result:?} royals B={} W={}",
                royals(&board, Color::Black),
                royals(&board, Color::White)
            );
            break;
        }
        let r = board.search(depth, 0);
        let Some(mv) = r.best_move else {
            println!("no move at ply {ply}");
            break;
        };
        board.apply(&mv);
        println!(
            "ply {ply:2}: {}->{} score={} royals B={} W={}",
            mv.from(),
            mv.to(),
            r.score,
            royals(&board, Color::Black),
            royals(&board, Color::White)
        );
    }
}
