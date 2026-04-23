//! METR-05: Model pricing table ($/million tokens, April 2026 Anthropic pricing).

/// Compute estimated USD cost for a set of token counts.
/// Returns the cost in USD based on the model's pricing.
/// Defaults to sonnet pricing for unknown models.
pub fn cost_usd(model: &str, input_tokens: u64, output_tokens: u64) -> f64 {
    let (input_per_m, output_per_m) = match model {
        m if m.contains("haiku") => (1.0, 5.0),
        m if m.contains("sonnet") => (3.0, 15.0),
        m if m.contains("opus") => (15.0, 75.0),
        _ => (3.0, 15.0), // default to sonnet pricing
    };
    (input_tokens as f64 / 1_000_000.0) * input_per_m
        + (output_tokens as f64 / 1_000_000.0) * output_per_m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cost_usd_haiku_input_only() {
        let cost = cost_usd("claude-haiku-3", 1_000_000, 0);
        assert!((cost - 1.0).abs() < 1e-9, "haiku input: {cost}");
    }

    #[test]
    fn test_cost_usd_sonnet_output_only() {
        let cost = cost_usd("claude-sonnet-4-5", 0, 1_000_000);
        assert!((cost - 15.0).abs() < 1e-9, "sonnet output: {cost}");
    }

    #[test]
    fn test_cost_usd_opus_both() {
        let cost = cost_usd("claude-opus-4", 1_000_000, 1_000_000);
        assert!((cost - 90.0).abs() < 1e-9, "opus both: {cost}");
    }

    #[test]
    fn test_cost_usd_unknown_model_defaults_to_sonnet() {
        let cost = cost_usd("unknown-model", 1_000_000, 1_000_000);
        assert!((cost - 18.0).abs() < 1e-9, "unknown: {cost}");
    }

    #[test]
    fn test_cost_usd_zero_tokens() {
        let cost = cost_usd("claude-sonnet-4-5", 0, 0);
        assert!((cost - 0.0).abs() < 1e-9);
    }
}
