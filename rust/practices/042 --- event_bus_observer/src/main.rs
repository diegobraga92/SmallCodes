//! Demo: an order bus where one observer dies on the way, and one removes itself.

use std::sync::Arc;

use event_bus_observer::{EventBus, EventHandler};

#[derive(Debug, Clone, Copy)]
struct Order {
    id: u32,
}

fn main() {
    let bus: EventBus<Order> = EventBus::new();

    let audit: Arc<dyn EventHandler<Order>> = Arc::new(|order: &Order| {
        println!("  audit      sees order {}", order.id);
    });
    bus.subscribe(Arc::clone(&audit));

    // A short-lived observer: it is dropped at the end of the block, without any unsubscribe call.
    {
        let alert: Arc<dyn EventHandler<Order>> = Arc::new(|order: &Order| {
            println!("  alert      paged for order {}", order.id);
        });
        bus.subscribe(Arc::clone(&alert));
        println!(
            "two observers, publish -> {} delivery",
            bus.publish(&Order { id: 1 })
        );
    }

    println!("\nafter the alert observer went out of scope:");
    println!("live subscribers: {}", bus.subscriber_count());
    bus.publish(&Order { id: 2 });

    println!("\nstats: {:?}", bus.stats());
}
