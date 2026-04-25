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

/// Score a contact name match using three tiers:
///
/// 1. **Full-string fuzzy** — `max(Jaro-Winkler, Sørensen-Dice) ≥ 0.85`
/// 2. **Infix substring** — `normalized_name.contains(normalized_query)`,
///    scored as `0.85 + 0.15 × (query_len / name_len)`
/// 3. **Sliding-window fuzzy** — for typos in substring queries;
///    scores each token N-gram window, adjusted by coverage `(M/N)^0.1`
///
/// Returns `Some(score)` if any tier matches (score ≥ 0.85), `None` otherwise.
pub fn score_name_match(query: &str, contact_name: &str) -> Option<f64> {
    let norm_q = normalize_name(query);
    let norm_n = normalize_name(contact_name);

    if norm_q.is_empty() || norm_n.is_empty() {
        return None;
    }

    // Tier 1: full-string fuzzy
    let jw = strsim::jaro_winkler(&norm_q, &norm_n);
    let sd = strsim::sorensen_dice(&norm_q, &norm_n);
    let full = jw.max(sd);
    if full >= 0.85 {
        return Some(full);
    }

    // Tier 2: infix substring
    if norm_n.contains(&norm_q) {
        let coverage = norm_q.len() as f64 / norm_n.len() as f64;
        return Some(0.85 + 0.15 * coverage);
    }

    // Tier 3: sliding-window fuzzy (only when query has fewer tokens)
    let q_tokens: Vec<&str> = norm_q.split_whitespace().collect();
    let n_tokens: Vec<&str> = norm_n.split_whitespace().collect();
    let m = q_tokens.len();
    let n = n_tokens.len();

    if m >= n {
        return None;
    }

    let coverage = m as f64 / n as f64;
    let max_window = (m + 2).min(n);
    let mut best_adj = 0.0_f64;

    for ws in m..=max_window {
        for start in 0..=n - ws {
            let window: String = n_tokens[start..start + ws].join(" ");
            let w_jw = strsim::jaro_winkler(&norm_q, &window);
            let w_sd = strsim::sorensen_dice(&norm_q, &window);
            let raw = w_jw.max(w_sd);
            let adj = raw * coverage.powf(0.1);
            best_adj = best_adj.max(adj);
        }
    }

    if best_adj >= 0.85 {
        Some(best_adj)
    } else {
        None
    }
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
        assert_eq!(normalize_name("SL Consulting Group"), "sl consulting group");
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

    // -- score_name_match tests --

    const TGSS: &str = "Tesorería General de la Seguridad Social";

    #[test]
    fn score_full_string_exact() {
        let score = score_name_match("Anthropic", "Anthropic").unwrap();
        assert!(
            (score - 1.0).abs() < 0.001,
            "exact match should be 1.0, got {score}"
        );
    }

    #[test]
    fn score_full_string_prefix() {
        // "tesoreria general" matches the full name via Jaro-Winkler prefix bonus
        let score = score_name_match("Tesorería General", TGSS).unwrap();
        assert!(score >= 0.85, "prefix should match via tier 1, got {score}");
    }

    #[test]
    fn score_infix_substring() {
        // "seguridad social" is an exact substring buried in the middle — tier 2
        let score = score_name_match("Seguridad Social", TGSS).unwrap();
        assert!(score >= 0.85, "infix substring should match, got {score}");
        // Score should be 0.85 + 0.15 * (16/40) ≈ 0.91
        assert!(
            score < 0.95,
            "infix should score below a full match, got {score}"
        );
    }

    #[test]
    fn score_infix_single_word() {
        // Single word "social" is a substring of TGSS — tier 2
        let score = score_name_match("Social", TGSS).unwrap();
        assert!(score >= 0.85, "single-word infix should match, got {score}");
        assert!(score < 0.90, "single-word should score low, got {score}");
    }

    #[test]
    fn score_infix_high_coverage_uses_tier1() {
        // "seguridad social" vs "seguridad social empresa" — tier 1 full-string fires first
        let score = score_name_match("Seguridad Social", "Seguridad Social Empresa").unwrap();
        assert!(
            score >= 0.90,
            "high-coverage should use full-string tier, got {score}"
        );
    }

    #[test]
    fn score_window_typo_in_substring() {
        // "seguridda social" has a typo — infix won't match, window should
        let score = score_name_match("Seguridda Social", TGSS).unwrap();
        assert!(
            score >= 0.85,
            "typo in substring should match via window, got {score}"
        );
    }

    #[test]
    fn score_window_single_token_blocked() {
        // Single token "seguridad" vs 6-token name → adjusted coverage too low
        let result = score_name_match("Seguridad", TGSS);
        // Tier 2 infix WILL match ("seguridad" is a substring of the normalized name)
        // so this actually returns Some via tier 2
        assert!(
            result.is_some(),
            "single token is a substring, should match via infix"
        );
    }

    #[test]
    fn score_no_match() {
        assert!(score_name_match("Xyzzy Corp", TGSS).is_none());
    }

    #[test]
    fn score_query_longer_than_name() {
        // Query is longer — no substring relationship, full-string won't match either
        assert!(
            score_name_match(
                "Tesorería General de la Seguridad Social Extra Words",
                "Anthropic"
            )
            .is_none()
        );
    }

    #[test]
    fn score_legal_suffix_stripped() {
        // Legal suffix stripped before matching → tier 1 full-string match
        let score = score_name_match("Iberdrola Clientes", "IBERDROLA CLIENTES, S.A.U.").unwrap();
        assert!(
            (score - 1.0).abs() < 0.001,
            "after suffix strip should be exact, got {score}"
        );
    }
}
