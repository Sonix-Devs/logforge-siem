use crate::{FacetCount, HistogramBucket};
use std::collections::HashMap;

pub const FACET_LIMIT: usize = 8;
pub const HISTOGRAM_LIMIT: usize = 288;

#[derive(Debug, Clone)]
pub struct SummaryRow {
    pub bucket: i64,
    pub host: String,
    pub user: String,
    pub severity: String,
    pub source: String,
    pub count: u64,
}

#[derive(Debug, Default)]
pub struct Summary {
    pub total: u64,
    pub histogram: Vec<HistogramBucket>,
    pub hosts: Vec<FacetCount>,
    pub users: Vec<FacetCount>,
    pub sources: Vec<FacetCount>,
    pub severities: Vec<FacetCount>,
    buckets: HashMap<i64, u64>,
    host_counts: HashMap<String, u64>,
    user_counts: HashMap<String, u64>,
    source_counts: HashMap<String, u64>,
    severity_counts: HashMap<String, u64>,
}

impl Summary {
    pub fn counted(total: u64) -> Self {
        Self {
            total,
            ..Self::default()
        }
    }

    pub fn add(&mut self, row: SummaryRow) {
        self.total += row.count;
        *self.buckets.entry(row.bucket).or_insert(0) += row.count;
        *self.host_counts.entry(row.host).or_insert(0) += row.count;
        *self.user_counts.entry(row.user).or_insert(0) += row.count;
        *self.source_counts.entry(row.source).or_insert(0) += row.count;
        *self.severity_counts.entry(row.severity).or_insert(0) += row.count;
    }

    pub fn finish(&mut self) {
        let mut buckets: Vec<(i64, u64)> = self.buckets.iter().map(|(k, v)| (*k, *v)).collect();
        buckets.sort_by_key(|(bucket, _)| *bucket);
        self.histogram = buckets
            .into_iter()
            .take(HISTOGRAM_LIMIT)
            .map(|(bucket, count)| HistogramBucket {
                bucket_epoch: bucket * 300,
                count,
            })
            .collect();
        self.hosts = top(&self.host_counts);
        self.users = top(&self.user_counts);
        self.sources = top(&self.source_counts);
        self.severities = top(&self.severity_counts);
    }
}

fn top(counts: &HashMap<String, u64>) -> Vec<FacetCount> {
    let mut pairs: Vec<(String, u64)> = counts.iter().map(|(k, v)| (k.clone(), *v)).collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    pairs
        .into_iter()
        .take(FACET_LIMIT)
        .map(|(value, count)| FacetCount { value, count })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(bucket: i64, host: &str, severity: &str, count: u64) -> SummaryRow {
        SummaryRow {
            bucket,
            host: host.to_string(),
            user: "u".to_string(),
            severity: severity.to_string(),
            source: "s".to_string(),
            count,
        }
    }

    #[test]
    fn totals_and_histogram_buckets_accumulate() {
        let mut summary = Summary::default();
        summary.add(row(1, "a", "medium", 3));
        summary.add(row(1, "a", "medium", 4));
        summary.add(row(2, "b", "high", 5));
        summary.finish();
        assert_eq!(summary.total, 12);
        assert_eq!(summary.histogram.len(), 2);
        assert_eq!(summary.histogram[0].bucket_epoch, 300);
        assert_eq!(summary.histogram[0].count, 7);
        assert_eq!(summary.histogram[1].count, 5);
    }

    #[test]
    fn facets_are_sorted_by_count_then_value() {
        let mut summary = Summary::default();
        summary.add(row(1, "beta", "medium", 2));
        summary.add(row(1, "alpha", "medium", 2));
        summary.add(row(1, "alpha", "medium", 1));
        summary.finish();
        assert_eq!(summary.hosts[0].value, "alpha");
        assert_eq!(summary.hosts[0].count, 3);
        assert_eq!(summary.hosts[1].value, "beta");
    }

    #[test]
    fn facets_stop_at_eight_values() {
        let mut summary = Summary::default();
        for index in 0..20 {
            summary.add(row(1, &format!("host{index:02}"), "low", 1));
        }
        summary.finish();
        assert_eq!(summary.hosts.len(), FACET_LIMIT);
    }

    #[test]
    fn histogram_stops_at_288_buckets() {
        let mut summary = Summary::default();
        for index in 0..400 {
            summary.add(row(index, "h", "low", 1));
        }
        summary.finish();
        assert_eq!(summary.histogram.len(), HISTOGRAM_LIMIT);
        assert_eq!(summary.histogram[0].bucket_epoch, 0);
    }

    #[test]
    fn severity_values_are_kept_as_stored() {
        let mut summary = Summary::default();
        summary.add(row(1, "h", "critical", 1));
        summary.add(row(1, "h", "informational", 1));
        summary.finish();
        let labels: Vec<&str> = summary
            .severities
            .iter()
            .map(|facet| facet.value.as_str())
            .collect();
        assert!(labels.contains(&"critical"));
        assert!(labels.contains(&"informational"));
    }
}
