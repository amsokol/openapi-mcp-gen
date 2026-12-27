//! The command line of `smithy-openapi-marks`.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::LazyLock;

use clap::Parser;
use openapi_mcp_contract::{Source, read, tell};
use smithy_openapi_marks::complete;

/// The common library is named too: it decides how a file is read.
static VERSION: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}, openapi-mcp-contract {}",
        env!("CARGO_PKG_VERSION"),
        openapi_mcp_contract::VERSION
    )
});

/// Completes the document that the plugin openapi of Smithy writes: carries into it the
/// marks, the descriptions and the defaults that the plugin leaves out.
///
/// The exit status is 1 when something of the contract has no place in the document,
/// and then nothing is written, and 2 when the program cannot do its work, such as
/// when a file cannot be read.
#[derive(Parser)]
#[command(version = VERSION.as_str())]
struct Arguments {
    /// The model.json that `smithy build` writes.
    #[arg(long, value_name = "FILE")]
    model: PathBuf,
    /// The document that the plugin openapi writes in the same build.
    #[arg(long, value_name = "FILE")]
    openapi: PathBuf,
    /// The ID of the service, such as `example.library#Library`.
    #[arg(long, value_name = "ID")]
    service: String,
    /// The file for the whole document.
    #[arg(long, value_name = "FILE")]
    output: PathBuf,
}

fn main() -> ExitCode {
    match run(&Arguments::parse()) {
        Ok(code) => code,
        Err(error) => {
            tell(&error);
            ExitCode::from(2)
        }
    }
}

/// Completes the document and gives the exit status, or says why it cannot.
fn run(arguments: &Arguments) -> Result<ExitCode, String> {
    let model = read(
        &arguments.model,
        "give the model.json that `smithy build` writes.",
    )?;
    let openapi = read(
        &arguments.openapi,
        "give the file that the plugin openapi of `smithy build` writes.",
    )?;
    let whole = complete(
        Source {
            name: &arguments.model.display().to_string(),
            text: &model,
        },
        Source {
            name: &arguments.openapi.display().to_string(),
            text: &openapi,
        },
        &arguments.service,
    );
    match whole {
        Ok(text) => fs::write(&arguments.output, text)
            .map(|()| ExitCode::SUCCESS)
            .map_err(|error| {
                format!(
                    "cannot write {}: {error}\n  What to do: name with --output a file in a folder that is there.",
                    arguments.output.display()
                )
            }),
        Err(refusal) => {
            tell(&refusal);
            Ok(ExitCode::FAILURE)
        }
    }
}
