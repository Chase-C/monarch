use monarch_input::{
    Axis, AxisBinding1D, AxisBinding2D, AxisOptions1D, AxisOptions2D, BindingOptions, DeadZone2D, GamepadStick,
    GamepadTrigger, TriggerBinding, TriggerOptions, stick, stick_axis, trigger,
};

#[test]
fn trigger_binding_constructor_options_replace_input_options() {
    let input = trigger(GamepadTrigger::Left).dead_zone(0.25);
    assert_ne!(input.value(), &TriggerOptions::default());

    let binding = TriggerBinding::new(input, TriggerOptions::default());
    assert_eq!(binding.value(), &TriggerOptions::default());

    let explicit = TriggerOptions::default().sensitivity(2.0);
    let binding = TriggerBinding::with_options(
        trigger(GamepadTrigger::Left).dead_zone(0.25),
        explicit,
        BindingOptions::default(),
    );
    assert_eq!(binding.value(), &explicit);
}

#[test]
fn axis_binding_1d_constructor_options_replace_input_options() {
    let input = stick_axis(GamepadStick::Left, Axis::X).dead_zone(0.25);
    assert_ne!(input.value(), &AxisOptions1D::default());

    let binding = AxisBinding1D::new(input, AxisOptions1D::default());
    assert_eq!(binding.value(), &AxisOptions1D::default());

    let explicit = AxisOptions1D::default().sensitivity(2.0);
    let binding = AxisBinding1D::with_options(
        stick_axis(GamepadStick::Left, Axis::X).dead_zone(0.25),
        explicit,
        BindingOptions::default(),
    );
    assert_eq!(binding.value(), &explicit);
}

#[test]
fn axis_binding_2d_constructor_options_replace_input_options() {
    let input = stick(GamepadStick::Left).dead_zone(DeadZone2D::per_axis(0.25));
    assert_ne!(input.value(), &AxisOptions2D::default());

    let binding = AxisBinding2D::new(input, AxisOptions2D::default());
    assert_eq!(binding.value(), &AxisOptions2D::default());

    let explicit = AxisOptions2D::default().sensitivity(2.0);
    let binding = AxisBinding2D::with_options(
        stick(GamepadStick::Left).dead_zone(DeadZone2D::per_axis(0.25)),
        explicit,
        BindingOptions::default(),
    );
    assert_eq!(binding.value(), &explicit);
}
