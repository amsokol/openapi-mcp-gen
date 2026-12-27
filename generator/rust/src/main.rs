//! The command line of `openapi-mcp-rust`.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::LazyLock;

use clap::{Parser, ValueEnum};
use openapi_mcp_contract::tell;
use openapi_mcp_rust::{Failure, make};

/// The common library is named too: it decides how a file is read.
static VERSION: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}, openapi-mcp-contract {}",
        env!("CARGO_PKG_VERSION"),
        openapi_mcp_contract::VERSION
    )
});

/// Writes a module in Rust for a service that is described in `OpenAPI`: the interface for
/// the logic, the routes over HTTP and the tools of MCP. It runs openapi-to-rust, which
/// has to be installed.
///
/// The exit status is 1 when the document or the settings are refused, or when the files
/// are not up to date, and 2 when the program cannot do its work.
#[derive(Parser)]
#[command(version = VERSION.as_str())]
struct Arguments {
    /// What to do.
    #[arg(value_enum)]
    task: Task,
    /// The settings.
    #[arg(long, value_name = "FILE", default_value = "openapi-mcp-rust.toml")]
    settings: PathBuf,
}

#[derive(Clone, Copy, ValueEnum)]
enum Task {
    /// Write the files, and take away those that are no longer needed.
    Generate,
    /// Write nothing, and tell which files are not what would be written now.
    Check,
}

fn main() -> ExitCode {
    let arguments = Arguments::parse();
    let made = make(&arguments.settings);
    let done = made.and_then(|(folder, files)| match arguments.task {
        Task::Generate => {
            folder.write(&files)?;
            Ok(Vec::new())
        }
        Task::Check => Ok(folder.stale(&files)),
    });
    match done {
        Ok(stale) if stale.is_empty() => ExitCode::SUCCESS,
        Ok(stale) => {
            let stale = stale.join("\n");
            tell(&format!(
                "{stale}\n  What to do: run `openapi-mcp-rust generate`."
            ));
            ExitCode::FAILURE
        }
        Err(Failure::Refused(refusal)) => {
            tell(&refusal);
            ExitCode::FAILURE
        }
        Err(Failure::Broken(what)) => {
            tell(&what);
            ExitCode::from(2)
        }
    }
}
