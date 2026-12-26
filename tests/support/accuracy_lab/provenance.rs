//! What every tracked baseline of the lab records about itself, whatever its payload holds
//! (Faz 01.1, H09): where it was measured, the digest of the payload and the review.
//!
//! One set of rules for all baselines: `gate` uses it for the clustering datasets, the
//! source-format profile (`src/accuracy_source_formats.rs`, which compiles this file too) for its
//! fixture. What the payload must contain is checked by each of them.

use std::process::Command;

use serde_json::{Value, json};

use super::sha256::sha256_hex;
use crate::drain::Settings;

/// The keys every baseline document has.
const BASELINE_KEYS: [&str; 5] = ["environment", "note", "payload", "payload_sha256", "review"];
/// The key a person adds when accepting a baseline (H09); required for `REVIEWED`.
const REVIEW_RECORD: &str = "review_record";
/// The fields of a review record, all non-empty strings.
const REVIEW_RECORD_FIELDS: [&str; 3] = ["reviewed_by", "reviewed_on", "decision_record"];

/// The review values a person may set; nothing else is accepted.
pub const REVIEW_VALUES: [&str; 2] = ["REVIEW_PENDING", "REVIEWED"];

/// Compact JSON of the payload: the bytes the digest and the determinism check use.
pub fn canonical(payload: &Value) -> String {
    serde_json::to_string(payload).expect("JSON values serialize")
}

/// The engine settings in a payload. `semantic_codes` and `structured_context` are written only
/// when they are on, so the payload of the default engine is the same as before the settings
/// existed.
pub fn settings_json(settings: &Settings) -> Value {
    let mut value = json!({
        "prefix_depth": settings.prefix_depth,
        "similarity_threshold": settings.similarity_threshold,
        "max_children": settings.max_children,
        "flexible_threshold": settings.flexible_threshold,
    });
    if settings.semantic_codes {
        value["semantic_codes"] = json!(true);
    }
    if settings.structured_context {
        value["structured_context"] = json!(true);
    }
    value
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Where and with what the report was made. Not deterministic, not in the payload.
pub fn environment(profile: &str) -> Value {
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| "rustc".to_owned());
    json!({
        "commit": command_output("git", &["rev-parse", "HEAD"]),
        "dirty": command_output("git", &["status", "--porcelain"]).map(|s| !s.is_empty()),
        "rustc": command_output(&rustc, &["-V"]),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "debug_assertions": cfg!(debug_assertions),
        "profile": profile,
    })
}

/// The document of a baseline candidate: pending, measured here and now. Says so when the
/// working tree is not clean, because such a candidate can never be accepted.
pub fn candidate(payload: &Value, profile: &str) -> Value {
    let environment = environment(profile);
    if environment["dirty"] != Value::Bool(false) {
        println!(
            "WARNING: measured on a working tree with uncommitted changes (or unknown); such a \
             candidate can never be accepted as REVIEWED"
        );
    }
    json!({
        "review": "REVIEW_PENDING",
        "note": "Measured on the commit in `environment`; not approved until a person reviews it.",
        "payload_sha256": sha256_hex(canonical(payload).as_bytes()),
        "environment": environment,
        "payload": payload,
    })
}

/// Validates a baseline document apart from its payload's contents: exact keys, review value,
/// provenance and digest. Returns the errors, none when it is valid.
pub fn validate(document: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    let Some(object) = document.as_object() else {
        return vec!["baseline: not a JSON object".to_owned()];
    };
    for key in BASELINE_KEYS {
        if !object.contains_key(key) {
            errors.push(format!("baseline: missing {key}"));
        }
    }
    for key in object.keys() {
        if !BASELINE_KEYS.contains(&key.as_str()) && key != REVIEW_RECORD {
            errors.push(format!("baseline: unknown key {key}"));
        }
    }
    let review = document["review"].as_str().unwrap_or("");
    if !REVIEW_VALUES.contains(&review) {
        errors.push(format!("baseline: unknown review {:?}", document["review"]));
    }
    // Provenance (H09): an accepted baseline was measured on a clean, known commit and says who
    // accepted it, when, and where the decision is written. A pending one may carry the history
    // of how it was made (the v1 baseline was measured on a dirty tree) and is kept as evidence.
    let environment = &document["environment"];
    if review == "REVIEWED" {
        if !full_commit(environment) {
            errors.push("baseline: a REVIEWED baseline needs the full commit hash".to_owned());
        }
        if environment["dirty"] != Value::Bool(false) {
            errors.push(
                "baseline: a REVIEWED baseline must be measured on a clean working tree".to_owned(),
            );
        }
        for field in REVIEW_RECORD_FIELDS {
            if document[REVIEW_RECORD][field]
                .as_str()
                .is_none_or(|s| s.trim().is_empty())
            {
                errors.push(format!(
                    "baseline: a REVIEWED baseline needs {REVIEW_RECORD}.{field}"
                ));
            }
        }
    } else if object.contains_key(REVIEW_RECORD) {
        errors.push(format!(
            "baseline: {REVIEW_RECORD} on a baseline that is not REVIEWED"
        ));
    }
    let digest = sha256_hex(canonical(&document["payload"]).as_bytes());
    if document["payload_sha256"].as_str() != Some(digest.as_str()) {
        errors.push("baseline: payload_sha256 does not match the payload".to_owned());
    }
    errors
}

/// Whether an environment names its commit by the full hash.
pub fn full_commit(environment: &Value) -> bool {
    environment["commit"]
        .as_str()
        .is_some_and(|c| c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit()))
}
