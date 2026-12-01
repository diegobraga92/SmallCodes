//! Demo: key distribution before and after scaling out, plus the virtual-node effect.

use consistent_hashing_ring::Ring;

fn keys(count: usize) -> Vec<String> {
    (0..count).map(|index| format!("session:{index}")).collect()
}

fn print_distribution(label: &str, ring: &Ring, keys: &[String]) {
    let counts = ring.owner_counts(keys.iter().map(String::as_str));
    let max = counts.values().max().copied().unwrap_or(0);
    let min = counts.values().min().copied().unwrap_or(0);
    println!("{label:<28} {counts:?}  spread {min}..{max}");
}

fn main() {
    let all_keys = keys(1_000);

    println!("4 nodes, 64 virtual nodes each:");
    let mut ring = Ring::new(64);
    for node in ["cache-a", "cache-b", "cache-c", "cache-d"] {
        ring.add_node(node);
    }
    print_distribution("start", &ring, &all_keys);

    let before: Vec<String> = all_keys
        .iter()
        .filter_map(|key| ring.get(key).map(str::to_owned))
        .collect();
    ring.add_node("cache-e");
    let after: Vec<String> = all_keys
        .iter()
        .filter_map(|key| ring.get(key).map(str::to_owned))
        .collect();
    let moved = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    print_distribution("after adding cache-e", &ring, &all_keys);
    println!(
        "keys that changed owner: {moved} of {} ({:.1}%, expected ~20%)\n",
        all_keys.len(),
        100.0 * moved as f64 / all_keys.len() as f64
    );

    println!("the same four nodes with 1 virtual node each:");
    let mut flat = Ring::new(1);
    for node in ["cache-a", "cache-b", "cache-c", "cache-d"] {
        flat.add_node(node);
    }
    print_distribution("no virtual nodes", &flat, &all_keys);
}
