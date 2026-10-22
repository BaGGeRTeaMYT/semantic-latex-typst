//! Компонент 1: LaTeX → IR (лексер, парсер, семантика).
//!
//! План: `docs/plans/01-lexer-parser-ast.md`.
//! Этап M0: каркас с публичными типами опций и результата; реализация — M1+.

use std::collections::BTreeMap;
use std::path::PathBuf;

use latex2typst_ir::{Diagnostic, Node};

/// Опции разбора. Значения по умолчанию соответствуют «мягкому» режиму:
/// ошибки восстанавливаются, документ всё равно отдаётся наружу.
#[derive(Debug, Clone, Default)]
pub struct ParseOptions {
    /// Понижать все предупреждения до ошибок.
    pub strict: bool,
    /// Корень для `\input`/`\include`; `None` — каталог входного файла.
    pub base_dir: Option<PathBuf>,
    /// Максимальная глубина вложенных включений.
    pub max_include_depth: usize,
    /// Сохранять комментарии (иначе они вырезаются лексером).
    pub keep_comments: bool,
    /// Значение для `\today`; `None` — команда деградирует в raw с предупреждением.
    pub today: Option<String>,
    /// Предопределённые макросы (`-D name=value`).
    pub macros: BTreeMap<String, String>,
    /// Диалект входа; на будущее (Markdown → IR и т. п.).
    pub dialect: String,
}

impl ParseOptions {
    /// Опции по умолчанию: глубина включений 32, диалект `latex`.
    #[must_use]
    pub fn new() -> Self {
        Self {
            max_include_depth: 32,
            dialect: "latex".to_owned(),
            ..Self::default()
        }
    }
}

/// Результат разбора: IR-документ и диагностики.
#[derive(Debug)]
pub struct ParseResult {
    pub document: Node,
    pub diagnostics: Vec<Diagnostic>,
    pub stats: BTreeMap<String, u64>,
}
