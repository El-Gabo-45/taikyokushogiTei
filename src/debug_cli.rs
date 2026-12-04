#[path = "cli.rs"]
mod cli;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = legacy_search_args(&args).unwrap_or(args);
    cli::run_with_args(&args, "debug-cli");
}

fn legacy_search_args(args: &[String]) -> Option<Vec<String>> {
    let debug = args.iter().any(|arg| arg == "--debug" || arg == "-d");
    let numbers: Vec<&String> = args
        .iter()
        .filter(|arg| arg.parse::<u64>().is_ok())
        .collect();
    let only_legacy_args = args
        .iter()
        .all(|arg| arg == "--debug" || arg == "-d" || arg.parse::<u64>().is_ok());

    if !only_legacy_args || (!debug && numbers.is_empty()) || numbers.len() > 2 {
        return None;
    }

    let depth = numbers
        .first()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(2);
    let time = numbers
        .get(1)
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(1_000);
    let mut translated = vec![
        "--depth".to_string(),
        depth.to_string(),
        "--movetime".to_string(),
        time.to_string(),
    ];
    if debug {
        translated.extend(["debug".to_string(), "search".to_string(), depth.to_string()]);
    } else {
        translated.push("--go".to_string());
    }
    Some(translated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positional_depth_and_time_remain_supported() {
        let args = ["5", "10000"].map(str::to_string);
        assert_eq!(
            legacy_search_args(&args),
            Some(vec![
                "--depth".to_string(),
                "5".to_string(),
                "--movetime".to_string(),
                "10000".to_string(),
                "--go".to_string(),
            ])
        );
    }

    #[test]
    fn debug_flag_keeps_the_legacy_trace_mode() {
        let args = ["3", "500", "--debug"].map(str::to_string);
        assert_eq!(
            legacy_search_args(&args),
            Some(vec![
                "--depth".to_string(),
                "3".to_string(),
                "--movetime".to_string(),
                "500".to_string(),
                "debug".to_string(),
                "search".to_string(),
                "3".to_string(),
            ])
        );
    }

    #[test]
    fn regular_cli_flags_are_not_rewritten() {
        let args = ["--depth", "4", "--go"].map(str::to_string);
        assert_eq!(legacy_search_args(&args), None);
    }
}
