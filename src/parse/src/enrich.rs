//! Local-only event enrichment from asset inventory, CIDR tags, allow/deny lists, and watchlists.

use logforge_core::{Asset, ParsedEventDraft, WatchlistEntry};
use serde_json::Value;
use std::net::IpAddr;

/// Applies asset metadata, CIDR tags, and watchlist hits onto `draft.fields`.
#[derive(Debug, Default, Clone)]
pub struct LocalEnricher {
    assets: Vec<Asset>,
    cidr_nets: Vec<(ipnet::IpNet, Vec<String>)>,
    watchlists: Vec<WatchlistEntry>,
}

impl LocalEnricher {
    pub fn new(
        assets: Vec<Asset>,
        cidr_tags: Vec<(String, Vec<String>)>,
        watchlists: Vec<WatchlistEntry>,
    ) -> Self {
        let mut cidr_nets = Vec::new();
        for (cidr_str, tags) in cidr_tags {
            if let Ok(net) = cidr_str.parse::<ipnet::IpNet>() {
                cidr_nets.push((net, tags));
            }
        }
        for asset in &assets {
            if let Some(cidr_or_ip) = &asset.ip_or_cidr {
                if let Ok(net) = cidr_or_ip.parse::<ipnet::IpNet>() {
                    cidr_nets.push((net, asset.tags.clone()));
                }
            }
        }
        Self {
            assets,
            cidr_nets,
            watchlists,
        }
    }

    pub fn enrich(&self, draft: &mut ParsedEventDraft) {
        if let Some(host) = &draft.host {
            if let Some(asset) = self
                .assets
                .iter()
                .find(|a| a.host.eq_ignore_ascii_case(host))
            {
                draft.fields.insert(
                    "asset_owner".to_string(),
                    Value::String(asset.owner.clone()),
                );
                draft
                    .fields
                    .insert("asset_role".to_string(), Value::String(asset.role.clone()));
                draft.fields.insert(
                    "asset_criticality".to_string(),
                    Value::String(asset.criticality.as_str().to_string()),
                );
            }
        }

        let mut matched_cidr_tags = Vec::new();
        for ip_str in [&draft.src_ip, &draft.dst_ip].into_iter().flatten() {
            if let Ok(ip) = ip_str.parse::<IpAddr>() {
                for (net, tags) in &self.cidr_nets {
                    if net.contains(&ip) {
                        for t in tags {
                            if !matched_cidr_tags.contains(t) {
                                matched_cidr_tags.push(t.clone());
                            }
                        }
                    }
                }
            }
        }
        if !matched_cidr_tags.is_empty() {
            draft.fields.insert(
                "network_tags".to_string(),
                Value::Array(matched_cidr_tags.into_iter().map(Value::String).collect()),
            );
        }

        let mut hits = Vec::new();
        for entry in &self.watchlists {
            let matched = draft.host.as_deref() == Some(entry.indicator.as_str())
                || draft.user.as_deref() == Some(entry.indicator.as_str())
                || draft.src_ip.as_deref() == Some(entry.indicator.as_str())
                || draft.dst_ip.as_deref() == Some(entry.indicator.as_str());
            if matched {
                hits.push(format!("{}:{}", entry.list_kind, entry.indicator));
            }
        }
        if !hits.is_empty() {
            draft.fields.insert(
                "watchlist_hits".to_string(),
                Value::Array(hits.into_iter().map(Value::String).collect()),
            );
        }
    }
}
