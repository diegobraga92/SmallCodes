use language_foundations::*;

#[test]
fn temperature_normalises_units() {
    assert!((Temp::Fahrenheit(212.0).to_celsius() - 100.0).abs() < 1e-9);
    assert_eq!(Temp::Celsius(37.0).to_celsius(), 37.0);
    assert_eq!(Temp::Celsius(37.0).label(), "37.0°C");
}

#[test]
fn traits_dispatch_through_objects() {
    let shapes: Vec<Box<dyn Shape>> = vec![
        Box::new(Circle { radius: 2.0 }),
        Box::new(Rectangle {
            width: 3.0,
            height: 4.0,
        }),
    ];
    assert_eq!(shapes[1].name(), "rectangle");
    let expected = std::f64::consts::PI * 4.0 + 12.0;
    assert!((total_area(&shapes) - expected).abs() < 1e-9);
}

#[test]
fn generic_largest_works_for_many_types() {
    assert_eq!(largest(&[3, 9, 2]), Some(9));
    assert_eq!(largest(&['a', 'z', 'm']), Some('z'));
    assert_eq!(largest::<i32>(&[]), None);
}

#[test]
fn module_enforces_invariant() {
    assert_eq!(bounded::Percentage::new(140).get(), 100);
    assert_eq!(bounded::Percentage::new(-5).get(), 0);
    assert_eq!(bounded::Percentage::new(42).get(), 42);
}
