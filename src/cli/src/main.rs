use clap::Parser;
use logforge_cli::timing;
use logforge_cli::{execute_cli, Cli};
use logforge_core::AppConfig;
use std::io::{stdin, stdout, IsTerminal, Read};
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = Cli::parse();
    let gui = cli.command.is_none();
    let started = timing::start();
    let mut out = stdout().lock();
    let result = execute_cli(cli, &mut out);
    timing::report(started, "CLI_FIRST_OUTPUT_MS");
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            let message = format!("error: {err}\nfix: {}\n", err.fix_hint());
            eprintln!("{message}");
            if gui || !std::io::stderr().is_terminal() {
                record_failure(&message);
            }
            if gui {
                hold_console();
            }
            ExitCode::from(err.exit_code() as u8)
        }
    }
}

fn record_failure(message: &str) {
    let target = AppConfig::default()
        .database_path
        .with_file_name("last-error.txt");
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if std::fs::write(&target, message).is_ok() {
        eprintln!("detail written to {}", target.display());
    }
}

fn hold_console() {
    eprintln!("Press Enter to close this window.");
    let mut sink = [0_u8; 1];
    let _ = stdin().read(&mut sink);
}
