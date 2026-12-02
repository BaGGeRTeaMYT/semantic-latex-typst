use std::collections::BTreeMap;

use latex2typst_ir::{Diagnostic, DocumentMeta, Node, Severity};

use crate::{ParseOptions, ParseResult, normalize_whitespace};

#[derive(Clone, Copy, Default)]
struct Styles {
    emph: bool,
    strong: bool,
    mono: bool,
}

pub(super) fn parse(source: &str, _filename: &str, options: &ParseOptions) -> ParseResult {
    let normalized = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let text = document_body(&normalized);
    let mut diagnostics = Vec::new();
    let mut children = Vec::new();
    let mut paragraph = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush_paragraph(&mut paragraph, &mut children, &mut diagnostics, options);
            continue;
        }

        if let Some((level, numbered, title)) = heading(trimmed) {
            flush_paragraph(&mut paragraph, &mut children, &mut diagnostics, options);
            let (inlines, found) = parse_inline(title, Styles::default());
            diagnostics.extend(found);
            children.push(Node::Section {
                level,
                children: inlines,
                label: None,
                numbered,
                span: None,
            });
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(trimmed);
        }
    }
    flush_paragraph(&mut paragraph, &mut children, &mut diagnostics, options);
    apply_strict(options, &mut diagnostics);

    let stats = BTreeMap::from([
        ("bytes".to_owned(), normalized.len() as u64),
        ("nodes".to_owned(), count_nodes(&children)),
    ]);
    ParseResult {
        document: Node::Document {
            meta: DocumentMeta::default(),
            children,
        },
        diagnostics,
        stats,
    }
}

fn document_body(source: &str) -> String {
    let uncommented = strip_comments(source);
    let body = uncommented
        .find("\\begin{document}")
        .map_or(uncommented.as_str(), |start| {
            &uncommented[start + "\\begin{document}".len()..]
        });
    let body = body
        .find("\\end{document}")
        .map_or(body, |end| &body[..end]);
    body.to_owned()
}

fn strip_comments(source: &str) -> String {
    let mut cleaned = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && !is_escaped(bytes, i) {
            // Комментарий вместе с переводом строки склеивает строки.
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            if i < bytes.len() {
                i += 1;
            }
        } else {
            let ch = source[i..].chars().next().unwrap_or('\0');
            cleaned.push(ch);
            i += ch.len_utf8();
        }
    }
    cleaned
}

fn is_escaped(bytes: &[u8], at: usize) -> bool {
    let mut slashes = 0;
    let mut i = at;
    while i > 0 && bytes[i - 1] == b'\\' {
        slashes += 1;
        i -= 1;
    }
    slashes % 2 == 1
}

fn heading(line: &str) -> Option<(u8, bool, &str)> {
    let commands = [
        ("\\section", 1),
        ("\\subsection", 2),
        ("\\subsubsection", 3),
        ("\\paragraph", 4),
        ("\\subparagraph", 5),
    ];
    for (command, level) in commands {
        if let Some(rest) = line.strip_prefix(command) {
            let (numbered, rest) = rest.strip_prefix('*').map_or((true, rest), |r| (false, r));
            if let Some((title, _)) = take_group(rest.trim_start(), b'{') {
                return Some((level, numbered, title));
            }
        }
    }
    None
}

fn flush_paragraph(
    paragraph: &mut String,
    children: &mut Vec<Node>,
    diagnostics: &mut Vec<Diagnostic>,
    _options: &ParseOptions,
) {
    let content = paragraph.trim();
    if !content.is_empty() {
        let (inlines, found) = parse_inline(content, Styles::default());
        diagnostics.extend(found);
        children.push(Node::Paragraph {
            children: inlines,
            span: None,
        });
    }
    paragraph.clear();
}

#[allow(clippy::too_many_lines)]
fn parse_inline(source: &str, styles: Styles) -> (Vec<Node>, Vec<Diagnostic>) {
    let mut nodes = Vec::new();
    let mut diagnostics = Vec::new();
    let mut plain = String::new();
    let mut i = 0;
    while i < source.len() {
        let rest = &source[i..];
        if rest.starts_with('\\') {
            push_text(&mut nodes, &std::mem::take(&mut plain), styles);
            let mut end = i + 1;
            while end < source.len() {
                let ch = source[end..].chars().next().unwrap_or('\0');
                if ch.is_ascii_alphabetic() || ch == '@' {
                    end += ch.len_utf8();
                } else {
                    break;
                }
            }
            if end == i + 1 {
                let ch = source[end..].chars().next().unwrap_or('\0');
                match ch {
                    '\\' => nodes.push(Node::LineBreak { span: None }),
                    _ => plain.push(ch),
                }
                i = end + ch.len_utf8();
                continue;
            }
            let name = &source[i + 1..end];
            let mut arg_start = end;
            while arg_start < source.len() && source.as_bytes()[arg_start].is_ascii_whitespace() {
                arg_start += 1;
            }
            let group = source.get(arg_start..).and_then(|r| take_group(r, b'{'));
            if let Some((body, used)) = group {
                let mapped = match name {
                    "textbf" | "mathbf" => Some(Styles {
                        strong: true,
                        ..styles
                    }),
                    "texttt" | "mathtt" => Some(Styles {
                        mono: true,
                        ..styles
                    }),
                    "textit" | "textsl" => Some(Styles {
                        emph: true,
                        ..styles
                    }),
                    "emph" => Some(Styles {
                        emph: !styles.emph,
                        ..styles
                    }),
                    _ => None,
                };
                if let Some(inner_styles) = mapped {
                    let (content, found) = parse_inline(body, inner_styles);
                    diagnostics.extend(found);
                    nodes.extend(content);
                } else {
                    let raw = &source[i..arg_start + used];
                    nodes.push(Node::Unsupported {
                        raw: raw.to_owned(),
                        reason: "unsupported LaTeX command".to_owned(),
                        command: Some(name.to_owned()),
                        span: None,
                    });
                    diagnostics.push(Diagnostic::warning(
                        "L2T-1005",
                        format!("неподдерживаемая команда LaTeX \\{name}"),
                    ));
                }
                i = arg_start + used;
            } else {
                match name {
                    "LaTeX" => plain.push_str("LaTeX"),
                    "TeX" => plain.push_str("TeX"),
                    "ldots" | "dots" => plain.push('…'),
                    "quad" | "," => plain.push(' '),
                    _ => {
                        let raw = &source[i..end];
                        nodes.push(Node::Unsupported {
                            raw: raw.to_owned(),
                            reason: "unsupported LaTeX command".to_owned(),
                            command: Some(name.to_owned()),
                            span: None,
                        });
                        diagnostics.push(Diagnostic::warning(
                            "L2T-1005",
                            format!("неподдерживаемая команда LaTeX \\{name}"),
                        ));
                    }
                }
                i = end;
            }
        } else {
            let ch = rest.chars().next().unwrap_or('\0');
            if ch == '~' {
                plain.push('\u{00a0}');
            } else if ch == '{' || ch == '}' {
                // Группы без текстового оператора не меняют визуальную семантику.
            } else {
                plain.push(ch);
            }
            i += ch.len_utf8();
        }
    }
    push_text(&mut nodes, &plain, styles);
    (nodes, diagnostics)
}

fn push_text(nodes: &mut Vec<Node>, value: &str, styles: Styles) {
    if value.is_empty() {
        return;
    }
    let mut node = Node::Text {
        value: normalize_whitespace(value),
        span: None,
    };
    if styles.mono {
        node = Node::Mono {
            children: vec![node],
            span: None,
        };
    }
    if styles.strong {
        node = Node::Strong {
            children: vec![node],
            span: None,
        };
    }
    if styles.emph {
        node = Node::Emph {
            children: vec![node],
            span: None,
        };
    }
    nodes.push(node);
}

fn apply_strict(options: &ParseOptions, diagnostics: &mut [Diagnostic]) {
    if options.strict {
        for diagnostic in diagnostics {
            if diagnostic.severity == Severity::Warning {
                diagnostic.severity = Severity::Error;
            }
        }
    }
}

pub(super) fn take_group(source: &str, opening: u8) -> Option<(&str, usize)> {
    let closing = match opening {
        b'{' => b'}',
        b'[' => b']',
        _ => return None,
    };
    let bytes = source.as_bytes();
    if bytes.first().copied()? != opening {
        return None;
    }
    let mut depth = 1_u32;
    let mut i = 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i = (i + 2).min(bytes.len()),
            byte if byte == opening => {
                depth += 1;
                i += 1;
            }
            byte if byte == closing => {
                depth -= 1;
                if depth == 0 {
                    return Some((&source[1..i], i + 1));
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    None
}

fn count_nodes(nodes: &[Node]) -> u64 {
    nodes
        .iter()
        .map(|node| match node {
            Node::Paragraph { children, .. } | Node::Section { children, .. } => {
                1 + count_nodes(children)
            }
            _ => 1,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> ParseResult {
        super::parse(source, "test.tex", &ParseOptions::new())
    }

    #[test]
    fn parses_headings_paragraphs_and_formatting() {
        let parsed = parse("\\section{Title}\n\nHello \\textbf{bold} and \\texttt{code}.");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        assert!(matches!(children[0], Node::Section { level: 1, .. }));
        let Node::Paragraph {
            children: inlines, ..
        } = &children[1]
        else {
            panic!()
        };
        assert!(
            inlines
                .iter()
                .any(|node| matches!(node, Node::Strong { .. }))
        );
        assert!(inlines.iter().any(|node| matches!(node, Node::Mono { .. })));
    }

    #[test]
    fn nested_emphasis_resolves_as_an_involution() {
        let parsed = parse("\\emph{a \\emph{b} c}");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(matches!(children[0], Node::Emph { .. }));
        assert!(matches!(children[1], Node::Text { ref value, .. } if value == "b"));
        assert!(matches!(children[2], Node::Emph { .. }));
    }

    #[test]
    fn preserves_unknown_commands_with_warning() {
        let parsed = parse("Hello \\custom{x}.");
        assert_eq!(parsed.diagnostics[0].code, "L2T-1005");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(
            children
                .iter()
                .any(|node| matches!(node, Node::Unsupported { raw, .. } if raw == "\\custom{x}"))
        );
    }

    #[test]
    fn comments_are_removed_and_strict_promotes_warnings() {
        let parsed = super::parse(
            "left% comment\nright \\custom",
            "test.tex",
            &ParseOptions {
                strict: true,
                ..ParseOptions::new()
            },
        );
        assert_eq!(parsed.diagnostics[0].severity, Severity::Error);
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(matches!(children[0], Node::Text { ref value, .. } if value == "leftright "));
    }
}
