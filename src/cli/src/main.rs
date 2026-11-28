use clap::Parser;
use logforge_cli::{execute_cli, Cli};
use std::io::stdout;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let mut out = stdout().lock();
    match execute_cli(cli, &mut out) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            eprintln!("fix: {}", err.fix_hint());
            ExitCode::from(err.exit_code() as u8)
        }
    }
}
