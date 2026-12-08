mod cli;

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    cli::run_with_args(&args, "taikyokushogi-cli");
}
