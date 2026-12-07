use text_parsing::{extract_emails, split_on_any, Csv};

#[test]
fn csv_borrows_fields() {
    let text = "name, age\nAda, 36\nGrace, 85\n";
    let csv = Csv::parse(text);
    assert_eq!(csv.header(), &["name", "age"]);
    assert_eq!(csv.row_count(), 2);
    assert_eq!(csv.column("age"), Some(vec!["36", "85"]));
    assert_eq!(csv.column("missing"), None);
}

#[test]
fn csv_ignores_blank_lines() {
    let csv = Csv::parse("a,b\n\n1,2\n\n");
    assert_eq!(csv.header(), &["a", "b"]);
    assert_eq!(csv.row_count(), 1);
}

#[test]
fn extracts_emails() {
    let text = "ping ada@example.com and grace.hopper@navy.mil, not @home";
    assert_eq!(
        extract_emails(text),
        ["ada@example.com", "grace.hopper@navy.mil"]
    );
}

#[test]
fn splits_on_many_delimiters() {
    assert_eq!(split_on_any("a, b;c ; ;d", &[',', ';']), ["a", "b", "c", "d"]);
}
