//! Компонент 2: IR → Typst (проходы, кодогенерация, форматирование).
//!
//! План: `docs/plans/02-ast-transform-codegen.md`.
//! Этап M0: каркас с публичными типами опций/результата и картой спанов.

use latex2typst_ir::Diagnostic;

/// Настройки генерации.
#[derive(Debug, Clone)]
pub struct EmitOptions {
    /// Пресет шаблона: `article`, `report`, `compact`.
    pub template: String,
    /// Целевая ширина строки для форматтера.
    pub width: usize,
    /// Генерировать преамбулу (иначе — только тело для вставки в чужой шаблон).
    pub preamble: bool,
    /// Автонумерация заголовков и формул.
    pub numbering: bool,
    /// Язык документа (влияет на переносы и подписи).
    pub lang: String,
    /// Шрифт; `None` — значение пресета.
    pub font: Option<String>,
    /// Путь к `.bib`, который вставляется в `#bibliography(...)`.
    pub bibliography: Option<String>,
    /// Понижать предупреждения до ошибок.
    pub strict: bool,
}

impl Default for EmitOptions {
    fn default() -> Self {
        Self {
            template: "article".to_owned(),
            width: 80,
            preamble: true,
            numbering: true,
            lang: "ru".to_owned(),
            font: None,
            bibliography: None,
            strict: false,
        }
    }
}

/// Отображение позиции в сгенерированном `.typ` на span исходного IR.
#[derive(Debug, Clone, Default)]
pub struct SpanMap {
    entries: Vec<SpanMapEntry>,
}

#[derive(Debug, Clone, Copy)]
pub struct SpanMapEntry {
    /// Смещение в байтах в сгенерированном `.typ`.
    pub typst_offset: usize,
    /// Индекс узла IR (порядок обхода).
    pub node_index: usize,
}

impl SpanMap {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, typst_offset: usize, node_index: usize) {
        self.entries.push(SpanMapEntry {
            typst_offset,
            node_index,
        });
    }

    /// Индекс узла, в который попадает смещение `.typ` (бинарный поиск).
    #[must_use]
    pub fn lookup(&self, typst_offset: usize) -> Option<usize> {
        let idx = self
            .entries
            .partition_point(|entry| entry.typst_offset <= typst_offset);
        idx.checked_sub(1)
            .and_then(|i| self.entries.get(i))
            .map(|entry| entry.node_index)
    }
}

/// Результат генерации.
#[derive(Debug)]
pub struct EmitResult {
    pub typst: String,
    pub diagnostics: Vec<Diagnostic>,
    pub spanmap: SpanMap,
}
