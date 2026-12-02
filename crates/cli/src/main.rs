//! CLI семантического транслятора LaTeX → Typst.
//!
//! Парсинг LaTeX и Typst в промежуточное представление.

use std::io::Write;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use latex2typst_frontend::{ParseOptions, parse_document_str, parse_typst_document_str};
use latex2typst_ir::{IrDocument, Severity};

#[derive(Debug, Parser)]
#[command(
    name = "latex2typst",
    version,
    about = "Семантический транслятор LaTeX в Typst через промежуточное представление"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// LaTeX -> IR (JSON)
    Parse {
        /// Входной .tex
        source: String,
        /// Куда записать IR
        #[arg(short, long)]
        output: Option<String>,
        /// Повышать предупреждения до ошибок
        #[arg(long)]
        strict: bool,
    },
    /// Typst -> IR (JSON)
    ParseTypst {
        /// Входной .typ
        source: String,
        /// Куда записать IR
        #[arg(short, long)]
        output: Option<String>,
        /// Повышать предупреждения до ошибок
        #[arg(long)]
        strict: bool,
    },
    /// IR (JSON) -> Typst
    Emit {
        /// Входной .ir.json
        source: String,
        #[arg(short, long)]
        output: Option<String>,
    },
    /// Форматирование сгенерированного Typst
    Fmt {
        source: String,
        /// Только проверить, ненулевой код возврата при расхождениях
        #[arg(long)]
        check: bool,
    },
    /// Сквозная проверка без записи результата
    Check { source: String },
    /// LaTeX -> Typst за один вызов
    Translate {
        source: String,
        #[arg(short, long)]
        output: Option<String>,
    },
    /// Компиляция Typst во временном каталоге
    Verify { source: String },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        None => {
            // `clap` печатает help при `--help`; без команды показываем его же.
            let mut cmd = <Cli as clap::CommandFactory>::command();
            let _ = cmd.print_help();
            println!();
            ExitCode::SUCCESS
        }
        Some(Command::Parse {
            source,
            output,
            strict,
        }) => parse_file(&source, output.as_deref(), strict, false),
        Some(Command::ParseTypst {
            source,
            output,
            strict,
        }) => parse_file(&source, output.as_deref(), strict, true),
        Some(command) => not_implemented(&command),
    }
}

fn parse_file(source_path: &str, output: Option<&str>, strict: bool, typst: bool) -> ExitCode {
    let source = match std::fs::read_to_string(source_path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("latex2typst: не удалось прочитать {source_path}: {error}");
            return ExitCode::from(3);
        }
    };
    let options = ParseOptions {
        strict,
        ..ParseOptions::new()
    };
    let source_label = std::path::Path::new(source_path).file_name().map_or_else(
        || source_path.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    let document = if typst {
        parse_typst_document_str(&source, &source_label, &options)
    } else {
        parse_document_str(&source, &source_label, &options)
    };
    let status = diagnostic_status(&document);
    for diagnostic in &document.diagnostics {
        eprintln!(
            "{} {}: {}",
            diagnostic.code,
            match diagnostic.severity {
                Severity::Error => "error",
                Severity::Warning => "warning",
                Severity::Info => "info",
            },
            diagnostic.message
        );
    }
    let json = match document.to_canonical_json() {
        Ok(json) => json,
        Err(error) => {
            eprintln!("latex2typst: не удалось сериализовать IR: {error}");
            return ExitCode::from(3);
        }
    };
    let write_result = if let Some(path) = output {
        std::fs::write(path, json).map_err(|error| format!("{path}: {error}"))
    } else {
        std::io::stdout()
            .write_all(json.as_bytes())
            .map_err(|error| error.to_string())
    };
    if let Err(error) = write_result {
        eprintln!("latex2typst: не удалось записать IR: {error}");
        return ExitCode::from(3);
    }
    status
}

fn diagnostic_status(document: &IrDocument) -> ExitCode {
    if document
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        ExitCode::from(2)
    } else if document
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Warning)
    {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn not_implemented(command: &Command) -> ExitCode {
    let name = match command {
        Command::Parse { .. } => "parse",
        Command::ParseTypst { .. } => "parse-typst",
        Command::Emit { .. } => "emit",
        Command::Fmt { .. } => "fmt",
        Command::Check { .. } => "check",
        Command::Translate { .. } => "translate",
        Command::Verify { .. } => "verify",
    };
    eprintln!("latex2typst: команда '{name}' ещё не реализована (см. docs/plans/), код возврата 3");
    ExitCode::from(3)
}
