use std::collections::BTreeMap;

use latex2typst_ir::{Diagnostic, DocumentMeta, Node, Severity};

use crate::{ParseOptions, ParseResult, normalize_whitespace};

#[derive(Clone, Copy, Default)]
struct Styles(u8);

impl Styles {
    const EMPH: u8 = 1 << 0;
    const STRONG: u8 = 1 << 1;
    const MONO: u8 = 1 << 2;
    const SMALL_CAPS: u8 = 1 << 3;
    const UNDERLINE: u8 = 1 << 4;
    const STRIKEOUT: u8 = 1 << 5;

    fn with(self, operator: u8) -> Self {
        Self(self.0 | operator)
    }

    fn toggled(self, operator: u8) -> Self {
        Self(self.0 ^ operator)
    }

    fn contains(self, operator: u8) -> bool {
        self.0 & operator != 0
    }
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
            flush_paragraph(&mut paragraph, &mut children, &mut diagnostics);
            continue;
        }

        if let Some((level, numbered, title, consumed)) = heading(trimmed) {
            flush_paragraph(&mut paragraph, &mut children, &mut diagnostics);
            let (inlines, found) = parse_inline(title, Styles::default());
            diagnostics.extend(found);
            children.push(Node::Section {
                level,
                children: inlines,
                label: None,
                numbered,
                span: None,
            });
            let trailing = trimmed.get(consumed..).unwrap_or_default().trim();
            if !trailing.is_empty() {
                paragraph.push_str(trailing);
            }
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(trimmed);
        }
    }
    flush_paragraph(&mut paragraph, &mut children, &mut diagnostics);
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

fn heading(line: &str) -> Option<(u8, bool, &str, usize)> {
    let commands = [
        ("\\section", 1),
        ("\\subsection", 2),
        ("\\subsubsection", 3),
        ("\\paragraph", 4),
        ("\\subparagraph", 5),
    ];
    for (command, level) in commands {
        if let Some(rest) = line.strip_prefix(command) {
            if rest
                .chars()
                .next()
                .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '@')
            {
                continue;
            }
            let (numbered, rest) = rest.strip_prefix('*').map_or((true, rest), |r| (false, r));
            let mut cursor = line.len() - rest.len();
            cursor = skip_whitespace(line, cursor);
            if line.as_bytes().get(cursor) == Some(&b'[') {
                let (_, consumed) = take_group(&line[cursor..], b'[')?;
                cursor += consumed;
                cursor = skip_whitespace(line, cursor);
            }
            let (title, consumed) = take_group(line.get(cursor..)?, b'{')?;
            return Some((level, numbered, title, cursor + consumed));
        }
    }
    None
}

fn skip_whitespace(source: &str, mut cursor: usize) -> usize {
    while cursor < source.len() && source.as_bytes()[cursor].is_ascii_whitespace() {
        cursor += 1;
    }
    cursor
}

fn flush_paragraph(
    paragraph: &mut String,
    children: &mut Vec<Node>,
    diagnostics: &mut Vec<Diagnostic>,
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
    let tokens = lex(source);
    let unmatched_groups = find_unmatched_groups(&tokens);
    let mut nodes = Vec::new();
    let mut diagnostics = Vec::new();
    let mut plain = String::new();
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        match token.kind {
            TokenKind::Text => {
                plain.extend(
                    source[token.start..token.end]
                        .chars()
                        .map(|ch| if ch == '~' { '\u{00a0}' } else { ch }),
                );
            }
            TokenKind::GroupStart | TokenKind::GroupEnd if unmatched_groups[index] => {
                let brace = if matches!(token.kind, TokenKind::GroupStart) {
                    '{'
                } else {
                    '}'
                };
                plain.push(brace);
                diagnostics.push(Diagnostic::error(
                    if brace == '{' { "L2T-1001" } else { "L2T-1002" },
                    if brace == '{' {
                        "не закрыта группа LaTeX"
                    } else {
                        "лишняя закрывающая скобка LaTeX"
                    },
                ));
            }
            TokenKind::GroupStart | TokenKind::GroupEnd => {}
            TokenKind::ControlSymbol(symbol) => match symbol {
                '\\' => {
                    push_text(&mut nodes, &plain, styles);
                    plain.clear();
                    nodes.push(Node::LineBreak { span: None });
                }
                ',' => plain.push(' '),
                _ => plain.push(symbol),
            },
            TokenKind::ControlWord => {
                push_text(&mut nodes, &plain, styles);
                plain.clear();
                let name = &source[token.start + 1..token.end];
                let arg_start = skip_whitespace(source, token.end);
                if let Some((body, used)) = source
                    .get(arg_start..)
                    .and_then(|rest| take_group(rest, b'{'))
                {
                    if let Some(inner_styles) = style_for_command(name, styles) {
                        let (content, found) = parse_inline(body, inner_styles);
                        diagnostics.extend(found);
                        nodes.extend(content);
                    } else {
                        let raw = &source[token.start..arg_start + used];
                        unsupported_command(&mut nodes, &mut diagnostics, name, raw);
                    }
                    while index + 1 < tokens.len() && tokens[index + 1].start < arg_start + used {
                        index += 1;
                    }
                } else if matches!(name, "newline" | "linebreak" | "par") {
                    nodes.push(Node::LineBreak { span: None });
                } else if !append_known_command(name, &mut plain) {
                    let raw = &source[token.start..token.end];
                    unsupported_command(&mut nodes, &mut diagnostics, name, raw);
                }
            }
        }
        index += 1;
    }
    push_text(&mut nodes, &plain, styles);
    (nodes, diagnostics)
}

#[derive(Clone, Copy)]
struct Token {
    kind: TokenKind,
    start: usize,
    end: usize,
}

#[derive(Clone, Copy)]
enum TokenKind {
    Text,
    ControlWord,
    ControlSymbol(char),
    GroupStart,
    GroupEnd,
}

fn lex(source: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut cursor = 0;
    while cursor < source.len() {
        let start = cursor;
        let ch = source[cursor..].chars().next().unwrap_or('\0');
        match ch {
            '\\' => {
                cursor += ch.len_utf8();
                if cursor == source.len() {
                    tokens.push(Token {
                        kind: TokenKind::ControlSymbol('\\'),
                        start,
                        end: cursor,
                    });
                    continue;
                }
                let next = source[cursor..].chars().next().unwrap_or('\0');
                if next.is_ascii_alphabetic() || next == '@' {
                    cursor += next.len_utf8();
                    while cursor < source.len() {
                        let current = source[cursor..].chars().next().unwrap_or('\0');
                        if current.is_ascii_alphabetic() || current == '@' {
                            cursor += current.len_utf8();
                        } else {
                            break;
                        }
                    }
                    tokens.push(Token {
                        kind: TokenKind::ControlWord,
                        start,
                        end: cursor,
                    });
                } else {
                    cursor += next.len_utf8();
                    tokens.push(Token {
                        kind: TokenKind::ControlSymbol(next),
                        start,
                        end: cursor,
                    });
                }
            }
            '{' => {
                cursor += 1;
                tokens.push(Token {
                    kind: TokenKind::GroupStart,
                    start,
                    end: cursor,
                });
            }
            '}' => {
                cursor += 1;
                tokens.push(Token {
                    kind: TokenKind::GroupEnd,
                    start,
                    end: cursor,
                });
            }
            _ => {
                cursor += ch.len_utf8();
                while cursor < source.len() {
                    let current = source[cursor..].chars().next().unwrap_or('\0');
                    if matches!(current, '\\' | '{' | '}') {
                        break;
                    }
                    cursor += current.len_utf8();
                }
                tokens.push(Token {
                    kind: TokenKind::Text,
                    start,
                    end: cursor,
                });
            }
        }
    }
    tokens
}

fn find_unmatched_groups(tokens: &[Token]) -> Vec<bool> {
    let mut unmatched = vec![false; tokens.len()];
    let mut opens = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        match token.kind {
            TokenKind::GroupStart => opens.push(index),
            TokenKind::GroupEnd if opens.pop().is_none() => unmatched[index] = true,
            _ => {}
        }
    }
    for index in opens {
        unmatched[index] = true;
    }
    unmatched
}

fn style_for_command(name: &str, styles: Styles) -> Option<Styles> {
    match name {
        "textbf" | "mathbf" => Some(styles.with(Styles::STRONG)),
        "texttt" | "mathtt" => Some(styles.with(Styles::MONO)),
        "textit" | "textsl" => Some(styles.with(Styles::EMPH)),
        "emph" => Some(styles.toggled(Styles::EMPH)),
        "textsc" => Some(styles.with(Styles::SMALL_CAPS)),
        "underline" => Some(styles.with(Styles::UNDERLINE)),
        "sout" => Some(styles.with(Styles::STRIKEOUT)),
        _ => None,
    }
}

fn append_known_command(name: &str, output: &mut String) -> bool {
    match name {
        "LaTeX" => output.push_str("LaTeX"),
        "TeX" => output.push_str("TeX"),
        "ldots" | "dots" => output.push('…'),
        "quad" | "qquad" | "enspace" | "enskip" => output.push(' '),
        _ => return false,
    }
    true
}

fn unsupported_command(
    nodes: &mut Vec<Node>,
    diagnostics: &mut Vec<Diagnostic>,
    name: &str,
    raw: &str,
) {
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

fn push_text(nodes: &mut Vec<Node>, value: &str, styles: Styles) {
    if value.is_empty() {
        return;
    }
    let mut node = Node::Text {
        value: normalize_whitespace(value),
        span: None,
    };
    if styles.contains(Styles::MONO) {
        node = Node::Mono {
            children: vec![node],
            span: None,
        };
    }
    if styles.contains(Styles::STRONG) {
        node = Node::Strong {
            children: vec![node],
            span: None,
        };
    }
    if styles.contains(Styles::EMPH) {
        node = Node::Emph {
            children: vec![node],
            span: None,
        };
    }
    if styles.contains(Styles::SMALL_CAPS) {
        node = Node::SmallCaps {
            children: vec![node],
            span: None,
        };
    }
    if styles.contains(Styles::UNDERLINE) {
        node = Node::Underline {
            children: vec![node],
            span: None,
        };
    }
    if styles.contains(Styles::STRIKEOUT) {
        node = Node::Strikeout {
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

    #[test]
    fn optional_heading_argument_and_trailing_text_are_parsed() {
        let parsed = parse("\\section[short title]{Long title} Opening sentence.");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let [
            Node::Section {
                children: title, ..
            },
            Node::Paragraph { children: body, .. },
        ] = children.as_slice()
        else {
            panic!("expected a section followed by its trailing paragraph")
        };
        assert!(matches!(title[0], Node::Text { ref value, .. } if value == "Long title"));
        assert!(matches!(body[0], Node::Text { ref value, .. } if value == "Opening sentence."));
    }

    #[test]
    fn lexer_decodes_escaped_symbols_and_line_breaks() {
        let parsed = parse(r"A \% B \& C \\ D");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(matches!(children[0], Node::Text { ref value, .. } if value == "A % B & C "));
        assert!(matches!(children[1], Node::LineBreak { .. }));
        assert!(matches!(children[2], Node::Text { ref value, .. } if value == " D"));
    }

    #[test]
    fn lexer_maps_tilde_to_a_nonbreaking_space() {
        let parsed = parse("A~B");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(matches!(children[0], Node::Text { ref value, .. } if value == "A\u{00a0}B"));
    }

    #[test]
    fn maps_small_caps_underline_and_strikeout_operators() {
        let parsed = parse(r"\textsc{small} \underline{under} \sout{strike}");
        let Node::Document { children, .. } = parsed.document else {
            panic!()
        };
        let Node::Paragraph { children, .. } = &children[0] else {
            panic!()
        };
        assert!(
            children
                .iter()
                .any(|node| matches!(node, Node::SmallCaps { .. }))
        );
        assert!(
            children
                .iter()
                .any(|node| matches!(node, Node::Underline { .. }))
        );
        assert!(
            children
                .iter()
                .any(|node| matches!(node, Node::Strikeout { .. }))
        );
    }

    #[test]
    fn malformed_groups_are_diagnosed_without_dropping_braces() {
        for source in ["{unclosed", "extra}"] {
            let parsed = parse(source);
            assert!(
                parsed.diagnostics.iter().any(|diagnostic| {
                    matches!(diagnostic.code.as_str(), "L2T-1001" | "L2T-1002")
                })
            );
            let Node::Document { children, .. } = parsed.document else {
                panic!()
            };
            let Node::Paragraph { children, .. } = &children[0] else {
                panic!()
            };
            let Node::Text { value, .. } = &children[0] else {
                panic!()
            };
            assert_eq!(value, source);
        }
    }
}
