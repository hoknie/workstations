use std::process::ExitCode;
use workstation::infrastructure::log_capture;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).as_deref() == Some(log_capture::CAPTURE_ARG.as_ref()) {
        return match log_capture::capture(std::io::stdin().lock(), std::io::stdout().lock()) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        };
    }
    run()
}

#[tokio::main]
async fn run() -> ExitCode {
    match workstation::cli::run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error:#}");
            ExitCode::FAILURE
        }
    }
}
