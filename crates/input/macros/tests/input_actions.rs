#[test]
fn input_actions_macro_cases() {
    let t = trybuild::TestCases::new();
    t.pass("tests/ui/snake_case.rs");
    t.compile_fail("tests/ui/invalid_attribute.rs");
    t.compile_fail("tests/ui/accessor_name_collision.rs");
}
