use clap::Parser;
use logforge_cli::timing;
use logforge_cli::{execute_cli, Cli};
use std::io::stdout;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let started = timing::start();
    let mut out = stdout().lock();
    let result = execute_cli(cli, &mut out);
    timing::report(started, "CLI_FIRST_OUTPUT_MS");
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            eprintln!("fix: {}", err.fix_hint());
            ExitCode::from(err.exit_code() as u8)
        }
    }
}
