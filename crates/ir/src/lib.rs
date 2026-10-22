//! Модель промежуточного представления (IR).
//!
//! Контракт: `docs/ir.md`. Схема: `schema/ir-1.schema.json`.
//!
//! Дерево узлов — типизированный `enum` с serde-тегом `type`; это даёт
//! исчерпывающий `match` в бэкенде и невозможность «забыть» новый узел.
//! Неизвестные узлы при чтении не ломают загрузку: см. [`Node::Unsupported`]
//! и правила совместимости в документации.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Версия контракта, которую реализует этот крейт.
pub const IR_VERSION: &str = "1.0";

/// Позиция фрагмента в исходном файле.
///
/// `start`/`end` — смещения в байтах UTF-8 нормализованного текста (BOM снят,
/// CRLF → LF), `line`/`col` — 1-based, колонка в Unicode-символах.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub file: Arc<str>,
    pub start: u32,
    pub end: u32,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// Диагностика frontend (`L2T-1xxx`) или backend (`L2T-2xxx`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl Diagnostic {
    #[must_use]
    pub fn error(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            code: code.into(),
            message: message.into(),
            span: None,
            hint: None,
        }
    }

    #[must_use]
    pub fn warning(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            code: code.into(),
            message: message.into(),
            span: None,
            hint: None,
        }
    }

    #[must_use]
    pub fn info(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Info,
            code: code.into(),
            message: message.into(),
            span: None,
            hint: None,
        }
    }

    #[must_use]
    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Meta {
    pub generator: String,
    pub source: String,
    pub sources: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_class: Option<String>,
    #[serde(default)]
    pub packages: Vec<String>,
    #[serde(default)]
    pub options: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Author {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affiliation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct DocumentMeta {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<Vec<Node>>,
    #[serde(default)]
    pub authors: Vec<Author>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(default, rename = "abstract", skip_serializing_if = "Option::is_none")]
    pub abstract_block: Option<Vec<Node>>,
    #[serde(default)]
    pub keywords: Vec<String>,
}

/// Конверт IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrDocument {
    pub ir: String,
    pub meta: Meta,
    pub document: Node,
    pub diagnostics: Vec<Diagnostic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<BTreeMap<String, u64>>,
}

#[derive(Debug, Error)]
pub enum IrError {
    #[error("несовместимая мажорная версия IR: {found} (поддерживается {supported})")]
    IncompatibleVersion { found: String, supported: String },
    #[error("некорректный JSON IR: {0}")]
    Malformed(#[from] serde_json::Error),
    #[error("корневой узел документа имеет тип {0:?}, ожидался Document")]
    NotADocument(String),
}

impl IrDocument {
    /// Проверяет, что версия IR совместима с этой реализацией (`1.x`).
    pub fn ensure_compatible(&self) -> Result<(), IrError> {
        let major = self.ir.split('.').next().unwrap_or_default();
        if major == IR_VERSION.split('.').next().unwrap_or_default() {
            Ok(())
        } else {
            Err(IrError::IncompatibleVersion {
                found: self.ir.clone(),
                supported: IR_VERSION.to_owned(),
            })
        }
    }

    /// Каноническая сериализация: ключи отсортированы, отступ 2, финальный `\n`.
    pub fn to_canonical_json(&self) -> Result<String, IrError> {
        let value = serde_json::to_value(self)?;
        let mut out = serde_json::to_string_pretty(&value)?;
        out.push('\n');
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FigureKind {
    Figure,
    Table,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
    Here,
    Top,
    Bottom,
    Page,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QuoteKind {
    Quote,
    Quotation,
    Verse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CiteMode {
    Paren,
    Text,
    Footnote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RefKind {
    Ref,
    Eqref,
    Autoref,
    Pageref,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<Vec<Node>>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableCell {
    #[serde(default = "one")]
    pub colspan: u32,
    #[serde(default = "one")]
    pub rowspan: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<ColumnAlign>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TableRules {
    #[serde(default)]
    pub top: bool,
    #[serde(default)]
    pub header: bool,
    #[serde(default)]
    pub bottom: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TableLayout {
    /// Ширина таблицы в Typst-единицах (`100%`, `auto`, …); `None` — по умолчанию.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<String>,
}

const fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BibEntry {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub children: Vec<Node>,
}

/// Узел дерева IR.
///
/// Тег `type` в JSON соответствует имени варианта (`Paragraph`, `Strong`, …).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Node {
    Document {
        meta: DocumentMeta,
        children: Vec<Node>,
    },
    TitleBlock {
        #[serde(default)]
        title: Vec<Node>,
        #[serde(default)]
        authors: Vec<Author>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        date: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Section {
        level: u8,
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default = "yes")]
        numbered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Paragraph {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Text {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Space {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    LineBreak {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Emph {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Strong {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Mono {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    SmallCaps {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Underline {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Strikeout {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Sup {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Sub {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Link {
        url: String,
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Footnote {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Cite {
        keys: Vec<String>,
        mode: CiteMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        prefix: Option<Vec<Node>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        suffix: Option<Vec<Node>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Ref {
        target: String,
        kind: RefKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        supplement: Option<Vec<Node>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Label {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Math {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    DisplayMath {
        children: Vec<Node>,
        #[serde(default = "yes")]
        numbered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tag: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    ListBlock {
        ordered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<u32>,
        #[serde(default = "yes")]
        tight: bool,
        items: Vec<ListItem>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    QuoteBlock {
        kind: QuoteKind,
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    CodeBlock {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lang: Option<String>,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Table {
        colspec: Vec<ColumnAlign>,
        #[serde(default)]
        header: Vec<Vec<TableCell>>,
        #[serde(default)]
        rows: Vec<Vec<TableCell>>,
        #[serde(default)]
        caption: Vec<Node>,
        #[serde(default)]
        rules: TableRules,
        #[serde(default)]
        layout: TableLayout,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Figure {
        kind: FigureKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        placement: Option<Placement>,
        children: Vec<Node>,
        #[serde(default)]
        caption: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(default = "yes")]
        numbered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Theorem {
        kind: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<Vec<Node>>,
        #[serde(default = "yes")]
        numbered: bool,
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Bibliography {
        entries: Vec<BibEntry>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    RawBlock {
        raw: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    RawInline {
        raw: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    PageBreak {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    ThematicBreak {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    Unsupported {
        raw: String,
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        command: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },

    // --- математика ---
    MathRow {
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathFrac {
        num: Vec<Node>,
        den: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathSqrt {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        index: Option<Vec<Node>>,
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathScript {
        base: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sub: Option<Vec<Node>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sup: Option<Vec<Node>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathDelimited {
        open: String,
        close: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        middle: Option<String>,
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathIdent {
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathNumber {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathSymbol {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unicode: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathOp {
        name: String,
        #[serde(default)]
        limits: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathText {
        value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathFunc {
        name: String,
        #[serde(default)]
        args: Vec<Vec<Node>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathAlign {
        columns: u8,
        rows: Vec<Vec<Node>>,
        #[serde(default = "yes")]
        numbered: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathMatrix {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        delim: Option<String>,
        rows: Vec<Vec<Node>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathSpace {
        width: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
    MathStyle {
        style: String,
        children: Vec<Node>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        span: Option<Span>,
    },
}

const fn yes() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span() -> Span {
        Span {
            file: Arc::from("a.tex"),
            start: 0,
            end: 6,
            line: 1,
            col: 1,
            end_line: 1,
            end_col: 7,
        }
    }

    fn sample() -> IrDocument {
        IrDocument {
            ir: IR_VERSION.to_owned(),
            meta: Meta {
                generator: "latex2typst/0.0.0".to_owned(),
                source: "a.tex".to_owned(),
                sources: vec!["a.tex".to_owned()],
                document_class: None,
                packages: Vec::new(),
                options: BTreeMap::new(),
            },
            document: Node::Document {
                meta: DocumentMeta::default(),
                children: vec![Node::Paragraph {
                    children: vec![Node::Text {
                        value: "Привет".to_owned(),
                        span: None,
                    }],
                    span: None,
                }],
            },
            diagnostics: vec![
                Diagnostic::warning("L2T-1005", "неизвестная команда").with_span(span()),
            ],
            stats: None,
        }
    }

    #[test]
    fn canonical_json_is_deterministic_and_sorted() {
        let doc = sample();
        let first = doc.to_canonical_json().expect("сериализация");
        let second = doc.to_canonical_json().expect("сериализация");
        assert_eq!(first, second);
        assert!(
            first.ends_with('\n'),
            "должен быть финальный перевод строки"
        );
        assert!(first.contains("\"type\": \"Paragraph\""));
        assert!(first.contains("\"end_line\": 1"));
        let diagnostics = first.find("\"diagnostics\"").expect("ключ diagnostics");
        let document = first.find("\"document\"").expect("ключ document");
        assert!(diagnostics < document, "ключи должны быть отсортированы");
    }

    #[test]
    fn version_accepts_same_major_only() {
        let mut doc = sample();
        assert!(doc.ensure_compatible().is_ok());

        doc.ir = "1.7".to_owned();
        assert!(doc.ensure_compatible().is_ok());

        doc.ir = "2.0".to_owned();
        assert!(matches!(
            doc.ensure_compatible(),
            Err(IrError::IncompatibleVersion { .. })
        ));
    }

    #[test]
    fn json_roundtrip_preserves_tree() {
        let doc = sample();
        let json = doc.to_canonical_json().expect("сериализация");
        let restored: IrDocument = serde_json::from_str(&json).expect("десериализация");
        assert_eq!(doc, restored);
    }
}
