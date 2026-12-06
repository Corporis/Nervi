//! Binary entry point: parse the command line, assemble, run, map exit codes.

use std::process::ExitCode;

use nervi_hub::cli::{Command, EXIT_FAILURE, EXIT_OK, EXIT_USAGE, ServeArgs, USAGE};
use nervi_hub::{Hub, ServeError};

fn main() -> ExitCode {
    match Command::parse(std::env::args().skip(1)) {
        Ok(Command::Help) => {
            println!("{USAGE}");
            ExitCode::from(EXIT_OK)
        }
        Ok(Command::Ensure) => match nervi_hub::ensure::ensure() {
            Ok(()) => ExitCode::from(EXIT_OK),
            Err(error) => {
                eprintln!("nervi-hub: {error}");
                ExitCode::from(EXIT_FAILURE)
            }
        },
        Ok(Command::Hook) => ExitCode::from(nervi_hub::hook::forward_stdin() as u8),
        Ok(Command::Serve(args)) => {
            nervi_hub::log::init(args.verbose());
            serve(args)
        }
        Err(err) => {
            eprintln!("nervi-hub: {err}\n\n{USAGE}");
            ExitCode::from(EXIT_USAGE)
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn serve(_args: ServeArgs) -> ExitCode {
    match Hub::new().serve().await {
        Ok(()) => ExitCode::from(EXIT_OK),
        Err(err) => {
            eprintln!("nervi-hub: {err}");
            match err {
                // Surfaces spawn-and-forget: "a hub owns 17890" already holds,
                // so a bind conflict must not look like a failure.
                ServeError::AlreadyRunning => {
                    match tokio::task::spawn_blocking(nervi_hub::ensure::probe).await {
                        Ok(Ok(true)) => ExitCode::from(EXIT_OK),
                        _ => {
                            eprintln!("port 17890 is occupied by an incompatible service");
                            ExitCode::from(EXIT_FAILURE)
                        }
                    }
                }
                ServeError::Io(_) => ExitCode::from(EXIT_FAILURE),
            }
        }
    }
}
