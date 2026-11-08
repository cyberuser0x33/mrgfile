//! Code skeleton: signatures without bodies.

use super::{
    fallback,
    lang::{self, Spec},
};
use tree_sitter::Node;

fn note(ext: &str) -> &'static str {
    match fallback::comment_style(ext) {
        fallback::CommentStyle::Hash => "# [skeleton]\n",
        fallback::CommentStyle::Html => "<!-- [skeleton] -->\n",
        _ => "// [skeleton]\n",
    }
}

pub fn skeleton(src: &str, ext: &str, out: &mut String) {
    out.push_str(note(ext));
    if let Some(l) = lang::lang_for(ext) {
        if let Some(tree) = lang::parse(&l, src) {
            let before = out.len();
            walk(tree.root_node(), src, l.spec, out);
            if out.len() > before {
                return;
            }
        }
    }
    fallback::skeleton(src, ext, out);
}

fn text(src: &str, a: usize, b: usize) -> &str {
    src.get(a..b).unwrap_or("")
}

fn line_start(src: &str, pos: usize) -> usize {
    src.as_bytes()[..pos.min(src.len())].iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1)
}

fn body_of<'t>(node: Node<'t>, kinds: &[&str]) -> Option<Node<'t>> {
    let mut c = node.walk();
    node.children(&mut c).find(|n| kinds.contains(&n.kind()))
}

/// From the start of the declaration's line (keeps indentation/decorators) up to `end`.
fn signature<'a>(src: &'a str, node: Node<'_>, end: usize) -> &'a str {
    let start_node = match node.parent() {
        Some(p) if p.kind() == "decorated_definition" => p,
        _ => node,
    };
    text(src, line_start(src, start_node.start_byte()), end).trim_end()
}

fn indent_of<'a>(src: &'a str, node: Node<'_>) -> &'a str {
    let ls = line_start(src, node.start_byte());
    let line = text(src, ls, node.start_byte());
    let ws = line.len() - line.trim_start().len();
    &line[..ws]
}

fn walk(node: Node<'_>, src: &str, spec: &Spec, out: &mut String) {
    let kind = node.kind();

    if let Some(d) = spec.containers.iter().find(|d| d.kind == kind) {
        if let Some(body) = body_of(node, d.bodies) {
            out.push_str(signature(src, node, body.start_byte()));
            out.push_str(if spec.indent_blocks { ":\n" } else { " {\n" });
            let mut c = body.walk();
            for child in body.children(&mut c) {
                walk(child, src, spec, out);
            }
            if !spec.indent_blocks {
                out.push_str(indent_of(src, node));
                out.push_str("}\n");
            }
            out.push('\n');
            return;
        }
    }
    if let Some(d) = spec.functions.iter().find(|d| d.kind == kind) {
        if let Some(body) = body_of(node, d.bodies) {
            out.push_str(signature(src, node, body.start_byte()));
            out.push_str(if spec.indent_blocks { " ...\n" } else { " { ... }\n" });
            return;
        }
    }
    if let Some(d) = spec.types.iter().find(|d| d.kind == kind) {
        if let Some(body) = body_of(node, d.bodies) {
            out.push_str(signature(src, node, body.start_byte()));
            out.push_str(" { ... }\n");
            return;
        }
    }
    if spec.passthrough.contains(&kind) || is_leaf_declaration(kind, spec, node) {
        out.push_str(text(src, line_start(src, node.start_byte()), node.end_byte()));
        out.push('\n');
        return;
    }
    if node.parent().is_none() || spec.transparent.contains(&kind) {
        let mut c = node.walk();
        for child in node.children(&mut c) {
            walk(child, src, spec, out);
        }
    }
}

/// Container/function/type nodes without a recognised body (`struct A;`, prototypes) print verbatim.
fn is_leaf_declaration(kind: &str, spec: &Spec, _node: Node<'_>) -> bool {
    spec.containers.iter().chain(spec.functions).chain(spec.types).any(|d| d.kind == kind)
}
