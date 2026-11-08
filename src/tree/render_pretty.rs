//! Classic `├── │ └──` tree (0.1.x look), kept as `--tree pretty`.

use super::{Item, Kind, ancestor, dir_depth, split_path};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Default)]
struct Node<'a> {
    kind: Option<Kind>,
    count: Option<u32>,
    kids: BTreeMap<&'a str, Node<'a>>,
}

pub fn render(items: &[Item<'_>], project: &str, depth: Option<usize>, out: &mut String) {
    let in_scope = |it: &Item<'_>| -> bool {
        let dir = if it.kind == Kind::Dir { it.path } else { split_path(it.path).0 };
        depth.is_none_or(|max| dir_depth(dir) <= max)
    };

    // Pass 1: count entries hidden by the depth limit, per surviving ancestor directory.
    let mut hidden: BTreeMap<&str, usize> = BTreeMap::new();
    if let Some(max) = depth {
        for it in items.iter().filter(|it| !in_scope(it)) {
            let dir = if it.kind == Kind::Dir { it.path } else { split_path(it.path).0 };
            *hidden.entry(ancestor(dir, max)).or_default() += 1;
        }
    }
    let labels: Vec<(&str, String)> = hidden.iter().map(|(d, n)| (*d, format!("…(+{n})"))).collect();

    // Pass 2: build the tree.
    let mut root = Node::default();
    for it in items.iter().filter(|it| in_scope(it)) {
        let mut cur = &mut root;
        for part in it.path.split('/') {
            cur = cur.kids.entry(part).or_default();
        }
        cur.kind = Some(it.kind);
        cur.count = it.count;
    }
    for (dir, label) in &labels {
        let mut cur = &mut root;
        for part in dir.split('/').filter(|p| !p.is_empty()) {
            cur = cur.kids.entry(part).or_default();
        }
        cur.kids.entry(label.as_str()).or_default().kind = Some(Kind::File);
    }

    out.push_str(project);
    out.push_str("/\n");
    let mut prefix = String::new();
    write_children(&root, &mut prefix, out);
}

fn is_dir(n: &Node<'_>) -> bool {
    !n.kids.is_empty() || n.kind == Some(Kind::Dir)
}

fn write_children(node: &Node<'_>, prefix: &mut String, out: &mut String) {
    let mut kids: Vec<(&&str, &Node<'_>)> = node.kids.iter().collect();
    kids.sort_by(|a, b| is_dir(b.1).cmp(&is_dir(a.1)).then_with(|| a.0.cmp(b.0)));
    let last = kids.len().saturating_sub(1);
    for (i, (name, child)) in kids.into_iter().enumerate() {
        let tail = i == last;
        out.push_str(prefix);
        out.push_str(if tail { "└── " } else { "├── " });
        out.push_str(name);
        match child.kind {
            Some(Kind::Skipped) => out.push('!'),
            Some(Kind::IgnoredDir) => {
                out.push_str("/!");
                if let Some(c) = child.count {
                    let _ = write!(out, "({c})");
                }
            }
            _ => {}
        }
        out.push('\n');
        if !child.kids.is_empty() {
            let mark = prefix.len();
            prefix.push_str(if tail { "    " } else { "│   " });
            write_children(child, prefix, out);
            prefix.truncate(mark);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classic_layout() {
        let items = [
            Item::new("src/main.rs", Kind::File),
            Item::new("src/lib.rs", Kind::File),
            Item::new("Cargo.toml", Kind::File),
            Item::new("logo.png", Kind::Skipped),
        ];
        let mut s = String::new();
        render(&items, "proj", None, &mut s);
        assert_eq!(s, "proj/\n├── src\n│   ├── lib.rs\n│   └── main.rs\n├── Cargo.toml\n└── logo.png!\n");
    }
}
