#[test]
fn cross_semantic_conversions_are_not_implicit() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/cross_semantic_implicit_bind.rs");
}
