#[test]
fn cross_semantic_conversions_are_not_implicit() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/cross_semantic_implicit_bind.rs");
}

#[test]
fn per_step_button_sources_are_rejected_as_preconditions() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/per_step_precondition_rejected.rs");
}

#[test]
fn bare_keycode_bindings_require_key_helper() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/bare_keycode_bind.rs");
}
