use super::{Decl, Spec};

pub static SPEC: Spec = Spec {
    id: "go",
    indent_blocks: false,
    containers: &[],
    functions: &[
        Decl { kind: "function_declaration", bodies: &["block"] },
        Decl { kind: "method_declaration", bodies: &["block"] },
    ],
    // `type Foo struct {..}` is a `type_declaration > type_spec > struct_type`;
    // the generic walker prints it verbatim when no direct body child exists.
    types: &[],
    transparent: &[],
    passthrough: &["type_declaration", "const_declaration", "var_declaration"],
};
