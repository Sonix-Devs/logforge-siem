//! Log parsers, format auto-detection, timestamp normalization, secret redaction, and deduplication hashing.

pub mod detect_format;
pub mod enrich;
pub mod parsers;
pub mod redact;
pub mod timestamp;

pub use detect_format::{detect_format, FormatGuess};
pub use enrich::LocalEnricher;
pub use parsers::{compute_dedup_hash, parse_and_normalize, ParseContext};
pub use redact::{RedactPattern, Redactor};
pub use timestamp::normalize_timestamp;
