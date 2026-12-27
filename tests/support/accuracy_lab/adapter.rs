//! The engine adapter: runs veylog's own masking and Drain on a list of messages, following the
//! rules of the store (`src/depo.rs`) when a log is read to its end:
//!
//! 1. each message is masked (`mask::mask_semantic`, with what the settings detect); the same
//!    masked text gets the same message ID, in order of first appearance (`Depo::maskeli_no`);
//! 2. every occurrence is clustered in order with that ID (`Clusterer::add`; the clusterer's
//!    per-ID cache is part of the engine and is used as the store uses it);
//! 3. if Drain found a variable position (`needs_second_pass`), every occurrence is clustered
//!    again from the start, in the same order, by a fresh clusterer that knows the learned
//!    positions (`second_pass`; `Depo::ikinci_tur` / `bolerek_kur`). There is no third pass.
//!
//! The final cluster of an occurrence is the one of the last pass; the final pattern of a cluster
//! is its text after every occurrence of that pass has been added.
//!
//! The adapter takes messages only: labels, expected templates, cases, splits and families
//! cannot reach the engine through it. Every call starts from a new clusterer.
//!
//! This file is compiled by the lab (`tests/accuracy_lab.rs`) and by the production parity tests
//! inside the binary (`src/accuracy_parity.rs`), both of which provide `crate::mask` and
//! `crate::drain`.

use std::collections::HashMap;
use std::rc::Rc;

use crate::drain::{Clusterer, Settings};
use crate::mask::mask_semantic;

/// The result of clustering one ordered list of messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineRun {
    /// Final cluster of each input position.
    pub assignment: Vec<usize>,
    /// Cluster of each input position in the first pass (equal to `assignment` when there was
    /// no second pass).
    pub first_pass_assignment: Vec<usize>,
    /// Final pattern of each cluster, by cluster index.
    pub patterns: Vec<String>,
    /// Final pattern of each cluster as the report shows it (`Cluster::shown`).
    pub shown: Vec<String>,
    /// Number of clusters after the first pass.
    pub first_pass_clusters: usize,
    /// Masked message ID of each input position.
    pub masked_ids: Vec<usize>,
    /// Masked texts by ID.
    pub masked_texts: Vec<String>,
    pub second_pass: bool,
}

/// Masks and clusters `messages` in the given order with `settings`.
pub fn run(messages: &[&str], settings: &Settings) -> EngineRun {
    let mut ids_by_text: HashMap<Rc<str>, usize> = HashMap::new();
    let mut texts: Vec<Rc<str>> = Vec::new();
    let masked_ids: Vec<usize> = messages
        .iter()
        .map(|message| {
            let masked = mask_semantic(message, settings.detect());
            if let Some(&id) = ids_by_text.get(masked.as_ref()) {
                return id;
            }
            let text: Rc<str> = Rc::from(masked.as_ref());
            texts.push(Rc::clone(&text));
            ids_by_text.insert(text, texts.len() - 1);
            texts.len() - 1
        })
        .collect();
    let pass = |clusterer: &mut Clusterer| -> Vec<usize> {
        masked_ids
            .iter()
            .map(|&id| clusterer.add(id, &texts[id]))
            .collect()
    };
    let mut clusterer = Clusterer::new(settings.clone());
    let first_pass_assignment = pass(&mut clusterer);
    let first_pass_clusters = clusterer.clusters().len();
    let second_pass = clusterer.needs_second_pass();
    let assignment = if second_pass {
        clusterer = clusterer.second_pass();
        pass(&mut clusterer)
    } else {
        first_pass_assignment.clone()
    };
    EngineRun {
        assignment,
        first_pass_assignment,
        patterns: clusterer.clusters().iter().map(|c| c.text()).collect(),
        shown: clusterer.clusters().iter().map(|c| c.shown()).collect(),
        first_pass_clusters,
        masked_ids,
        masked_texts: texts.iter().map(|t| t.to_string()).collect(),
        second_pass,
    }
}
