//! CLI семантического транслятора LaTeX → Typst.
//!
//! Этап M0: интерфейс команд зафиксирован, реализация — в следующих этапах.

use std::process::ExitCode;

use clap::{Parser, Subcommand};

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
        Some(command) => not_implemented(&command),
    }
}

fn not_implemented(command: &Command) -> ExitCode {
    let name = match command {
        Command::Parse { .. } => "parse",
        Command::Emit { .. } => "emit",
        Command::Fmt { .. } => "fmt",
        Command::Check { .. } => "check",
        Command::Translate { .. } => "translate",
        Command::Verify { .. } => "verify",
    };
    eprintln!("latex2typst: команда '{name}' ещё не реализована (см. docs/plans/), код возврата 3");
    ExitCode::from(3)
}
