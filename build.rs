fn git(args: &[&str]) -> Option<String> {
    std::process::Command::new("git")
        .args(args)
        .output()
        .ok()
        .and_then(|o| o.status.success().then_some(o))
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
}

fn main() {
    let package_version = env!("CARGO_PKG_VERSION");
    let version = git(&["describe", "--tags", "--always"])
        .and_then(|description| {
            let description = description.strip_prefix('v').unwrap_or(&description);
            let matches_package = description == package_version
                || description
                    .strip_prefix(package_version)
                    .is_some_and(|suffix| suffix.starts_with('-'));
            matches_package.then(|| description.to_string())
        })
        .unwrap_or_else(|| package_version.to_string());

    println!("cargo:rustc-env=TAIKYOKU_VERSION={version}");

    // Stockfish-style build provenance, so bug reports can name the exact
    // commit/date/toolchain. All are best-effort: a missing git or a failed
    // command never breaks the build.
    let sha = git(&["rev-parse", "--short", "HEAD"]).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=TAIKYOKU_BUILD_SHA={sha}");
    let date = git(&["log", "-1", "--format=%cI"]).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=TAIKYOKU_BUILD_DATE={date}");
    let rustc = std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map_or_else(|| "unknown".into(), |s| s.trim().to_string());
    println!("cargo:rustc-env=TAIKYOKU_RUSTC={rustc}");
    println!(
        "cargo:rustc-env=TAIKYOKU_BUILD_TARGET={}",
        std::env::var("TARGET").unwrap_or_else(|_| "unknown".into())
    );

    println!("cargo:rerun-if-changed=.git/HEAD");
}
