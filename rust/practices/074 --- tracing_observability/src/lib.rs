//! Structured spans and events with a deterministic in-memory tracer.

#[derive(Debug, Default)]
pub struct Tracer {
    spans: Vec<String>,
    events: Vec<String>,
}

impl Tracer {
    pub fn enter(&mut self, span: &str, fields: &[(&str, &str)]) {
        let fields = fields
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(" ");
        self.spans.push(format!("{span} {fields}").trim().to_owned());
    }

    pub fn event(&mut self, level: &str, message: &str, fields: &[(&str, &str)]) {
        let fields = fields
            .iter()
            .map(|(key, value)| format!("{key}={value}"))
            .collect::<Vec<_>>()
            .join(" ");
        self.events.push(format!("{level} {message} {fields}").trim().to_owned());
    }

    pub fn spans(&self) -> &[String] {
        &self.spans
    }

    pub fn events(&self) -> &[String] {
        &self.events
    }
}

pub fn record_request(user: &str, status: u16) -> (Vec<String>, Vec<String>) {
    let mut tracer = Tracer::default();
    tracer.enter("request", &[("user", user)]);
    tracer.event("info", "started", &[("user", user)]);
    tracer.event("info", "finished", &[("status", &status.to_string())]);
    (tracer.spans().to_vec(), tracer.events().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_carry_structured_fields() {
        let (spans, events) = record_request("ada", 200);
        assert_eq!(spans, vec!["request user=ada"]);
        assert_eq!(events[0], "info started user=ada");
        assert_eq!(events[1], "info finished status=200");
    }

    #[test]
    fn empty_fields_do_not_leave_trailing_spaces() {
        let mut tracer = Tracer::default();
        tracer.enter("root", &[]);
        assert_eq!(tracer.spans(), &["root"]);
    }
}
