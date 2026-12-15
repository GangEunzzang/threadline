use serde::{Deserialize, Serialize};

/// What a model costs, in US dollars per million tokens.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Price {
    /// Matches any model name that contains it, the longest match winning: `opus` or `gpt-5-mini`.
    pub model: String,
    pub input: f64,
    pub cached_input: f64,
    pub output: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PriceTable {
    pub prices: Vec<Price>,
}

/// The table costs are estimated with, for Settings → Usage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct PricesView {
    /// The file whose entries add to or replace the standard ones.
    pub file: String,
    /// How many entries the file has.
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub own: usize,
    /// The file is there but couldn't be read.
    pub error: Option<String>,
    pub prices: Vec<Price>,
}

/// Where a run's cost came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CostSource {
    /// The agent said what the run cost.
    Agent,
    /// Tokens times the price table.
    Table,
}

/// Why a run shows time without tokens or a cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CostGap {
    Running,
    /// The agent doesn't report tokens.
    NoTokens,
    /// The run ended before the agent reported anything: stopped, failed to start or cut off by a restart.
    Ended,
    /// Tokens are known but the model isn't in the price table, or wasn't named.
    NoPrice,
}

fn price(model: &str, input: f64, cached_input: f64, output: f64) -> Price {
    Price { model: model.into(), input, cached_input, output }
}

impl PriceTable {
    /// List prices at the time of writing; `prices.json` in the app data folder adds to or replaces them.
    pub fn standard() -> Self {
        Self {
            prices: vec![
                price("opus-4-1", 15.0, 1.5, 75.0),
                price("opus-4-2025", 15.0, 1.5, 75.0),
                price("opus", 5.0, 0.5, 25.0),
                price("sonnet", 3.0, 0.3, 15.0),
                price("haiku", 1.0, 0.1, 5.0),
                price("gpt-5-nano", 0.05, 0.005, 0.4),
                price("gpt-5-mini", 0.25, 0.025, 2.0),
                price("gpt-5", 1.25, 0.125, 10.0),
                price("o4-mini", 1.1, 0.275, 4.4),
                price("o3", 2.0, 0.5, 8.0),
                price("gemini-2.5-pro", 1.25, 0.31, 10.0),
                price("gemini-2.5-flash", 0.3, 0.075, 2.5),
            ],
        }
    }

    /// The standard table with the person's own entries on top: same `model` replaces, new ones are added.
    pub fn with(mut self, own: &PriceTable) -> Self {
        for p in &own.prices {
            let key = p.model.trim().to_lowercase();
            if key.is_empty() {
                continue;
            }
            self.prices.retain(|q| q.model.to_lowercase() != key);
            self.prices.push(Price { model: key, ..p.clone() });
        }
        self
    }

    pub fn find(&self, model: &str) -> Option<&Price> {
        let model = model.to_lowercase();
        self.prices.iter().filter(|p| !p.model.is_empty() && model.contains(&p.model.to_lowercase())).max_by_key(|p| p.model.len())
    }

    /// `input` counts cached tokens too, as both agents report it.
    pub fn estimate(&self, model: &str, input: u64, cached: u64, output: u64) -> Option<f64> {
        let p = self.find(model)?;
        let fresh = input.saturating_sub(cached) as f64;
        Some((fresh * p.input + cached.min(input) as f64 * p.cached_input + output as f64 * p.output) / 1_000_000.0)
    }
}

/// Agents whose runs report tokens. Others show time only.
pub fn reports_tokens(agent: &str) -> bool {
    matches!(agent, "claude_code" | "codex")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_name_wins() {
        let t = PriceTable::standard();
        assert_eq!(t.find("claude-opus-4-1-20250805").map(|p| p.output), Some(75.0));
        assert_eq!(t.find("claude-opus-4-6").map(|p| p.output), Some(25.0));
        assert_eq!(t.find("gpt-5-mini").map(|p| p.input), Some(0.25));
        assert_eq!(t.find("gpt-5-codex").map(|p| p.input), Some(1.25));
        assert!(t.find("llama").is_none());
    }

    #[test]
    fn cached_tokens_cost_less() {
        let t = PriceTable::standard();
        let cost = t.estimate("gpt-5", 1_000_000, 800_000, 100_000).unwrap_or_default();
        assert!((cost - (0.2 * 1.25 + 0.8 * 0.125 + 1.0)).abs() < 1e-9);
    }

    #[test]
    fn own_prices_replace_and_add() {
        let own = PriceTable { prices: vec![price("Sonnet", 1.0, 0.1, 2.0), price("llama", 0.0, 0.0, 0.0), price(" ", 9.0, 9.0, 9.0)] };
        let t = PriceTable::standard().with(&own);
        assert_eq!(t.find("claude-sonnet-4-5").map(|p| p.output), Some(2.0));
        assert!(t.find("llama-3").is_some());
        assert_eq!(t.prices.iter().filter(|p| p.model == "sonnet").count(), 1);
    }
}
