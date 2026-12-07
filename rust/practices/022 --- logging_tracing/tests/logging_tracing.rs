use std::sync::Arc;
use std::thread;

use logging_tracing::{Level, Logger};

#[test]
fn filters_below_threshold() {
    let logger = Logger::new(Level::Warn);
    logger.log(Level::Debug, "debug");
    logger.log(Level::Info, "info");
    logger.log(Level::Warn, "warn");
    logger.log(Level::Error, "error");
    assert_eq!(logger.records(), ["WARN warn", "ERROR error"]);
}

#[test]
fn span_records_entry_and_exit() {
    let logger = Arc::new(Logger::new(Level::Info));
    {
        let _span = logger.span("request");
        logger.log(Level::Info, "inside");
    }
    assert_eq!(
        logger.records(),
        ["INFO span request", "INFO inside", "INFO end request"]
    );
}

#[test]
fn logs_safely_from_many_threads() {
    let logger = Arc::new(Logger::new(Level::Info));
    let handles: Vec<_> = (0..4)
        .map(|t| {
            let logger = Arc::clone(&logger);
            thread::spawn(move || {
                for i in 0..25 {
                    logger.log(Level::Info, &format!("t{t}-{i}"));
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    assert_eq!(logger.records().len(), 100);
}
