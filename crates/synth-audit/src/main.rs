// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
use clap::Parser;

fn main() {
    let cli = synth_audit::cli::Cli::parse();
    if let Err(err) = synth_audit::cli::run(cli) {
        eprintln!("synth-audit: {err}");
        std::process::exit(1);
    }
}
