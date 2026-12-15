//! Who answers the watch's questions: a System One model (Jev, then Laya) when one is there and sure, else the rules
//! in `signals.rs`. Every answer says who gave it, so the ledger can tell model answers from rule answers. A trained
//! Vivianne model is one more arm here.

use std::time::Duration;

use serde::Deserialize;

/// An answer, and who gave it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Verdict {
    pub yes: bool,
    pub confidence: f64,
    pub by: &'static str,
}

/// The least a model must be sure of for its answer to replace the rules'.
const SURE: f64 = 0.7;
/// How long a System One answer may take before the rules' answer is used.
const WAIT: Duration = Duration::from_millis(400);

/// A yes or no from System One about `text`, else `rules`.
#[allow(clippy::collapsible_if)]
pub async fn yes_no(question: &str, text: &str, rules: bool) -> Verdict {
    if cfg!(test) {
        return Verdict {
            yes: rules,
            confidence: 1.0,
            by: "rules",
        };
    }
    if let Some(v) = jev(question, text).await.or(laya(question, text).await) {
        if v.confidence >= SURE {
            return v;
        }
    }
    Verdict {
        yes: rules,
        confidence: 1.0,
        by: "rules",
    }
}

async fn jev(question: &str, text: &str) -> Option<Verdict> {
    #[derive(Deserialize)]
    struct Answer {
        yes: bool,
        #[serde(default)]
        confidence: f64,
    }
    if !vivianne_ai::ai::jev::available().await {
        return None;
    }
    let schema = serde_json::json!({
        "type": "object",
        "properties": {
            "yes": { "type": "boolean", "description": question },
            "confidence": { "type": "number", "minimum": 0, "maximum": 1 }
        },
        "required": ["yes"]
    });
    let a = tokio::time::timeout(WAIT, vivianne_ai::ai::jev::decide::<Answer>(schema, text))
        .await
        .ok()??;
    Some(Verdict {
        yes: a.yes,
        confidence: a.confidence,
        by: "jev",
    })
}

async fn laya(question: &str, text: &str) -> Option<Verdict> {
    if !vivianne_ai::ai::laya::installed() || !vivianne_ai::ai::laya::enabled().await {
        return None;
    }
    let questions = serde_json::json!({ "q": { "type": "noul", "instructions": question } });
    let answers = vivianne_ai::ai::laya::ask(text, questions, WAIT).await?;
    let p = answers.pointer("/q/noul")?.as_f64()?;
    Some(Verdict {
        yes: p >= 0.5,
        confidence: (p - 0.5).abs() * 2.0,
        by: "laya",
    })
}
