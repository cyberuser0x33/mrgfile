use super::{Decl, Spec};

pub static SPEC: Spec = Spec {
    id: "java",
    indent_blocks: false,
    containers: &[
        Decl { kind: "class_declaration", bodies: &["class_body"] },
        Decl { kind: "interface_declaration", bodies: &["interface_body"] },
        Decl { kind: "enum_declaration", bodies: &["enum_body"] },
        Decl { kind: "record_declaration", bodies: &["class_body"] },
    ],
    functions: &[
        Decl { kind: "method_declaration", bodies: &["block"] },
        Decl { kind: "constructor_declaration", bodies: &["constructor_body"] },
    ],
    types: &[],
    transparent: &[],
    passthrough: &["field_declaration", "constant_declaration"],
};
