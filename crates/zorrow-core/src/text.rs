//! Text helpers shared across crates.

/// Normalize whitespace and clamp a string to `max_bytes` bytes without
/// panicking on multi-byte UTF-8 boundaries.
///
/// The result is never longer than `max_bytes + 3` (the ellipsis). Agents
/// depend on this helper for byte-budgeted observations; it must stay
/// allocation-lean and total (never panic on input).
pub fn clamp_text(input: &str, max_bytes: usize) -> String {
    let normalized = normalize_text(input);
    if normalized.len() <= max_bytes {
        return normalized;
    }
    let mut end = max_bytes.min(normalized.len());
    while end > 0 && !normalized.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + 3);
    out.push_str(&normalized[..end]);
    out.push('…');
    out
}

/// Collapse whitespace runs in place-ish (newlines included) without
/// truncating.
pub fn normalize_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut words = input.split_whitespace();
    if let Some(word) = words.next() {
        out.push_str(word);
        for word in words {
            out.push(' ');
            out.push_str(word);
        }
    }
    out
}

/// Truncate to at most `max_bytes` bytes (never longer than `max_bytes + 3`)
/// on a UTF-8 char boundary, appending an ellipsis when truncated.
///
/// Unlike [`clamp_text`], this preserves newlines — used for page text
/// extraction where paragraph breaks carry meaning.
pub fn truncate_bytes(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes.min(input.len());
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    let mut out = String::with_capacity(end + 3);
    out.push_str(&input[..end]);
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_collapses_whitespace() {
        assert_eq!(normalize_text("a\n  b\t c"), "a b c");
    }

    #[test]
    fn clamp_is_exact_when_short() {
        assert_eq!(clamp_text("short", 100), "short");
    }

    #[test]
    fn clamp_zero_yields_ellipsis_only() {
        let out = clamp_text("something", 0);
        assert_eq!(out, "…");
    }
}
