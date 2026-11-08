use super::{Decl, Spec};

pub static SPEC: Spec = Spec {
    id: "rust",
    indent_blocks: false,
    containers: &[
        Decl { kind: "impl_item", bodies: &["declaration_list"] },
        Decl { kind: "trait_item", bodies: &["declaration_list"] },
        Decl { kind: "mod_item", bodies: &["declaration_list"] },
    ],
    functions: &[Decl { kind: "function_item", bodies: &["block"] }],
    types: &[
        Decl { kind: "struct_item", bodies: &["field_declaration_list", "ordered_field_declaration_list"] },
        Decl { kind: "enum_item", bodies: &["enum_variant_list"] },
        Decl { kind: "union_item", bodies: &["field_declaration_list"] },
    ],
    transparent: &[],
    passthrough: &["function_signature_item", "const_item", "static_item", "type_item", "associated_type"],
};
