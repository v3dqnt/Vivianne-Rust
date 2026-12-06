//! The numbers of the Usage page, worked out from the per-day, per-model history the app keeps. Nothing here draws.
//!
//! Input is what was not served from a cache (both adapters and every provider report it that way), so
//! processed = input + cache read + cache write + output.

use std::collections::BTreeMap;

use vivianne_ai::inference::usage_store::DayUsage;

/// The provider the usage store files a coding agent's turns under.
const AGENT_PROVIDER: &str = "harness";
/// For an agent's turns that did not say which model ran.
pub const UNKNOWN_MODEL: &str = "Model not reported";

/// Day -> `"<provider>/<model id>"` -> totals.
pub type History = BTreeMap<String, BTreeMap<String, DayUsage>>;

/// Tokens, requests and cost summed over some usage.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sum {
    pub requests: u32,
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    /// `None` when none of it could be priced: unknown, never $0.
    pub cost: Option<f64>,
    /// Some of the cost was worked out here from list prices, not reported.
    pub estimated: bool,
    /// Some requests have no price, so `cost` is only part of the spend.
    pub unpriced: bool,
    /// What caching saved, where the model's prices are known.
    pub saved: f64,
}

impl Sum {
    #[must_use]
    pub fn processed(&self) -> u64 {
        self.input + self.cache_read + self.cache_write + self.output
    }

    fn add(&mut self, other: &Self) {
        self.requests += other.requests;
        self.input += other.input;
        self.cache_read += other.cache_read;
        self.cache_write += other.cache_write;
        self.output += other.output;
        self.cost = match (self.cost, other.cost) {
            (Some(a), Some(b)) => Some(a + b),
            (a, b) => a.or(b),
        };
        self.estimated |= other.estimated;
        self.unpriced |= other.unpriced;
        self.saved += other.saved;
    }

    /// One record of the store; `price` is asked only when it carries no cost at all.
    fn of(usage: &DayUsage, price: impl FnOnce() -> Option<f64>) -> Self {
        let reported = (!usage.has_unknown_cost || usage.cost > 0.0).then_some(usage.cost);
        let estimate = if reported.is_none() { price() } else { None };
        Self {
            requests: usage.requests,
            input: usage.input,
            cache_read: usage.cache_read,
            cache_write: usage.cache_write,
            output: usage.output,
            cost: reported.or(estimate),
            estimated: estimate.is_some(),
            unpriced: usage.has_unknown_cost && estimate.is_none(),
            saved: usage.saved,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub date: String,
    pub sum: Sum,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModelRow {
    pub provider: String,
    /// The coding agent it ran inside, when it did.
    pub agent: Option<String>,
    pub model: String,
    pub sum: Sum,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AgentRow {
    pub id: String,
    pub sum: Sum,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    pub total: Sum,
    /// Oldest first; only days with usage.
    pub days: Vec<Day>,
    /// Most processed tokens first.
    pub models: Vec<ModelRow>,
    /// Most processed tokens first.
    pub agents: Vec<AgentRow>,
}

/// Who sells the models an agent runs, for their list prices.
fn vendor(agent: &str) -> &str {
    match agent {
        "claude-acp" => "anthropic",
        "codex-acp" => "openai",
        "gemini" => "google",
        other => other,
    }
}

/// A store key as its provider, the agent it ran inside and the model.
fn split(key: &str) -> (&str, Option<&str>, &str) {
    let (provider, rest) = key.split_once('/').unwrap_or(("", key));
    if provider != AGENT_PROVIDER {
        return (provider, None, rest);
    }
    let (agent, model) = rest.split_once('/').unwrap_or((rest, UNKNOWN_MODEL));
    (provider, Some(agent), model)
}

fn busiest_first<T>(rows: &mut [T], of: impl Fn(&T) -> (u64, &str)) {
    rows.sort_by(|a, b| {
        let ((a_tokens, a_name), (b_tokens, b_name)) = (of(a), of(b));
        b_tokens.cmp(&a_tokens).then_with(|| a_name.cmp(b_name))
    });
}

/// Sums `history` from the day `since` on. `price` estimates what a record cost, from (vendor, model).
#[must_use]
pub fn build(
    history: &History,
    since: Option<&str>,
    price: impl Fn(&str, &str, &DayUsage) -> Option<f64>,
) -> Report {
    let mut report = Report::default();
    let mut models: BTreeMap<&str, Sum> = BTreeMap::new();
    for (date, records) in history {
        if since.is_some_and(|since| date.as_str() < since) {
            continue;
        }
        let mut day = Sum::default();
        for (key, usage) in records {
            let (provider, agent, model) = split(key);
            let sum = Sum::of(usage, || {
                price(agent.map_or(provider, vendor), model, usage)
            });
            day.add(&sum);
            models.entry(key).or_default().add(&sum);
        }
        report.total.add(&day);
        report.days.push(Day {
            date: date.clone(),
            sum: day,
        });
    }
    let mut agents: BTreeMap<&str, Sum> = BTreeMap::new();
    for (key, sum) in models {
        let (provider, agent, model) = split(key);
        if let Some(agent) = agent {
            agents.entry(agent).or_default().add(&sum);
        }
        report.models.push(ModelRow {
            provider: provider.to_owned(),
            agent: agent.map(str::to_owned),
            model: model.to_owned(),
            sum,
        });
    }
    report.agents = agents
        .into_iter()
        .map(|(id, sum)| AgentRow {
            id: id.to_owned(),
            sum,
        })
        .collect();
    busiest_first(&mut report.models, |m| (m.sum.processed(), &m.model));
    busiest_first(&mut report.agents, |a| (a.sum.processed(), &a.id));
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    fn used(input: u64, read: u64, write: u64, output: u64, cost: Option<f64>) -> DayUsage {
        DayUsage {
            input,
            output,
            cache_read: read,
            cache_write: write,
            cost: cost.unwrap_or(0.0),
            saved: 0.0,
            requests: 1,
            has_unknown_cost: cost.is_none(),
        }
    }

    fn history(rows: &[(&str, &str, DayUsage)]) -> BTreeMap<String, BTreeMap<String, DayUsage>> {
        let mut all: BTreeMap<String, BTreeMap<String, DayUsage>> = BTreeMap::new();
        for (day, key, usage) in rows {
            all.entry((*day).to_owned())
                .or_default()
                .insert((*key).to_owned(), usage.clone());
        }
        all
    }

    fn no_price(_: &str, _: &str, _: &DayUsage) -> Option<f64> {
        None
    }

    /// The token counts of two real turns, of 3 December 2026: each agent's own total is the sum of the four.
    #[test]
    fn processed_tokens_are_the_agents_own_total() {
        let all = history(&[
            (
                "2026-12-03",
                "harness/claude-acp/claude-opus-5-5",
                used(97, 130_554, 36_307, 139, None),
            ),
            (
                "2026-12-03",
                "harness/codex-acp/gpt-6-luna",
                used(20_878, 43_264, 0, 79, None),
            ),
        ]);
        let report = build(&all, None, no_price);
        let processed: Vec<u64> = report.models.iter().map(|m| m.sum.processed()).collect();
        assert_eq!(processed, [167_097, 64_221]);
        assert_eq!(report.total.processed(), 231_318);
        assert_eq!(
            (report.total.input, report.total.cache_read),
            (20_975, 173_818)
        );
    }

    #[test]
    fn an_agents_models_are_gathered_under_it_and_a_provider_is_not_an_agent() {
        let all = history(&[
            (
                "2026-12-02",
                "harness/claude-acp/claude-opus-5-5",
                used(10, 0, 0, 5, Some(0.5)),
            ),
            (
                "2026-12-03",
                "harness/claude-acp/claude-opus-5-5",
                used(10, 0, 0, 5, Some(0.25)),
            ),
            (
                "2026-12-03",
                "harness/claude-acp",
                used(1, 0, 0, 1, Some(0.0)),
            ),
            (
                "2026-12-03",
                "openrouter/vendor/model",
                used(900, 0, 0, 1, Some(1.0)),
            ),
        ]);
        let report = build(&all, None, no_price);
        let claude = &report
            .models
            .iter()
            .find(|m| m.model == "claude-opus-5-5")
            .map(|m| (m.agent.clone(), m.sum.requests, m.sum.cost));
        assert_eq!(
            *claude,
            Some((Some("claude-acp".to_owned()), 2, Some(0.75)))
        );
        assert_eq!(report.agents.len(), 1);
        assert_eq!(
            (report.agents[0].id.as_str(), report.agents[0].sum.requests),
            ("claude-acp", 3)
        );
        assert!(
            report.models.iter().any(|m| m.provider == "openrouter"
                && m.model == "vendor/model"
                && m.agent.is_none())
        );
        assert!(report.models.iter().any(|m| m.model == UNKNOWN_MODEL));
        assert_eq!(
            report
                .days
                .iter()
                .map(|d| (d.date.as_str(), d.sum.processed()))
                .collect::<Vec<_>>(),
            [("2026-12-02", 15), ("2026-12-03", 918)]
        );
    }

    #[test]
    fn days_before_the_range_are_left_out() {
        let all = history(&[
            ("2026-11-01", "openai/gpt", used(100, 0, 0, 0, Some(1.0))),
            ("2026-12-03", "openai/gpt", used(7, 0, 0, 0, Some(1.0))),
        ]);
        let report = build(&all, Some("2026-12-01"), no_price);
        assert_eq!((report.total.input, report.days.len()), (7, 1));
    }

    #[test]
    fn a_cost_nobody_reported_is_estimated_where_a_price_is_known_and_said_to_be() {
        let all = history(&[
            (
                "2026-12-03",
                "harness/codex-acp/gpt-x",
                used(1_000_000, 0, 0, 0, None),
            ),
            (
                "2026-12-03",
                "harness/codex-acp/unheard-of",
                used(5, 0, 0, 0, None),
            ),
        ]);
        let report = build(&all, None, |vendor, model, usage| {
            (vendor == "openai" && model == "gpt-x").then(|| usage.input as f64 / 1_000_000.0 * 2.0)
        });
        let priced = &report.models[0].sum;
        assert_eq!(
            (priced.cost, priced.estimated, priced.unpriced),
            (Some(2.0), true, false)
        );
        let unknown = &report.models[1].sum;
        assert_eq!((unknown.cost, unknown.unpriced), (None, true));
        assert_eq!(
            (report.total.cost, report.total.unpriced),
            (Some(2.0), true)
        );
    }
}
