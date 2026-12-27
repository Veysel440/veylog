//! The Accuracy Lab: a deterministic, test-only harness that measures how well masking and Drain
//! group log messages, on versioned labeled datasets and in several input orders.
//!
//! - `sha256`: digest for the manifest and the order fingerprints;
//! - `dataset`: loading and fail-closed validation of the datasets;
//! - `metrics`: the scorer (contingency table, pairwise and group metrics);
//! - `loghub`: GA, FGA, PA and FTA on the public Loghub data, which is not in the repository;
//! - `ordering`: the experiment orders;
//! - `adapter`: runs veylog's own masking and Drain as the store does;
//! - `runner`: one experiment and the summary over orders;
//! - `report`: the versioned JSON and Markdown report;
//! - `comparison`: comparing a report with the reviewed baseline;
//! - `gate`: validation of the baseline and the current payload, coverage, and the statuses;
//! - `provenance`: what every baseline records about its measurement and its review;
//! - `json_keys`: rejecting duplicate keys in JSON objects (serde_json keeps the last one).
//!
//! Nothing here is part of the binary; see `docs/accuracy-lab.md`.

pub mod adapter;
pub mod comparison;
pub mod dataset;
pub mod gate;
pub mod json_keys;
pub mod loghub;
pub mod metrics;
pub mod ordering;
pub mod provenance;
pub mod report;
pub mod runner;
pub mod sha256;
