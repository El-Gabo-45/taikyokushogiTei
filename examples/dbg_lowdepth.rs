// Temporary diagnostic: low-depth royal blunders.
use taikyokushogi::{Board, Color, Move};

fn royals(b: &Board, c: Color) -> usize {
    b.pieces(c).iter().filter(|(_, p)| p.is_royal()).count()
}

fn captures_royal(b: &Board, mv: &Move) -> bool {
    let to = mv.to();
    b.get(to.row, to.col).is_some_and(|p| p.is_royal())
}

fn main() {
    let depth: u32 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(2);
    let stop_ply: u32 = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(40);
    let mut board = Board::initial();
    for ply in 1..=stop_ply {
        if let Some(r) = board.game_result() {
            println!("game over ply {ply}: {r:?}");
            break;
        }
        let stm = board.side_to_move();
        let r = board.search(depth, 0);
        let Some(mv) = r.best_move else {
            println!("no move ply {ply}");
            break;
        };
        println!(
            "ply {ply:2} {:?} score={} best={}->{} royals B={} W={}",
            stm,
            r.score,
            mv.from(),
            mv.to(),
            royals(&board, Color::Black),
            royals(&board, Color::White)
        );
        if ply >= 8 {
            let cands = taikyokushogi::root_candidates(6);
            for (m, s) in &cands {
                print!("   cand {}->{} score={}", m.from(), m.to(), s);
                let mut b2 = board.clone();
                b2.apply(m);
                let threats: Vec<String> = b2
                    .legal_moves()
                    .iter()
                    .filter(|x| captures_royal(&b2, x))
                    .map(|x| format!("{}->{}", x.from(), x.to()))
                    .collect();
                if !threats.is_empty() {
                    print!("  !! royal capture available: {threats:?}");
                }
                println!();
            }
            // After our chosen move, what does the opponent's search at the
            // remaining depth see?
            let mut b2 = board.clone();
            b2.apply(&mv);
            let reply = b2.search(depth.saturating_sub(1), 0);
            println!(
                "   -> opponent reply at d{}: score={} best={:?} static_eval={}",
                depth.saturating_sub(1),
                reply.score,
                reply.best_move.map(|m| (m.from(), m.to())),
                b2.evaluate()
            );
            if let Some(rm) = reply.best_move {
                let mut b3 = b2.clone();
                b3.apply(&rm);
                println!(
                    "      after reply: terminal={:?} static_eval={}",
                    b3.game_result(),
                    b3.evaluate()
                );
            }
        }
        board.apply(&mv);
        if ply == 10 {
            let fen = board.to_tsfen();
            std::fs::write("/tmp/pos.tsfen", &fen).unwrap();
            println!("TSFEN after ply 10 written ({} bytes)", fen.len());
        }
    }
}
