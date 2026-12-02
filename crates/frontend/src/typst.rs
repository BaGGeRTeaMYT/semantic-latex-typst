use std::collections::BTreeMap;

use latex2typst_ir::{Diagnostic, DocumentMeta, Node, Severity};

use crate::latex::take_group;
use crate::{ParseOptions, ParseResult, normalize_whitespace};

pub(super) fn parse(source: &str, _filename: &str, options: &ParseOptions) -> ParseResult {
    let normalized = source.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut children = Vec::new();
    let mut diagnostics = Vec::new();
    let mut paragraph = Vec::new();

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush(&mut paragraph, &mut children, &mut diagnostics, options);
            continue;
        }
        if let Some((level, title)) = typst_heading(trimmed) {
            flush(&mut paragraph, &mut children, &mut diagnostics, options);
            let (inlines, found) = inline(title);
            diagnostics.extend(found);
            children.push(Node::Section {
                level,
                children: inlines,
                label: None,
                numbered: true,
                span: None,
            });
        } else {
            paragraph.push(trimmed.to_owned());
        }
    }
    flush(&mut paragraph, &mut children, &mut diagnostics, options);
    if options.strict {
        for diagnostic in &mut diagnostics {
            if diagnostic.severity == Severity::Warning {
                diagnostic.severity = Severity::Error;
            }
        }
    }

    ParseResult {
        document: Node::Document {
            meta: DocumentMeta::default(),
            children: children.clone(),
        },
        diagnostics,
        stats: BTreeMap::from([
            ("bytes".to_owned(), normalized.len() as u64),
            ("nodes".to_owned(), count_nodes(&children)),
        ]),
    }
}

fn typst_heading(line: &str) -> Option<(u8, &str)> {
    let count = line.bytes().take_while(|byte| *byte == b'=').count();
    if count > 0
        && line
            .as_bytes()
            .get(count)
            .is_some_and(u8::is_ascii_whitespace)
    {
        Some((
            u8::try_from(count.min(6)).unwrap_or(6),
            line[count..].trim(),
        ))
    } else {
        None
    }
}

fn flush(
    paragraph: &mut Vec<String>,
    children: &mut Vec<Node>,
    diagnostics: &mut Vec<Diagnostic>,
    options: &ParseOptions,
) {
    if paragraph.is_empty() {
        return;
    }
    let text = paragraph.join(" ");
    let (inlines, mut found) = inline(&text);
    if options.strict {
        for diagnostic in &mut found {
            if diagnostic.severity == Severity::Warning {
                diagnostic.severity = Severity::Error;
            }
        }
    }
    diagnostics.extend(found);
    children.push(Node::Paragraph {
        children: inlines,
        span: None,
    });
    paragraph.clear();
}

fn inline(source: &str) -> (Vec<Node>, Vec<Diagnostic>) {
    let mut nodes = Vec::new();
    let mut diagnostics = Vec::new();
    let mut plain = String::new();
    let mut i = 0;
    while i < source.len() {
        let rest = &source[i..];
        if rest.starts_with('*') || rest.starts_with('_') || rest.starts_with('`') {
            let marker = rest.as_bytes()[0] as char;
            let run = if rest.starts_with("**") { 2 } else { 1 };
            let delim = marker.to_string().repeat(run);
            if let Some(end) = source[i + delim.len()..].find(&delim) {
                flush_text(&mut nodes, &std::mem::take(&mut plain));
                let start = i + delim.len();
                let body = &source[start..start + end];
                let (children, found) = inline(body);
                diagnostics.extend(found);
                let node = if marker == '`' {
                    Node::Mono {
                        children: vec![Node::Text {
                            value: body.to_owned(),
                            span: None,
                        }],
                        span: None,
                    }
                } else if marker == '*' {
                    canonical_wrapper(children, InlineStyle::Strong)
                } else {
                    canonical_wrapper(children, InlineStyle::Emph)
                };
                nodes.push(node);
                i = start + end + delim.len();
                continue;
            }
        }
        if rest.starts_with('#') {
            if let Some((node, used, warning, nested)) = parse_hash_command(rest) {
                flush_text(&mut nodes, &std::mem::take(&mut plain));
                diagnostics.extend(nested);
                if let Some(message) = warning {
                    diagnostics.push(Diagnostic::warning("L2T-1005", message));
                }
                nodes.push(node);
                i += used;
                continue;
            }
        }
        let ch = rest.chars().next().unwrap_or('\0');
        plain.push(ch);
        i += ch.len_utf8();
    }
    flush_text(&mut nodes, &plain);
    (nodes, diagnostics)
}

fn parse_hash_command(source: &str) -> Option<(Node, usize, Option<String>, Vec<Diagnostic>)> {
    let bytes = source.as_bytes();
    let mut end = 1;
    while end < bytes.len() && (bytes[end].is_ascii_alphabetic() || bytes[end] == b'_') {
        end += 1;
    }
    if end == 1 {
        return None;
    }
    let name = &source[1..end];
    let mut arg = end;
    while arg < bytes.len() && bytes[arg].is_ascii_whitespace() {
        arg += 1;
    }
    let (body, used) = source.get(arg..).and_then(|tail| take_group(tail, b'['))?;
    let (children, nested_diagnostics) = inline(body);
    let node = match name {
        "strong" => canonical_wrapper(children, InlineStyle::Strong),
        "emph" => canonical_wrapper(children, InlineStyle::Emph),
        "text" => Node::Text {
            value: body.to_owned(),
            span: None,
        },
        _ => Node::Unsupported {
            raw: source[..arg + used].to_owned(),
            reason: "unsupported Typst function".to_owned(),
            command: Some(name.to_owned()),
            span: None,
        },
    };
    let warning = if matches!(name, "strong" | "emph" | "text") {
        None
    } else {
        Some(format!("неподдерживаемая функция Typst #{name}"))
    };
    Some((node, arg + used, warning, nested_diagnostics))
}

#[derive(Clone, Copy)]
enum InlineStyle {
    Strong,
    Emph,
}

fn canonical_wrapper(children: Vec<Node>, style: InlineStyle) -> Node {
    let mut flattened = Vec::new();
    for child in children {
        match (style, child) {
            (InlineStyle::Strong, Node::Strong { children, .. })
            | (InlineStyle::Emph, Node::Emph { children, .. }) => flattened.extend(children),
            (_, child) => flattened.push(child),
        }
    }
    match style {
        InlineStyle::Strong => Node::Strong {
            children: flattened,
            span: None,
        },
        InlineStyle::Emph => Node::Emph {
            children: flattened,
            span: None,
        },
    }
}

fn flush_text(nodes: &mut Vec<Node>, value: &str) {
    if !value.is_empty() {
        nodes.push(Node::Text {
            value: normalize_whitespace(value),
            span: None,
        });
    }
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
    use crate::ParseOptions;

    #[test]
    fn parses_typst_headings_and_inline_styles() {
        let parsed = parse(
            "= Title\n\nText *bold* and _emphasized_ with `code`.",
            "test.typ",
            &ParseOptions::new(),
        );
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        assert!(matches!(children[0], Node::Section { level: 1, .. }));
        let Node::Paragraph { children, .. } = &children[1] else {
            panic!()
        };
        assert!(
            children
                .iter()
                .any(|node| matches!(node, Node::Strong { .. }))
        );
        assert!(
            children
                .iter()
                .any(|node| matches!(node, Node::Emph { .. }))
        );
        assert!(
            children
                .iter()
                .any(|node| matches!(node, Node::Mono { .. }))
        );
    }

    #[test]
    fn unsupported_typst_function_is_retained() {
        let parsed = parse("#custom[content]", "test.typ", &ParseOptions::new());
        assert_eq!(parsed.diagnostics[0].code, "L2T-1005");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(
            matches!(children[0], Node::Unsupported { ref raw, .. } if raw == "#custom[content]")
        );
    }

    #[test]
    fn nested_idempotent_formatting_is_flattened() {
        let parsed = parse("#strong[a #strong[b]]", "test.typ", &ParseOptions::new());
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(matches!(children[0], Node::Strong { .. }));
        let Node::Strong { children, .. } = &children[0] else {
            panic!()
        };
        assert!(
            children
                .iter()
                .all(|node| !matches!(node, Node::Strong { .. }))
        );
    }
}
