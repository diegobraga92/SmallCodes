//! Demo: a small tree with one broken file, scanned serially and in parallel.

use parallel_file_scanner::{Source, scan};

fn main() {
    let tree = vec![
        Source::new("limits.conf", "# resource limits\nnofile=1024\nnproc=256\n"),
        Source::new("net.conf", "somaxconn=4096\nrmem_max=not-a-number\n"),
        Source::new("broken.conf", "this line has no separator\nok=7\n"),
        Source::new("empty.conf", ""),
    ];

    for workers in [1, 4] {
        let report = scan(tree.clone(), workers);
        println!(
            "{workers} worker(s): {} files, {} bytes, {} records, {} errors",
            report.files,
            report.bytes,
            report.records.len(),
            report.errors.len()
        );
    }

    let report = scan(tree, 4);
    println!("\nrecords:");
    for record in &report.records {
        println!(
            "  {}:{} {} = {}",
            record.file, record.line, record.key, record.value
        );
    }
    println!("\nerrors:");
    for error in &report.errors {
        println!("  {}:{} {}", error.file, error.line, error.message);
    }
}
