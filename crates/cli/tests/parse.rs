use std::fs;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_FILE_ID: AtomicU64 = AtomicU64::new(0);

fn run_parse(source: &str, strict: bool) -> Output {
    let id = NEXT_FILE_ID.fetch_add(1, Ordering::Relaxed);
    let path =
        std::env::temp_dir().join(format!("latex2typst-cli-{}-{id}.tex", std::process::id()));
    fs::write(&path, source).expect("write temporary LaTeX source");

    let mut command = Command::new(env!("CARGO_BIN_EXE_latex2typst"));
    command.arg("parse").arg(&path);
    if strict {
        command.arg("--strict");
    }
    let output = command.output().expect("run latex2typst parse");
    fs::remove_file(path).expect("remove temporary LaTeX source");
    output
}

#[test]
fn parse_subcommand_emits_ir_from_the_latex_frontend() {
    let output = run_parse(
        "\\begin{document}\n\\section[Short]{Heading} Trailing text.\n\\end{document}",
        false,
    );

    assert!(output.status.success());
    let json = String::from_utf8(output.stdout).expect("stdout is UTF-8");
    assert!(json.contains("\"ir\": \"1.0\""));
    assert!(json.contains("\"type\": \"Section\""));
    assert!(json.contains("\"value\": \"Trailing text.\""));
}

#[test]
fn parse_subcommand_returns_error_code_for_strict_diagnostics() {
    let output = run_parse("Text \\unknown{command}.", true);

    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("L2T-1005 error"));
    assert!(String::from_utf8_lossy(&output.stdout).contains("\"type\": \"Unsupported\""));
}
