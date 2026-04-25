/// Normalize a company name for fuzzy matching.
///
/// 1. Lowercase
/// 2. Strip legal suffixes anchored at end-of-string (S.L., S.A.U., Inc., etc.)
/// 3. Collapse consecutive whitespace to single space
/// 4. Trim leading/trailing whitespace
pub fn normalize_name(s: &str) -> String {
    let lowered = s.to_lowercase();
    let stripped = strip_legal_suffix(&lowered);
    // Collapse whitespace and trim
    stripped.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Normalize a NIF/tax ID for fuzzy matching.
///
/// 1. Strip dashes, dots, and spaces
/// 2. Strip leading 2-letter country prefix (e.g. "ES", "DE") if present
/// 3. Uppercase
pub fn normalize_nif(s: &str) -> String {
    // Strip formatting characters
    let cleaned: String = s
        .chars()
        .filter(|c| *c != '-' && *c != '.' && *c != ' ')
        .collect();

    // Uppercase for comparison
    let upper = cleaned.to_uppercase();

    // Strip leading 2-letter country prefix if present:
    // Two uppercase ASCII letters at the start, followed by at least one more character.
    // Standard NIF/CIF formats don't start with 2 uppercase letters, so this is safe.
    // E.g. "ESB12345678" → "B12345678", "DEB12345678" → "B12345678"
    // But "B12345678" (1 uppercase + digits) is left as-is.
    let bytes = upper.as_bytes();
    if bytes.len() > 2 && bytes[0].is_ascii_uppercase() && bytes[1].is_ascii_uppercase() {
        upper[2..].to_string()
    } else {
        upper
    }
}

/// Known legal suffixes (lowercase, without periods).
/// Order: longest first so we strip the most specific match.
const LEGAL_SUFFIXES: &[&str] = &[
    "gmbh", "corp", "inc", "ltd", "llc", "pbc", "sau", "slu", "sll", "sa", "sl",
];

/// Strip a legal suffix from the end of a lowercased string.
///
/// Handles:
/// - Optional periods within suffix (e.g., "s.a.u." or "sau")
/// - Optional preceding comma and/or whitespace
/// - Anchored at end of string only
fn strip_legal_suffix(s: &str) -> String {
    let trimmed = s.trim_end();

    for suffix in LEGAL_SUFFIXES {
        if let Some(before) = try_strip_suffix(trimmed, suffix) {
            return before.to_string();
        }
    }

    trimmed.to_string()
}

/// Try to match and strip a legal suffix (with optional periods) from the end of `s`.
/// Returns the part before the suffix (including any leading content) if matched.
fn try_strip_suffix<'a>(s: &'a str, suffix: &str) -> Option<&'a str> {
    // Build all possible patterns for this suffix:
    // Each letter may be followed by an optional period, and the whole thing
    // may have a trailing period.
    //
    // We work backwards from the end of `s`, consuming suffix chars + optional dots.
    let s_bytes = s.as_bytes();
    let suffix_bytes = suffix.as_bytes();

    let mut si = s_bytes.len(); // position in s (working backwards)
    let mut fi = suffix_bytes.len(); // position in suffix (working backwards)

    // Skip trailing period on the string
    if si > 0 && s_bytes[si - 1] == b'.' {
        si -= 1;
    }

    // Match suffix chars backwards, allowing optional periods after each char
    while fi > 0 {
        if si == 0 {
            return None;
        }

        // Try to consume a dot first (optional period after each suffix char)
        if s_bytes[si - 1] == b'.' {
            si -= 1;
            if si == 0 {
                return None;
            }
        }

        // Now match the suffix character
        fi -= 1;
        if si == 0 {
            return None;
        }
        if s_bytes[si - 1] != suffix_bytes[fi] {
            return None;
        }
        si -= 1;
    }

    // Now `si` points to just before the suffix.
    // Strip optional preceding comma and/or whitespace.
    let before = &s[..si];
    let before = before.trim_end();
    let before = before.strip_suffix(',').unwrap_or(before);
    let before = before.trim_end();

    // Only strip if we're not consuming the entire string's meaningful content
    // (i.e., the suffix must be preceded by something or preceded by nothing — both are fine)
    Some(before)
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- normalize_name tests (task 1.3) --

    #[test]
    fn normalize_name_strips_sau_with_periods_and_comma() {
        assert_eq!(
            normalize_name("IBERDROLA CLIENTES, S.A.U."),
            "iberdrola clientes"
        );
    }

    #[test]
    fn normalize_name_strips_sau_without_periods() {
        assert_eq!(normalize_name("Acme SAU"), "acme");
    }

    #[test]
    fn normalize_name_does_not_strip_mid_name() {
        assert_eq!(
            normalize_name("SL Consulting Group"),
            "sl consulting group"
        );
    }

    #[test]
    fn normalize_name_strips_slu_with_periods_and_comma() {
        assert_eq!(normalize_name("Acme, S.L.U."), "acme");
    }

    // -- normalize_nif tests (task 1.4) --

    #[test]
    fn normalize_nif_strips_dashes_and_dots() {
        assert_eq!(normalize_nif("B-12.345.678"), "B12345678");
    }

    #[test]
    fn normalize_nif_strips_country_prefix() {
        assert_eq!(normalize_nif("ESB12345678"), "B12345678");
    }

    #[test]
    fn normalize_nif_strips_dashes_non_eu() {
        assert_eq!(normalize_nif("86-1696045"), "861696045");
    }

    #[test]
    fn normalize_nif_passthrough() {
        assert_eq!(normalize_nif("B12345678"), "B12345678");
    }
}
