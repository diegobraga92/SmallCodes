//! A typestate order: the state is a type parameter, so an illegal transition is a compile error.
//!
//! * **What typestate buys.** `Order<Draft>` has `submit`, `Order<Submitted>` has `pay` and `cancel`, `Order<Paid>`
//!   has `ship` — and `Order<Paid>` has **no** `cancel`, so "cancel a paid order" is not a runtime check that might be
//!   missing, it is a program that does not compile. The state is not a field somebody can set; it is the type of the
//!   value, consumed at each transition (`self`, not `&mut self`).
//! * **What typestate costs, and the two honest mitigations.** (1) A failed transition consumes the value, so the
//!   fallible ones hand the order back: `pay(self, ..) -> Result<Order<Paid>, (Self, TransitionError)>`. Without that,
//!   a rejected payment would destroy the order the caller wanted to retry. (2) Persistence cannot store a type
//!   parameter, so `to_record`/`from_record` project the state into `StateName` — and *that* boundary is where the
//!   compile-time guarantee stops, which the docs state instead of hiding.
//! * **The state markers are unconstructible.** `Draft`, `Submitted`, … each hold a private `()`, so no caller can
//!   forge an `Order<Paid>` out of thin air. That one field is what makes the whole trick sound.
//! * **Validation still matters at runtime.** The type says *which* transitions are possible, not whether the data
//!   allows them: an empty draft cannot be submitted and an underpaid invoice cannot be paid. Those are `Result`s
//!   that hand the order back, and they are tested — typestate replaces `if state == Paid { panic!(..) }`, not
//!   validation.
//! * **`PhantomData<S>` makes the state free.** `Order<S>` carries no extra bytes for its state; the parameter exists
//!   only in the type system. A `PhantomData` field (rather than a type alias) is required because `S` otherwise
//!   appears in no field, and the compiler would reject the unused parameter.

use std::marker::PhantomData;

/// The states, as types. The private field keeps callers from constructing them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Draft(());
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Submitted(());
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paid(());
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shipped(());
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cancelled(());

/// The states, as values — for persistence, logging and the dynamic path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateName {
    Draft,
    Submitted,
    Paid,
    Shipped,
    Cancelled,
}

impl StateName {
    pub fn as_str(self) -> &'static str {
        match self {
            StateName::Draft => "draft",
            StateName::Submitted => "submitted",
            StateName::Paid => "paid",
            StateName::Shipped => "shipped",
            StateName::Cancelled => "cancelled",
        }
    }

    /// The inverse of `as_str`, for a record read back from storage.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "draft" => Some(StateName::Draft),
            "submitted" => Some(StateName::Submitted),
            "paid" => Some(StateName::Paid),
            "shipped" => Some(StateName::Shipped),
            "cancelled" => Some(StateName::Cancelled),
            _ => None,
        }
    }
}

/// Why a transition was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionError {
    /// The order has no items, so there is nothing to submit.
    EmptyOrder,
    /// The payment did not cover the total.
    Underpaid { total: u64, paid: u64 },
    /// A stored record names a state this version does not know.
    UnknownState(String),
}

/// A line item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub price: u64,
}

/// A stored order: the state as data, because a database column cannot hold a type parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderRecord {
    pub id: u64,
    pub state: StateName,
    pub items: Vec<Item>,
    pub total: u64,
}

/// The order, parameterised by its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order<S> {
    pub id: u64,
    pub items: Vec<Item>,
    pub total: u64,
    /// Free at runtime; the whole state machine lives in the type.
    state: PhantomData<S>,
}

/// Implemented by each marker so a concrete state can be read back as a value.
pub trait StateMarker {
    const NAME: StateName;
}

impl StateMarker for Draft {
    const NAME: StateName = StateName::Draft;
}
impl StateMarker for Submitted {
    const NAME: StateName = StateName::Submitted;
}
impl StateMarker for Paid {
    const NAME: StateName = StateName::Paid;
}
impl StateMarker for Shipped {
    const NAME: StateName = StateName::Shipped;
}
impl StateMarker for Cancelled {
    const NAME: StateName = StateName::Cancelled;
}

impl<S: StateMarker> Order<S> {
    pub fn state_name(&self) -> StateName {
        S::NAME
    }

    /// Projects the order into a row that can be stored.
    pub fn to_record(&self) -> OrderRecord {
        OrderRecord {
            id: self.id,
            state: self.state_name(),
            items: self.items.clone(),
            total: self.total,
        }
    }
}

impl Order<Draft> {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            items: Vec::new(),
            total: 0,
            state: PhantomData,
        }
    }

    pub fn add_item(mut self, name: &str, price: u64) -> Self {
        self.items.push(Item {
            name: name.to_owned(),
            price,
        });
        self.total += price;
        self
    }

    /// A draft with no items cannot be submitted; the order comes back so the caller can add one.
    pub fn submit(self) -> Result<Order<Submitted>, (Self, TransitionError)> {
        if self.items.is_empty() {
            return Err((self, TransitionError::EmptyOrder));
        }
        Ok(Order {
            id: self.id,
            items: self.items,
            total: self.total,
            state: PhantomData,
        })
    }
}

impl Order<Submitted> {
    /// Pays the order. On failure the order is handed back — a transition that consumes the value must not also
    /// consume the caller's options.
    pub fn pay(self, amount: u64) -> Result<Order<Paid>, (Self, TransitionError)> {
        let total = self.total;
        if amount < total {
            return Err((
                self,
                TransitionError::Underpaid {
                    total,
                    paid: amount,
                },
            ));
        }
        Ok(Order {
            id: self.id,
            items: self.items,
            total: self.total,
            state: PhantomData,
        })
    }

    pub fn cancel(self) -> Order<Cancelled> {
        Order {
            id: self.id,
            items: self.items,
            total: self.total,
            state: PhantomData,
        }
    }
}

impl Order<Paid> {
    /// There is no `cancel` on this type: a paid order cannot be cancelled, and the compiler enforces it.
    pub fn ship(self) -> Order<Shipped> {
        Order {
            id: self.id,
            items: self.items,
            total: self.total,
            state: PhantomData,
        }
    }
}

/// Rebuilds a stored row. The state becomes a type again — but only through this function, which is why the record
/// boundary is the place to add a version check (item 054's problem) or a signature.
pub fn from_record(record: OrderRecord) -> Result<Order<Draft>, TransitionError> {
    // A shipped or cancelled order cannot be re-entered as a draft without losing history, so the only honest
    // return here is a draft for a draft, and an error otherwise. Real systems keep a state-history table instead.
    match record.state {
        StateName::Draft => Ok(Order {
            id: record.id,
            items: record.items,
            total: record.total,
            state: PhantomData,
        }),
        other => Err(TransitionError::UnknownState(other.as_str().to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> Order<Draft> {
        Order::new(7).add_item("coffee", 350).add_item("mug", 1_200)
    }

    #[test]
    fn the_happy_path_walks_every_state() {
        let order = draft();
        assert_eq!(order.total, 1_550, "the total is the sum of the items");
        assert_eq!(order.state_name(), StateName::Draft);

        let submitted = order.submit().expect("two items");
        assert_eq!(submitted.state_name(), StateName::Submitted);

        let paid = submitted.pay(1_550).expect("exact payment");
        assert_eq!(paid.state_name(), StateName::Paid);

        let shipped = paid.ship();
        assert_eq!(shipped.state_name(), StateName::Shipped);
        assert_eq!(shipped.id, 7, "the data survives every transition");
        assert_eq!(shipped.items.len(), 2);
        assert_eq!(shipped.total, 1_550);
    }

    #[test]
    fn an_empty_draft_cannot_be_submitted_and_comes_back() {
        let (order, error) = Order::new(1).submit().expect_err("nothing to submit");
        assert_eq!(error, TransitionError::EmptyOrder);
        // The order was handed back: the caller can add an item and try again.
        let submitted = order
            .add_item("late", 100)
            .submit()
            .expect("now it has an item");
        assert_eq!(submitted.total, 100);
    }

    #[test]
    fn an_underpayment_is_refused_and_the_order_comes_back() {
        let submitted = draft().submit().expect("two items");
        let (submitted, error) = submitted.pay(1_000).expect_err("100 short");
        assert_eq!(
            error,
            TransitionError::Underpaid {
                total: 1_550,
                paid: 1_000
            }
        );

        // Retrying with the right amount works, because the value came back.
        let paid = submitted.pay(1_550).expect("now it covers the total");
        assert_eq!(paid.state_name(), StateName::Paid);
    }

    #[test]
    fn cancelling_is_possible_before_payment_and_keeps_the_data() {
        let cancelled = draft().submit().expect("two items").cancel();
        assert_eq!(cancelled.state_name(), StateName::Cancelled);
        assert_eq!(cancelled.total, 1_550);
    }

    #[test]
    fn a_record_round_trips_a_draft() {
        let record = draft().to_record();
        assert_eq!(record.state, StateName::Draft);
        assert_eq!(record.total, 1_550);

        let restored = from_record(record).expect("drafts can be restored");
        assert_eq!(restored, draft());
    }

    #[test]
    fn a_non_draft_record_is_not_silently_downgraded() {
        let record = OrderRecord {
            id: 9,
            state: StateName::Shipped,
            items: vec![Item {
                name: String::from("book"),
                price: 500,
            }],
            total: 500,
        };
        let error = from_record(record).expect_err("a shipped order is not a draft");
        assert_eq!(
            error,
            TransitionError::UnknownState(String::from("shipped"))
        );
    }

    #[test]
    fn state_names_round_trip_through_strings() {
        for state in [
            StateName::Draft,
            StateName::Submitted,
            StateName::Paid,
            StateName::Shipped,
            StateName::Cancelled,
        ] {
            assert_eq!(StateName::parse(state.as_str()), Some(state));
        }
        assert_eq!(
            StateName::parse("refunded"),
            None,
            "an unknown state is None, not a panic"
        );
    }

    #[test]
    fn the_states_carry_no_runtime_payload() {
        // `PhantomData` is zero-sized, so the typestate costs nothing beyond the data it already had.
        assert_eq!(
            std::mem::size_of::<Order<Draft>>(),
            std::mem::size_of::<Order<Shipped>>()
        );
        assert_eq!(std::mem::size_of::<PhantomData<Draft>>(), 0);
    }
}
