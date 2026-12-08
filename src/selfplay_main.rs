#![allow(clippy::all, clippy::too_many_lines)]
use taikyokushogi::selfplay::{SelfPlayConfig, run_selfplay};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // args: <num_games> <depth> <max_moves> <num_workers> <time_limit_ms>
    let num_games = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(10);
    let depth = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2);
    let max_moves = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(500);
    let num_workers = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(4);
    let time_limit_ms = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(500);

    let out_dir_for_print = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .cloned()
        .unwrap_or_else(|| "training_data".to_string());
    println!("=== Taikyoku Shogi Self-Play ===");
    println!("Games:         {num_games}");
    println!("Depth:         {depth}");
    println!(
        "Max moves:     {}",
        if max_moves == 0 {
            "unlimited".to_string()
        } else {
            max_moves.to_string()
        }
    );
    println!("Workers:       {num_workers}");
    println!("Time limit/ms: {time_limit_ms}");
    println!("Data:          {out_dir_for_print}/");
    println!("SQLite:        {out_dir_for_print}/games.db");
    println!();

    // Optional flags: --net PATH  --out DIR  --seed N  --nodes N
    //                 --opening-plies N  --adjudicate
    //                 --adjudicate-margin N  --adjudicate-plies N
    //                 --adjudicate-draw-margin N --adjudicate-draw-plies N
    //                 --adjudicate-score-margin N --adjudicate-score-plies N
    //                 --diversity-plies N --top-k K --temperature T
    //                 --no-dedup --filter-tactical --max-abs-score N
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let has_flag = |name: &str| args.iter().any(|a| a == name);
    let net = flag("--net").map(|path| {
        std::sync::Arc::new(taikyokushogi::Network::load(&path).unwrap_or_else(|e| {
            eprintln!("error: cannot load network `{path}`: {e}");
            std::process::exit(2);
        }))
    });
    let out_dir = flag("--out").unwrap_or_else(|| "training_data".to_string());
    let config = SelfPlayConfig {
        opening_plies: flag("--opening-plies")
            .and_then(|v| v.parse().ok())
            .unwrap_or(8),
        seed: flag("--seed").and_then(|v| v.parse().ok()).unwrap_or(1),
        node_limit: flag("--nodes").and_then(|v| v.parse().ok()).unwrap_or(0),
        adjudicate: has_flag("--adjudicate"),
        adjudicate_margin: flag("--adjudicate-margin")
            .and_then(|v| v.parse().ok())
            .unwrap_or(200_000),
        adjudicate_plies: flag("--adjudicate-plies")
            .and_then(|v| v.parse().ok())
            .unwrap_or(8),
        adjudicate_draw_margin: flag("--adjudicate-draw-margin")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        adjudicate_draw_plies: flag("--adjudicate-draw-plies")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        adjudicate_score_margin: flag("--adjudicate-score-margin")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        adjudicate_score_plies: flag("--adjudicate-score-plies")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        top_k: flag("--top-k").and_then(|v| v.parse().ok()).unwrap_or(1),
        temperature: flag("--temperature")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0),
        diversity_plies: flag("--diversity-plies")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0),
        dedup: !has_flag("--no-dedup"),
        // Data keeps tactical positions by default; the trainer filters them.
        filter_tactical: has_flag("--filter-tactical"),
        max_abs_score: flag("--max-abs-score")
            .and_then(|v| v.parse().ok())
            .unwrap_or(100_000),
        net,
        num_games,
        num_workers,
        depth,
        time_limit_ms,
        max_moves,
        output_dir: out_dir.clone(),
        save_interval: 100,
        sqlite_path: Some(format!("{out_dir}/games.db")),
    };

    run_selfplay(Some(config));
}
