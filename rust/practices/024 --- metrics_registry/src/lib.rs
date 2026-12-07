//! The three metric shapes most services need: monotonic counters, point-in-time
//! gauges, and histograms you can reduce to summary statistics.

use std::collections::HashMap;

/// Summary statistics for a histogram.
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub count: usize,
    pub mean: f64,
    pub min: f64,
    pub max: f64,
}

/// A registry of counters, gauges and histograms keyed by name.
#[derive(Default)]
pub struct Metrics {
    counters: HashMap<String, u64>,
    gauges: HashMap<String, f64>,
    histograms: HashMap<String, Vec<f64>>,
}

impl Metrics {
    pub fn new() -> Self {
        Self::default()
    }

    /// Increase a counter by `by` (creating it at zero if new).
    pub fn incr(&mut self, name: &str, by: u64) {
        *self.counters.entry(name.to_string()).or_insert(0) += by;
    }

    pub fn counter(&self, name: &str) -> u64 {
        self.counters.get(name).copied().unwrap_or(0)
    }

    /// Set a gauge to an absolute value.
    pub fn set_gauge(&mut self, name: &str, value: f64) {
        self.gauges.insert(name.to_string(), value);
    }

    pub fn gauge(&self, name: &str) -> Option<f64> {
        self.gauges.get(name).copied()
    }

    /// Record one observation in a histogram.
    pub fn observe(&mut self, name: &str, value: f64) {
        self.histograms.entry(name.to_string()).or_default().push(value);
    }

    /// Reduce a histogram to [`Stats`], or `None` if it has no observations.
    pub fn histogram(&self, name: &str) -> Option<Stats> {
        let samples = self.histograms.get(name)?;
        if samples.is_empty() {
            return None;
        }
        let count = samples.len();
        let sum: f64 = samples.iter().sum();
        let min = samples.iter().copied().fold(f64::INFINITY, f64::min);
        let max = samples.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        Some(Stats {
            count,
            mean: sum / count as f64,
            min,
            max,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counters_accumulate() {
        let mut metrics = Metrics::new();
        metrics.incr("requests", 1);
        metrics.incr("requests", 4);
        assert_eq!(metrics.counter("requests"), 5);
        assert_eq!(metrics.counter("unknown"), 0);
    }

    #[test]
    fn gauges_take_last_value() {
        let mut metrics = Metrics::new();
        metrics.set_gauge("temperature", 20.5);
        metrics.set_gauge("temperature", 21.0);
        assert_eq!(metrics.gauge("temperature"), Some(21.0));
        assert_eq!(metrics.gauge("missing"), None);
    }

    #[test]
    fn histograms_summarise() {
        let mut metrics = Metrics::new();
        for v in [10.0, 20.0, 30.0, 40.0] {
            metrics.observe("latency", v);
        }
        let stats = metrics.histogram("latency").unwrap();
        assert_eq!(stats.count, 4);
        assert_eq!(stats.mean, 25.0);
        assert_eq!(stats.min, 10.0);
        assert_eq!(stats.max, 40.0);
        assert_eq!(metrics.histogram("empty"), None);
    }
}
