//! Demo: build an order through the aggregate's own doors, then read the events it recorded.

use ddd_domain_module::{Money, Order, OrderError, Quantity, Status};

fn money(cents: i64) -> Result<Money, OrderError> {
    Money::from_cents(cents)
}

fn main() {
    let mut order = Order::place(7);
    println!("placed: id {} status {:?}", order.id(), order.status());

    // The value objects refuse bad input, so the aggregate never has to check it again.
    println!("\nQuantity::new(0):        {:?}", Quantity::new(0));
    println!("Money::from_cents(-5):   {:?}", Money::from_cents(-5));

    order
        .add_line(
            " ab-12 ",
            Quantity::new(2).expect("2 is valid"),
            money(499).expect("non-negative"),
        )
        .expect("first line");
    order
        .add_line(
            "cd-34",
            Quantity::new(3).expect("3 is valid"),
            money(1_250).expect("non-negative"),
        )
        .expect("second line");
    println!(
        "total after two lines:   {} cents",
        order.total().expect("no overflow").cents()
    );

    // The refusals are part of the contract, not an afterthought.
    println!(
        "\nduplicate sku:           {:?}",
        order.add_line(
            "AB-12",
            Quantity::new(1).expect("1"),
            money(1).expect("non-negative")
        )
    );
    println!(
        "overflowing line:        {:?}",
        order.add_line(
            "EF-56",
            Quantity::new(1).expect("1"),
            money(i64::MAX).expect("non-negative")
        )
    );

    order.submit().expect("an order with lines");
    println!("\nafter submit:            {:?}", order.status());
    println!(
        "add after submit:        {:?}",
        order.add_line(
            "gh-78",
            Quantity::new(1).expect("1"),
            money(1).expect("non-negative")
        )
    );
    println!("double submit:           {:?}", order.submit());

    // Drain once, for the outbox the caller owns; the aggregate keeps nothing back.
    let events = order.drain_events();
    println!("\n{} event(s) for the outbox:", events.len());
    for event in &events {
        println!("  {event:?}");
    }
    println!("drained again:           {:?}", order.drain_events());
    println!(
        "aggregate still intact:  {} cents, status {:?}",
        order.total().expect("no overflow").cents(),
        order.status()
    );
    assert_eq!(order.status(), Status::Submitted);
}
