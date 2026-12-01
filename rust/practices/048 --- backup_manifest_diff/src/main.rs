//! Demo: two small manifests, one diff, and the escape hatch a real path needs.

use backup_manifest_diff::{Change, Entry, Manifest};

fn entry(path: &str, size: u64, hash: u64, mtime: i64) -> Entry {
    Entry {
        path: path.to_owned(),
        size,
        hash,
        mtime,
        mode: 0o644,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let before = Manifest::parse(&{
        let mut text = String::new();
        for item in [
            entry("docs/readme.md", 1200, 0xaaaa_0000_0000_0001, 100),
            entry("docs/old-name.md", 800, 0xbbbb_0000_0000_0002, 100),
            entry("gone.bin", 4096, 0xcccc_0000_0000_0003, 100),
            entry("with\ttab.txt", 10, 0, 100),
        ] {
            text.push_str(&format!(
                "{}\t{}\t{:016x}\t{}\t0{:o}\n",
                item.path.replace('\t', "%09"),
                item.size,
                item.hash,
                item.mtime,
                item.mode
            ));
        }
        text
    })?;
    let after = Manifest::parse(&{
        let mut text = String::new();
        for item in [
            entry("docs/readme.md", 1500, 0xaaaa_0000_0000_0009, 200),
            entry("docs/new-name.md", 800, 0xbbbb_0000_0000_0002, 100),
            entry("new.txt", 7, 0xdddd_0000_0000_0004, 200),
            entry("with\ttab.txt", 10, 0, 100),
        ] {
            text.push_str(&format!(
                "{}\t{}\t{:016x}\t{}\t0{:o}\n",
                item.path.replace('\t', "%09"),
                item.size,
                item.hash,
                item.mtime,
                item.mode
            ));
        }
        text
    })?;

    println!(
        "before: {} entries, after: {} entries",
        before.len(),
        after.len()
    );
    for change in before.diff(&after) {
        match change {
            Change::Added(entry) => println!("  added    {}", entry.path),
            Change::Removed(entry) => println!("  removed  {}", entry.path),
            Change::Modified {
                before,
                after,
                unknown,
            } => println!(
                "  modified {} ({} -> {} bytes{})",
                before.path,
                before.size,
                after.size,
                if unknown { ", hash not computed" } else { "" }
            ),
            Change::Moved { before, after } => {
                println!("  moved    {} -> {}", before.path, after.path)
            }
        }
    }

    println!(
        "\nround-trip: {:?}",
        Manifest::parse(&before.to_text())?.len()
    );
    Ok(())
}
