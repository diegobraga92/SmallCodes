use error_handling::*;

#[test]
fn newtype_rejects_bad_emails() {
    assert_eq!(Email::try_from("").unwrap_err(), EmailError::Empty);
    assert_eq!(Email::try_from("nope").unwrap_err(), EmailError::MissingAt);
    assert_eq!(Email::try_from("a@").unwrap_err(), EmailError::MissingDomain);
    assert_eq!(Email::try_from("a@b.com").unwrap().as_str(), "a@b.com");
}

#[test]
fn error_display_round_trips() {
    let err = Email::try_from("nope").unwrap_err();
    assert_eq!(err.to_string(), "email is missing '@'");
}

#[test]
fn recipients_compose_errors() {
    let good = parse_recipients("a@b.com; c@d.org", 5).unwrap();
    assert_eq!(good.len(), 2);
    let too_many = parse_recipients("a@b;c@d;e@f", 2).unwrap_err();
    assert!(matches!(too_many, AppError::TooMany(3)));
    assert!(matches!(
        parse_recipients("bogus", 5).unwrap_err(),
        AppError::Email(EmailError::MissingAt)
    ));
}

#[test]
fn typestate_gates_sending() {
    let email = Email::try_from("x@y.z").unwrap();
    let account = Account::new(email).verify("ok");
    assert_eq!(account.send("hi"), "to x@y.z: hi");
}
