use clap::Parser;
use john_kafka::cli::{run_cli, Cli};
use std::process;

fn main() {
    let cli = Cli::parse();
    process::exit(run_cli(cli));
}
