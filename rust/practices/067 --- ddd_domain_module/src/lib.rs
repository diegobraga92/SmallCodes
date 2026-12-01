//! An `Order` aggregate: value objects that cannot hold invalid values, an invariant enforced by the type's own
//! transitions, and domain events that record what happened.
//!
//! * **Value objects are newtypes with private fields and validating constructors.** `Quantity(0)` is not a number, it
//!   is a bug; making `Quantity` hold a `u32` in a private field and refusing `0` means the bug cannot be *constructed*,
//!   so no downstream function needs an `if quantity == 0` guard. This is item `048`'s newtype lesson applied to a
//!   domain instead of to an id.
//! * **The total is derived, never stored.** A stored `total` field and a `Vec<OrderLine>` are two facts that must
//!   agree; `total()` computes from the lines, so they cannot disagree. A cached derivation needs an invalidation rule
//!   — this aggregate eliminates the need for one.
//! * **The aggregate root owns every mutation.** `OrderLine`'s fields are private and it is only built by
//!   `Order::add_line`, which refuses a duplicate SKU, a non-`Draft` order, or an arithmetic overflow. Nothing outside
//!   the module can put the aggregate into a state its own methods would refuse.
//! * **Invariants hold at the transition, not in a `validate()` the caller might forget.** `submit` is the only door
//!   to `Status::Submitted`, and it refuses an empty order. There is no `set_status`, so no path skips the check: the
//!   illegal state is unreachable rather than merely discouraged.
//! * **Domain events are collected by the aggregate and drained by the caller.** `submit` pushes one `OrderPlaced`;
//!   `drain_events` hands them out once, so the persistence layer can write them to an outbox in the same transaction as
//!   the order. The aggregate stays pure — no logger, no broker, no `async` — which is what makes it testable in
//!   microseconds.

/// A value object: a positive quantity, in units. The constructor is the only way in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Quantity(u32);

impl Quantity {
    /// The largest line quantity the business allows; a bulk order needs a quote, not a bigger number.
    pub const MAX: u32 = 1_000;

    pub fn new(value: u32) -> Result<Self, OrderError> {
        if value == 0 || value > Self::MAX {
            return Err(OrderError::InvalidQuantity(value));
        }
        Ok(Self(value))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

/// A value object: money in cents, non-negative. `i64` because a ledger needs room for totals; the domain refuses the
/// negative half.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money(i64);

impl Money {
    pub const ZERO: Money = Money(0);

    pub fn from_cents(cents: i64) -> Result<Self, OrderError> {
        if cents < 0 {
            return Err(OrderError::NegativePrice(cents));
        }
        Ok(Self(cents))
    }

    pub fn cents(self) -> i64 {
        self.0
    }

    /// Checked on purpose: a total that wraps is worse than a total that fails, because it is silently wrong.
    pub fn checked_add(self, other: Money) -> Result<Money, OrderError> {
        self.0
            .checked_add(other.0)
            .map(Money)
            .ok_or(OrderError::TotalOverflow)
    }
}

/// A value object: a stock-keeping unit. Normalised on construction, so `"ab-12"` and `" AB-12 "` are one SKU.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sku(String);

impl Sku {
    pub fn new(raw: &str) -> Result<Self, OrderError> {
        let normalised = raw.trim().to_uppercase();
        let valid = !normalised.is_empty()
            && normalised.len() <= 16
            && normalised
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-');
        if !valid {
            return Err(OrderError::InvalidSku(raw.to_owned()));
        }
        Ok(Self(normalised))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An entity inside the aggregate: private fields, no `pub` constructor, so only `Order` can make one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderLine {
    sku: Sku,
    quantity: Quantity,
    unit_price: Money,
}

impl OrderLine {
    pub fn sku(&self) -> &Sku {
        &self.sku
    }

    pub fn quantity(&self) -> Quantity {
        self.quantity
    }

    pub fn unit_price(&self) -> Money {
        self.unit_price
    }

    pub fn subtotal(&self) -> Result<Money, OrderError> {
        let units = i64::from(self.quantity.get());
        let cents = self
            .unit_price
            .cents()
            .checked_mul(units)
            .ok_or(OrderError::TotalOverflow)?;
        Money::from_cents(cents)
    }
}

/// Where the aggregate is in its lifecycle. `Submitted` is reachable only through `submit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Draft,
    Submitted,
}

/// What happened, in the past tense. The aggregate's output for the outside world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderEvent {
    /// One line was added: enough for a projection to keep a running total without loading the aggregate.
    LineAdded {
        sku: Sku,
        quantity: Quantity,
        total: Money,
    },
    /// The order became immutable. `total` is captured, because a later price change in another aggregate must not
    /// rewrite history.
    OrderPlaced { total: Money, lines: usize },
}

/// Everything the aggregate can refuse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderError {
    InvalidQuantity(u32),
    NegativePrice(i64),
    InvalidSku(String),
    DuplicateLine(Sku),
    EmptyOrder,
    NotDraft,
    TotalOverflow,
}

/// The aggregate root. Private fields: the only ways in are the methods below.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    id: u64,
    lines: Vec<OrderLine>,
    status: Status,
    events: Vec<OrderEvent>,
}

impl Order {
    pub fn place(id: u64) -> Self {
        Self {
            id,
            lines: Vec::new(),
            status: Status::Draft,
            events: Vec::new(),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn lines(&self) -> &[OrderLine] {
        &self.lines
    }

    /// Adds a line, or refuses. The checks are ordered: status first (an immutable order should not do arithmetic),
    /// then the duplicate (a cheap comparison), then the overflow (which needs the subtotal).
    pub fn add_line(
        &mut self,
        sku: &str,
        quantity: Quantity,
        unit_price: Money,
    ) -> Result<(), OrderError> {
        if self.status != Status::Draft {
            return Err(OrderError::NotDraft);
        }
        let sku = Sku::new(sku)?;
        if self.lines.iter().any(|line| line.sku == sku) {
            return Err(OrderError::DuplicateLine(sku));
        }
        let line = OrderLine {
            sku,
            quantity,
            unit_price,
        };
        // Computed *before* the push, so a line that would overflow the total never enters the aggregate.
        let total = self.total()?.checked_add(line.subtotal()?)?;
        let added = OrderEvent::LineAdded {
            sku: line.sku.clone(),
            quantity,
            total,
        };
        self.lines.push(line);
        self.events.push(added);
        Ok(())
    }

    /// Derived, so it cannot drift from the lines.
    pub fn total(&self) -> Result<Money, OrderError> {
        self.lines
            .iter()
            .try_fold(Money::ZERO, |sum, line| sum.checked_add(line.subtotal()?))
    }

    /// The only transition out of `Draft`, and the only place the non-empty invariant is enforced.
    pub fn submit(&mut self) -> Result<(), OrderError> {
        if self.status != Status::Draft {
            return Err(OrderError::NotDraft);
        }
        if self.lines.is_empty() {
            return Err(OrderError::EmptyOrder);
        }
        let total = self.total()?;
        self.status = Status::Submitted;
        self.events.push(OrderEvent::OrderPlaced {
            total,
            lines: self.lines.len(),
        });
        Ok(())
    }

    /// Hands the events to the caller exactly once: the outbox write happens in the caller's transaction, so a retry
    /// after a failed commit does not lose them and a successful one does not duplicate them.
    pub fn drain_events(&mut self) -> Vec<OrderEvent> {
        std::mem::take(&mut self.events)
    }

    /// A read-only view for tests and projections that must not drain.
    pub fn peek_events(&self) -> &[OrderEvent] {
        &self.events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn money(cents: i64) -> Money {
        Money::from_cents(cents).expect("a non-negative amount")
    }

    fn quantity(units: u32) -> Quantity {
        Quantity::new(units).expect("a valid quantity")
    }

    #[test]
    fn a_quantity_cannot_be_zero_or_huge() {
        assert_eq!(Quantity::new(0), Err(OrderError::InvalidQuantity(0)));
        assert_eq!(
            Quantity::new(1_001),
            Err(OrderError::InvalidQuantity(1_001))
        );
        assert_eq!(quantity(1).get(), 1);
        assert_eq!(quantity(Quantity::MAX).get(), 1_000);
    }

    #[test]
    fn money_refuses_negative_cents() {
        assert_eq!(Money::from_cents(-1), Err(OrderError::NegativePrice(-1)));
        assert_eq!(money(0), Money::ZERO);
        assert_eq!(money(1_999).cents(), 1_999);
    }

    #[test]
    fn a_sku_is_normalised_so_two_spellings_are_one_sku() {
        assert_eq!(Sku::new("  ab-12 ").expect("valid").as_str(), "AB-12");
        assert_eq!(
            Sku::new("ab-12").expect("valid"),
            Sku::new("AB-12").expect("valid")
        );
        for bad in ["", "   ", "ab 12", "ab_12", "abcdefghijklmnopqr"] {
            assert!(Sku::new(bad).is_err(), "rejected: {bad:?}");
        }
    }

    #[test]
    fn the_total_is_derived_from_the_lines() {
        let mut order = Order::place(1);
        order
            .add_line("a-1", quantity(2), money(500))
            .expect("first line");
        assert_eq!(order.total().expect("no overflow").cents(), 1_000);
        order
            .add_line("b-2", quantity(3), money(250))
            .expect("second line");
        assert_eq!(order.total().expect("no overflow").cents(), 1_750);
        assert_eq!(order.lines().len(), 2);
        // Each line's subtotal is computed on demand too, so the two can never disagree.
        let sum: i64 = order
            .lines()
            .iter()
            .map(|line| line.subtotal().expect("no overflow").cents())
            .sum();
        assert_eq!(sum, order.total().expect("no overflow").cents());
    }

    #[test]
    fn a_duplicate_sku_is_refused() {
        let mut order = Order::place(1);
        order
            .add_line("a-1", quantity(1), money(100))
            .expect("first");
        let error = order
            .add_line(" A-1 ", quantity(1), money(100))
            .expect_err("same sku");
        assert_eq!(
            error,
            OrderError::DuplicateLine(Sku::new("a-1").expect("valid"))
        );
        assert_eq!(order.lines().len(), 1, "the refused line was not added");
    }

    #[test]
    fn an_order_cannot_be_submitted_empty() {
        let mut order = Order::place(1);
        assert_eq!(order.submit(), Err(OrderError::EmptyOrder));
        assert_eq!(
            order.status(),
            Status::Draft,
            "a refused transition changes nothing"
        );
        assert!(order.peek_events().is_empty(), "and emits nothing");
    }

    #[test]
    fn submit_emits_one_event_and_locks_the_order() {
        let mut order = Order::place(7);
        order
            .add_line("a-1", quantity(2), money(500))
            .expect("line");
        assert!(order.submit().is_ok());
        assert_eq!(order.status(), Status::Submitted);
        assert_eq!(
            order.peek_events().last(),
            Some(&OrderEvent::OrderPlaced {
                total: money(1_000),
                lines: 1
            })
        );
        // The aggregate is immutable now: the only mutator refuses before touching anything.
        assert_eq!(
            order.add_line("b-2", quantity(1), money(1)),
            Err(OrderError::NotDraft)
        );
        assert_eq!(
            order.submit(),
            Err(OrderError::NotDraft),
            "no double submit"
        );
        assert_eq!(order.lines().len(), 1);
    }

    #[test]
    fn events_are_drained_exactly_once() {
        let mut order = Order::place(3);
        order
            .add_line("a-1", quantity(1), money(100))
            .expect("line");
        order
            .add_line("b-2", quantity(1), money(200))
            .expect("line");
        order.submit().expect("non-empty");

        let drained = order.drain_events();
        assert_eq!(drained.len(), 3, "two LineAdded + one OrderPlaced");
        assert!(matches!(drained[0], OrderEvent::LineAdded { total, .. } if total.cents() == 100));
        assert!(matches!(drained[1], OrderEvent::LineAdded { total, .. } if total.cents() == 300));
        assert!(
            order.drain_events().is_empty(),
            "the outbox does not get duplicates"
        );
        // Draining does not disturb the aggregate's own state.
        assert_eq!(order.total().expect("no overflow").cents(), 300);
    }

    #[test]
    fn an_overflowing_line_is_refused_before_it_enters_the_aggregate() {
        let mut order = Order::place(9);
        let huge = money(i64::MAX);
        order
            .add_line("a-1", quantity(1), huge)
            .expect("one line fits");
        let error = order
            .add_line("b-2", quantity(2), huge)
            .expect_err("would overflow");
        assert_eq!(error, OrderError::TotalOverflow);
        assert_eq!(
            order.lines().len(),
            1,
            "the aggregate is unchanged, not half-written"
        );
        assert_eq!(order.total().expect("still valid").cents(), i64::MAX);
    }

    #[test]
    fn a_line_carries_its_own_values_not_the_aggregates() {
        let mut order = Order::place(11);
        order
            .add_line("a-1", quantity(2), money(500))
            .expect("line");
        let line = &order.lines()[0];
        assert_eq!(line.sku().as_str(), "A-1");
        assert_eq!(line.quantity().get(), 2);
        assert_eq!(line.unit_price().cents(), 500);
        assert_eq!(line.subtotal().expect("no overflow").cents(), 1_000);
    }
}
