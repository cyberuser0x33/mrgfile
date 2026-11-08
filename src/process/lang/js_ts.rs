use super::{Decl, Spec};

pub static JS: Spec = Spec {
    id: "javascript",
    indent_blocks: false,
    containers: &[
        Decl { kind: "class_declaration", bodies: &["class_body"] },
        Decl { kind: "class", bodies: &["class_body"] },
    ],
    functions: &[
        Decl { kind: "function_declaration", bodies: &["statement_block"] },
        Decl { kind: "generator_function_declaration", bodies: &["statement_block"] },
        Decl { kind: "method_definition", bodies: &["statement_block"] },
    ],
    types: &[],
    transparent: &["export_statement"],
    passthrough: &[],
};

/// TypeScript and TSX use the dedicated grammars (0.1.x parsed them as plain JavaScript).
pub static TS: Spec = Spec {
    id: "typescript",
    indent_blocks: false,
    containers: &[
        Decl { kind: "class_declaration", bodies: &["class_body"] },
        Decl { kind: "abstract_class_declaration", bodies: &["class_body"] },
        Decl { kind: "interface_declaration", bodies: &["interface_body", "object_type"] },
        Decl { kind: "internal_module", bodies: &["statement_block"] },
        Decl { kind: "module", bodies: &["statement_block"] },
    ],
    functions: &[
        Decl { kind: "function_declaration", bodies: &["statement_block"] },
        Decl { kind: "generator_function_declaration", bodies: &["statement_block"] },
        Decl { kind: "method_definition", bodies: &["statement_block"] },
    ],
    types: &[Decl { kind: "enum_declaration", bodies: &["enum_body"] }],
    transparent: &["export_statement", "ambient_declaration"],
    passthrough: &[
        "type_alias_declaration",
        "function_signature",
        "method_signature",
        "abstract_method_signature",
        "property_signature",
        "public_field_definition",
    ],
};
