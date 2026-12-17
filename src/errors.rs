//! Errors printed to the terminal too. Imago's rule: an error Imago shows
//! (in a panel, beside the Viewer menu…) is also printed to the terminal it
//! was started from, if any, so it can be read, copied and searched there.
//!
//! Each distinct message is printed once a session: panels draw their errors
//! every frame, and the terminal should not scroll with them.

use std::collections::HashSet;
use std::sync::Mutex;

static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// `text`, an error from `from` (what shows it: "Viewer", an operator's
/// name…), printed to the terminal the first time it is seen.
pub fn report(from: &str, text: &str) {
    let line = if from.is_empty() {
        text.to_string()
    } else {
        format!("{from}: {text}")
    };
    let Ok(mut seen) = SEEN.lock() else { return };
    if seen.get_or_insert_with(HashSet::new).insert(line.clone()) {
        eprintln!("[Imago error] {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_error_is_kept_once() {
        report("Test", "one");
        report("Test", "one");
        let seen = SEEN.lock().unwrap();
        assert_eq!(
            seen.as_ref()
                .unwrap()
                .iter()
                .filter(|l| l.as_str() == "Test: one")
                .count(),
            1
        );
    }
}
