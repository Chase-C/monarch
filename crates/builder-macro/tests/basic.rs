use monarch_builder_macro::ChainableBuilder;

#[derive(Default, ChainableBuilder, PartialEq, Debug)]
struct BasicStruct {
    name: String,
    value: u32,
    optional_field: Option<String>,
}

#[derive(Default, ChainableBuilder, PartialEq, Debug)]
struct WithAttributes {
    #[builder(into)]
    name: String,
    
    #[builder(skip)]
    internal_id: u64,
    
    #[builder(name = "count")]
    value: u32,
    
    #[builder(into)]
    description: Option<String>,
}

#[derive(Default, ChainableBuilder, PartialEq, Debug)]
struct WithUnderscoreFields {
    _unused_field: String,
    normal_field: u32,
}

#[test]
fn test_basic_chaining() {
    let result = BasicStruct::default()
        .name("test".to_string())
        .value(42)
        .optional_field(Some("optional".to_string()));
    
    let expected = BasicStruct {
        name: "test".to_string(),
        value: 42,
        optional_field: Some("optional".to_string()),
    };
    
    assert_eq!(result, expected);
}

#[test]
fn test_into_attribute() {
    let result = WithAttributes::default()
        .name("test")  // &str -> String via Into
        .count(42)     // custom name
        .description("desc");  // &str -> Option<String> via Into
    
    let expected = WithAttributes {
        name: "test".to_string(),
        internal_id: 0,  // Default value due to skip
        value: 42,
        description: Some("desc".to_string()),
    };
    
    assert_eq!(result, expected);
}

#[test]
fn test_underscore_fields() {
    let result = WithUnderscoreFields::default()
        .unused_field("test".to_string())  // Should use name without underscore
        .normal_field(42);
    
    let expected = WithUnderscoreFields {
        _unused_field: "test".to_string(),
        normal_field: 42,
    };
    
    assert_eq!(result, expected);
}

#[test]
fn test_partial_chaining() {
    let result = BasicStruct::default()
        .name("partial".to_string());
    
    let expected = BasicStruct {
        name: "partial".to_string(),
        value: 0,  // Default
        optional_field: None,  // Default
    };
    
    assert_eq!(result, expected);
}