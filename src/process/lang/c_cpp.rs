use super::{Decl, Spec};

pub static C: Spec = Spec {
    id: "c",
    indent_blocks: false,
    containers: &[],
    functions: &[Decl { kind: "function_definition", bodies: &["compound_statement"] }],
    types: &[
        Decl { kind: "struct_specifier", bodies: &["field_declaration_list"] },
        Decl { kind: "enum_specifier", bodies: &["enumerator_list"] },
    ],
    transparent: &[],
    passthrough: &["declaration", "type_definition"],
};

pub static CPP: Spec = Spec {
    id: "cpp",
    indent_blocks: false,
    containers: &[
        Decl { kind: "namespace_definition", bodies: &["declaration_list"] },
        Decl { kind: "class_specifier", bodies: &["field_declaration_list"] },
        Decl { kind: "struct_specifier", bodies: &["field_declaration_list"] },
    ],
    functions: &[Decl { kind: "function_definition", bodies: &["compound_statement"] }],
    types: &[Decl { kind: "enum_specifier", bodies: &["enumerator_list"] }],
    transparent: &["template_declaration", "linkage_specification"],
    passthrough: &["declaration", "field_declaration", "type_definition", "alias_declaration"],
};
