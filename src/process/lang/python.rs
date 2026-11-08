use super::{Decl, Spec};

pub static SPEC: Spec = Spec {
    id: "python",
    indent_blocks: true,
    containers: &[Decl { kind: "class_definition", bodies: &["block"] }],
    functions: &[Decl { kind: "function_definition", bodies: &["block"] }],
    types: &[],
    transparent: &["decorated_definition"],
    passthrough: &[],
};
