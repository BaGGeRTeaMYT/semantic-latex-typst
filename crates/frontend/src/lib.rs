//! Компонент 1: LaTeX / Typst → общий IR.
//!
//! План: `docs/plans/01-lexer-parser-ast.md`.
//! Поддерживает базовый текст LaTeX и Typst с общим каноническим IR.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use latex2typst_ir::{Diagnostic, Node};

mod latex;
mod typst;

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

/// Разбирает базовый текст LaTeX в узлы общего IR.
///
/// В этой первой версии поддерживаются параграфы, заголовки и основные
/// текстовые операторы. Неизвестные команды сохраняются как `Unsupported`.
#[must_use]
pub fn parse_str(source: &str, filename: &str, options: &ParseOptions) -> ParseResult {
    latex::parse(source, filename, options)
}

/// Читает и разбирает файл LaTeX.
pub fn parse_file(
    path: &Path,
    options: &ParseOptions,
) -> std::io::Result<latex2typst_ir::IrDocument> {
    let source = std::fs::read_to_string(path)?;
    Ok(parse_document_str(&source, &source_label(path), options))
}

/// Разбирает базовый текст Typst в те же канонические узлы IR, что и LaTeX.
#[must_use]
pub fn parse_typst_str(source: &str, filename: &str, options: &ParseOptions) -> ParseResult {
    typst::parse(source, filename, options)
}

/// Читает и разбирает файл Typst.
pub fn parse_typst_file(
    path: &Path,
    options: &ParseOptions,
) -> std::io::Result<latex2typst_ir::IrDocument> {
    let source = std::fs::read_to_string(path)?;
    Ok(parse_typst_document_str(
        &source,
        &source_label(path),
        options,
    ))
}

/// Разбирает LaTeX и возвращает полный сериализуемый конверт IR.
#[must_use]
pub fn parse_document_str(
    source: &str,
    filename: &str,
    options: &ParseOptions,
) -> latex2typst_ir::IrDocument {
    into_document(parse_str(source, filename, options), filename)
}

/// Разбирает Typst и возвращает полный сериализуемый конверт IR.
#[must_use]
pub fn parse_typst_document_str(
    source: &str,
    filename: &str,
    options: &ParseOptions,
) -> latex2typst_ir::IrDocument {
    into_document(parse_typst_str(source, filename, options), filename)
}

pub(crate) fn normalize_whitespace(value: &str) -> String {
    let mut normalized = String::with_capacity(value.len());
    let mut in_whitespace = false;
    for ch in value.chars() {
        if ch.is_whitespace() && ch != '\u{00a0}' {
            if !in_whitespace {
                normalized.push(' ');
            }
            in_whitespace = true;
        } else {
            normalized.push(ch);
            in_whitespace = false;
        }
    }
    normalized
}

fn source_label(path: &Path) -> String {
    if path.is_absolute() {
        path.file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned()
    } else {
        path.display().to_string()
    }
}

fn into_document(result: ParseResult, filename: &str) -> latex2typst_ir::IrDocument {
    use latex2typst_ir::{DocumentMeta, IR_VERSION, IrDocument, Meta};

    IrDocument {
        ir: IR_VERSION.to_owned(),
        meta: Meta {
            generator: format!("latex2typst/{}", env!("CARGO_PKG_VERSION")),
            source: filename.to_owned(),
            sources: vec![filename.to_owned()],
            document_class: None,
            packages: Vec::new(),
            options: BTreeMap::default(),
        },
        document: Node::Document {
            meta: DocumentMeta::default(),
            children: result.document_children(),
        },
        diagnostics: result.diagnostics,
        stats: Some(result.stats),
    }
}

impl ParseResult {
    fn document_children(&self) -> Vec<Node> {
        match &self.document {
            Node::Document { children, .. } => children.clone(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use latex2typst_ir::Node;

    use super::*;

    #[test]
    fn equivalent_latex_and_typst_text_have_the_same_ir() {
        let options = ParseOptions::new();
        let latex = parse_document_str(
            "\\begin{document}\\section{Title}\n\nText \\textbf{bold}.\\end{document}",
            "test.tex",
            &options,
        );
        let typst = parse_typst_document_str("= Title\n\nText *bold*.", "test.typ", &options);
        let (
            Node::Document {
                children: latex, ..
            },
            Node::Document {
                children: typst, ..
            },
        ) = (&latex.document, &typst.document)
        else {
            panic!("expected document roots");
        };
        assert_eq!(latex, typst);
    }

    #[test]
    fn complete_ir_document_has_version_and_source_metadata() {
        let parsed = parse_document_str("Hello.", "paper.tex", &ParseOptions::new());
        assert_eq!(parsed.ir, latex2typst_ir::IR_VERSION);
        assert_eq!(parsed.meta.source, "paper.tex");
        assert!(parsed.to_canonical_json().is_ok());
    }
}
