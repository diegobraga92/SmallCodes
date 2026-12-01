//! Demo: the happy path, then two rejected transitions that hand the order back.

use typestate_state_machine::{Order, TransitionError};

fn main() {
    // The happy path: each step consumes the order and returns the next state.
    let shipped = Order::new(7)
        .add_item("coffee", 350)
        .add_item("mug", 1_200)
        .submit()
        .expect("the order has items")
        .pay(1_550)
        .expect("the payment covers the total")
        .ship();
    println!(
        "shipped: id {} total {} items {}",
        shipped.id,
        shipped.total,
        shipped.items.len()
    );
    println!("state: {:?}", shipped.state_name());

    // A rejected transition gives the order back, so nothing is lost.
    let (order, error) = Order::new(8)
        .submit()
        .expect_err("an empty order cannot be submitted");
    println!("\nrejected: {error:?}");
    let submitted = order
        .add_item("late item", 999)
        .submit()
        .expect("now it can be submitted");
    let (submitted, error) = submitted.pay(500).expect_err("500 does not cover 999");
    println!("rejected: {error:?}");
    let paid = submitted.pay(999).expect("now it does");
    println!(
        "recovered: state {:?}, total {}",
        paid.state_name(),
        paid.total
    );

    // `Order<Paid>` has no `cancel` method: uncommenting the next line would be a compile error, which is the point.
    // paid.cancel();

    // And the record is how the state crosses a database boundary.
    println!("\nrecord: {:?}", paid.to_record());
    match paid.to_record().state {
        typestate_state_machine::StateName::Draft => println!("a draft"),
        other => println!("not a draft: {:?}", other.as_str()),
    }
    println!(
        "\npaid orders can only be shipped, and {:?} is a valid transition error",
        TransitionError::EmptyOrder
    );
}
