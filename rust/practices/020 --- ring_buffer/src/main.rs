//! Demo: a three-slot ring taking five pushes, so the overwrite is visible.

use ring_buffer::RingBuffer;

fn main() {
    let mut ring = RingBuffer::new(3);
    println!(
        "capacity {} starting empty={}",
        ring.capacity(),
        ring.is_empty()
    );

    for value in 1..=5 {
        let displaced = ring.push(value);
        let contents: Vec<i32> = ring.iter().copied().collect();
        println!("push {value} -> displaced {displaced:?}, contents {contents:?}");
    }

    println!("front={:?} back={:?}", ring.front(), ring.back());
    println!(
        "pop {:?}, pop {:?}, len {}",
        ring.pop_front(),
        ring.pop_front(),
        ring.len()
    );
    ring.extend([6, 7, 8]);
    println!(
        "after extend: {:?}",
        ring.iter().copied().collect::<Vec<_>>()
    );
}
