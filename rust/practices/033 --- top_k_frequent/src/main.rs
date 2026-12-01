//! Demo: the same input through both implementations, with the counts printed.

use top_k_frequent::{top_k_frequent, top_k_frequent_by_sort};

fn main() {
    let values = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8, 9, 7, 9];

    println!("input: {values:?}");
    for k in [1, 3, 5] {
        let best = top_k_frequent(&values, k);
        println!("top {k}: {best:?}");
    }

    let heap = top_k_frequent(&values, 4);
    let sorted = top_k_frequent_by_sort(&values, 4);
    println!("\nbounded heap: {heap:?}");
    println!("full sort   : {sorted:?}");
    println!("they agree  : {}", heap == sorted);
}
