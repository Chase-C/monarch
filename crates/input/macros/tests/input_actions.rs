#[test]
fn input_actions_macro_cases() {
    let t = trybuild::TestCases::new();
    t.pass("tests/ui/snake_case.rs");
    t.pass("tests/ui/variant_attributes.rs");
    t.compile_fail("tests/ui/invalid_attribute.rs");
    t.compile_fail("tests/ui/axis_missing_suffix.rs");
    t.compile_fail("tests/ui/vector_missing_suffix.rs");
    t.compile_fail("tests/ui/duplicate_action_attribute.rs");
    t.compile_fail("tests/ui/missing_action_attribute.rs");
    t.compile_fail("tests/ui/accessor_name_collision.rs");
    t.compile_fail("tests/ui/trigger_accessor_name_collision.rs");
    t.compile_fail("tests/ui/builder_method_name_collision.rs");
    t.compile_fail("tests/ui/builder_method_name_collision_axis1d.rs");
    t.compile_fail("tests/ui/builder_method_name_collision_axis2d.rs");
    t.compile_fail("tests/ui/builder_method_name_collision_delta1d.rs");
    t.compile_fail("tests/ui/builder_method_name_collision_delta2d.rs");
}
