use latex2typst_frontend::{ParseOptions, parse_document_str, parse_typst_document_str};
use latex2typst_ir::{IrDocument, Node};

const LATEX_BASIC: &str = include_str!("fixtures/supported/basic.tex");
const TYPST_BASIC: &str = include_str!("fixtures/supported/basic.typ");
const LATEX_EMPHASIS_SCOPE: &str = include_str!("fixtures/supported/emphasis-scope.tex");
const UNSUPPORTED_LATEX_LISTS: &str = include_str!("../../../corpus/unsupported/latex-lists.tex");
const UNSUPPORTED_LATEX_MATH: &str = include_str!("../../../corpus/unsupported/latex-math.tex");
const UNSUPPORTED_TYPST_LISTS: &str = include_str!("../../../corpus/unsupported/typst-lists.typ");

fn document_children(document: &IrDocument) -> &[Node] {
    match &document.document {
        Node::Document { children, .. } => children,
        _ => panic!("expected a Document node"),
    }
}

fn contains_unsupported(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Unsupported { .. } => true,
        Node::Document { children, .. }
        | Node::Paragraph { children, .. }
        | Node::Section { children, .. }
        | Node::Emph { children, .. }
        | Node::Strong { children, .. }
        | Node::Mono { children, .. } => contains_unsupported(children),
        _ => false,
    })
}

fn contains_math(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::Math { .. } | Node::DisplayMath { .. } => true,
        Node::Document { children, .. }
        | Node::Paragraph { children, .. }
        | Node::Section { children, .. } => contains_math(children),
        _ => false,
    })
}

fn contains_list(nodes: &[Node]) -> bool {
    nodes.iter().any(|node| match node {
        Node::ListBlock { .. } => true,
        Node::Document { children, .. }
        | Node::Paragraph { children, .. }
        | Node::Section { children, .. } => contains_list(children),
        _ => false,
    })
}

fn contains_text(nodes: &[Node], text: &str) -> bool {
    nodes.iter().any(|node| match node {
        Node::Text { value, .. } => value.contains(text),
        Node::Document { children, .. }
        | Node::Paragraph { children, .. }
        | Node::Section { children, .. }
        | Node::Emph { children, .. }
        | Node::Strong { children, .. }
        | Node::Mono { children, .. } => contains_text(children, text),
        _ => false,
    })
}

#[test]
fn equivalent_latex_and_typst_examples_produce_the_same_semantic_tree() {
    let options = ParseOptions::new();
    let latex = parse_document_str(LATEX_BASIC, "basic.tex", &options);
    let typst = parse_typst_document_str(TYPST_BASIC, "basic.typ", &options);

    assert!(latex.diagnostics.is_empty());
    assert!(typst.diagnostics.is_empty());
    assert_eq!(document_children(&latex), document_children(&typst));
}

#[test]
fn nested_latex_emph_toggles_off_only_inside_the_inner_group() {
    let parsed = parse_document_str(
        LATEX_EMPHASIS_SCOPE,
        "emphasis-scope.tex",
        &ParseOptions::new(),
    );
    let [Node::Paragraph { children, .. }] = document_children(&parsed) else {
        panic!("expected a single paragraph")
    };

    assert!(matches!(children[0], Node::Emph { .. }));
    assert!(matches!(children[1], Node::Text { ref value, .. } if value == "plain again"));
    assert!(matches!(children[2], Node::Emph { .. }));
}

#[test]
fn unsupported_latex_list_is_retained_and_reported() {
    let parsed = parse_document_str(
        UNSUPPORTED_LATEX_LISTS,
        "latex-lists.tex",
        &ParseOptions::new(),
    );

    assert!(!parsed.diagnostics.is_empty());
    assert!(contains_unsupported(document_children(&parsed)));
    assert!(!contains_list(document_children(&parsed)));
}

#[test]
fn unsupported_latex_math_is_not_mistaken_for_math_ir() {
    let parsed = parse_document_str(
        UNSUPPORTED_LATEX_MATH,
        "latex-math.tex",
        &ParseOptions::new(),
    );
    assert!(!contains_math(document_children(&parsed)));
    assert!(contains_text(
        document_children(&parsed),
        "$x^2 + y^2 = z^2$"
    ));
}

#[test]
fn unsupported_typst_list_markers_remain_plain_text() {
    let parsed = parse_typst_document_str(
        UNSUPPORTED_TYPST_LISTS,
        "typst-lists.typ",
        &ParseOptions::new(),
    );
    let [Node::Paragraph { children, .. }] = document_children(&parsed) else {
        panic!("expected a paragraph instead of a list")
    };

    assert!(!contains_list(document_children(&parsed)));
    assert!(
        matches!(children[0], Node::Text { ref value, .. } if value.contains("- First item - Second item"))
    );
}
