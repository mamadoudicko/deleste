//! Deleste's core: what AI tools store on disk and what is safe to remove.
//!
//! This crate does no I/O. Everything it learns about the machine comes
//! through the traits in [`ports`]; the `adapters` crate supplies the real ones.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

pub mod agents;
pub mod domain;
pub mod execute;
pub mod parse;
pub mod ports;
pub mod rules;
pub mod scan;
pub mod watch;

#[cfg(test)]
mod fake;

/// Sizes in decimal units, the way Finder shows them.
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1_000.0;
    let b = bytes as f64;
    if b >= 100.0 * KB * KB * KB {
        return format!("{:.0} GB", b / (KB * KB * KB));
    }
    if b >= KB * KB * KB {
        return format!("{:.1} GB", b / (KB * KB * KB));
    }
    if b >= KB * KB {
        return format!("{:.0} MB", b / (KB * KB));
    }
    if b >= KB {
        return format!("{:.0} KB", b / KB);
    }
    format!("{bytes} bytes")
}

#[cfg(test)]
mod tests {
    use super::format_bytes;

    #[test]
    fn formats_like_finder() {
        assert_eq!(format_bytes(0), "0 bytes");
        assert_eq!(format_bytes(1_500), "2 KB");
        assert_eq!(format_bytes(113_000_000), "113 MB");
        assert_eq!(format_bytes(5_900_000_000), "5.9 GB");
        assert_eq!(format_bytes(237_000_000_000), "237 GB");
    }
}
