//! What the program answers on its command line: to a whole contract, to a broken one,
//! and when it cannot do its work.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SERVICE: &str = "example.library#Library";

fn tests() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests")
}

/// An empty folder of the test's own.
fn folder(name: &str) -> io::Result<PathBuf> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// The program, run in the folder of its files, so that messages give their bare names.
fn program(files: &Path, model: &str, openapi: &str, output: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_smithy-openapi-marks"));
    command
        .current_dir(files)
        .args(["--model", model, "--openapi", openapi])
        .args(["--service", SERVICE, "--output"])
        .arg(output);
    command
}

/// Asserts the exit status 2 and a message of what cannot be done and what to do, with
/// the words of the system between them.
#[track_caller]
fn assert_cannot(output: &Output, what: &str, remedy: &str) {
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(said.starts_with(&format!("cannot {what}: ")), "{said}");
    assert!(
        said.ends_with(&format!("\n  What to do: {remedy}\n")),
        "{said}"
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn a_whole_contract_gives_the_document_and_no_words() {
    let file = folder("whole").unwrap().join("library.json");
    let output = program(
        &tests().join("carried"),
        "model.json",
        "openapi.json",
        &file,
    )
    .args(["--constant", "example.library#code=code"])
    .output()
    .unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(0));
    let written = fs::read_to_string(file).unwrap();
    assert!(written.contains("\"x-mark\": \"operation\""), "{written}");
    assert!(written.ends_with("}\n"), "{written}");
}

/// The word that says which trait gives a member its value is taken, and a wrong one is not.
#[test]
fn a_constant_is_written_or_told_to_be_wrong() {
    let file = folder("constant").unwrap().join("library.json");
    let files = tests().join("carried");
    let with = |constant: &str| {
        program(&files, "model.json", "openapi.json", &file)
            .args(["--constant", constant])
            .output()
            .unwrap()
    };
    let output = with("example.library#code=code");
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
    let written = fs::read_to_string(&file).unwrap();
    assert!(written.contains("\"const\": \"BOOK_LOST\""), "{written}");

    for wrong in ["code", "code=code", "example.library#code=", "=code"] {
        let output = with(wrong);
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(said.contains("write the whole ID of a trait"), "{said}");
        assert_eq!(output.status.code(), Some(2), "{wrong}");
    }
}

#[test]
fn a_refusal_goes_to_the_standard_error_and_leaves_the_old_document() {
    let file = folder("refused").unwrap().join("library.json");
    fs::write(&file, "the old one").unwrap();
    let case = tests().join("refused/operation-lost");
    let output = program(&case, "model.json", "../openapi.json", &file)
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        fs::read_to_string(case.join("message.txt")).unwrap()
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(fs::read_to_string(file).unwrap(), "the old one");
}

#[test]
fn a_refusal_stays_one_when_nobody_reads_it() {
    let (reader, writer) = io::pipe().unwrap();
    drop(reader);
    let file = folder("nobody").unwrap().join("library.json");
    let case = tests().join("refused/operation-lost");
    let status = program(&case, "model.json", "../openapi.json", &file)
        .stderr(writer)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

#[test]
fn a_file_that_cannot_be_read_is_no_refusal() {
    let file = folder("unread").unwrap().join("library.json");
    let files = tests().join("carried");
    assert_cannot(
        &program(&files, "none.json", "openapi.json", &file)
            .output()
            .unwrap(),
        "read none.json",
        "give the model.json that `smithy build` writes.",
    );
    assert_cannot(
        &program(&files, "model.json", "none.json", &file)
            .output()
            .unwrap(),
        "read none.json",
        "give the file that the plugin openapi of `smithy build` writes.",
    );
    assert!(!file.exists());
}

#[test]
fn a_text_in_another_encoding_cannot_be_read() {
    let folder = folder("encoding").unwrap();
    let utf16: Vec<u8> = "\u{feff}{}"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    fs::write(folder.join("model.json"), utf16).unwrap();
    assert_cannot(
        &program(&folder, "model.json", "openapi.json", Path::new("out.json"))
            .output()
            .unwrap(),
        "read model.json",
        "write it in UTF-8, not in UTF-16 as `>` does in PowerShell 5.",
    );
}

#[test]
fn a_document_that_cannot_be_written_is_no_refusal() {
    let output = program(
        &tests().join("carried"),
        "model.json",
        "openapi.json",
        Path::new("no-such-folder/library.json"),
    )
    .args(["--constant", "example.library#code=code"])
    .output()
    .unwrap();
    assert_cannot(
        &output,
        "write no-such-folder/library.json",
        "name with --output a file in a folder that is there.",
    );
}

#[test]
fn the_version_is_that_of_the_program() {
    let output = Command::new(env!("CARGO_BIN_EXE_smithy-openapi-marks"))
        .arg("--version")
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        concat!("smithy-openapi-marks ", env!("CARGO_PKG_VERSION"), "\n")
    );
}
