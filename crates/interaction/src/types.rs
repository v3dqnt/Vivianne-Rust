//! The vocabulary of asking a person: questions, answers, the intents a question may declare, and the pending and
//! settled views folded from a saved thread. Plain data, with no waiting and no drawing.

use serde::{Deserialize, Serialize};

use crate::diagram::Diagram;

/// One selectable answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskOption {
    /// User-facing label. It is also the answer's value.
    pub label: String,
    /// One sentence on the trade-off or impact, shown with the label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// A picture of what choosing this option means.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagram: Option<Diagram>,
}

/// How a question is to be presented. It changes presentation only, never the answer's encoding: a surface that does
/// not know an intent draws the plain option list, and the answer is the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Intent {
    /// A plan put up for review: `detail` is the plan, and `approve` names the option that approves it; every other
    /// option declines. The label is named, not positional, so no surface infers the verdict from the order.
    PlanReview {
        approve: String,
        /// The logged call whose arguments hold the plan.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call_id: Option<String>,
    },
    /// A blocking permission decision with fixed actions and no free-text answer.
    Approval {
        approve: String,
        reject: String,
        /// A lasting grant, offered only when the caller supports one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        always: Option<String>,
        /// What is asking, for the person to recognise. Never an identity to authorise by.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<Subject>,
    },
}

/// What is asking, shown with an approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subject {
    pub name: String,
    /// An `https` address of its icon, which the surface may load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// One question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Question {
    /// A stable id the caller picks; echoed in the answer.
    pub id: String,
    pub question: String,
    /// Supporting detail kept out of the option labels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// A short heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<AskOption>>,
    /// Whether more than one option may be chosen. A single choice is the default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multi_select: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<Intent>,
    /// A picture that goes with the question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagram: Option<Diagram>,
}

/// The answer to one question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerItem {
    pub id: String,
    /// The labels chosen. May accompany `custom` for a multi-select question.
    pub selected: Vec<String>,
    /// A free-text answer. For a single choice it replaces the selection, and `selected` is empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom: Option<String>,
}

impl AnswerItem {
    /// Empty `selected` and no `custom`: the person chose to skip the question. Nothing else may take this form.
    #[must_use]
    pub fn skipped(&self) -> bool {
        self.selected.is_empty() && self.custom.is_none()
    }
}

/// The person's answers, one item per question.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub answers: Vec<AnswerItem>,
}

/// A question that has not been answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    /// The id the answer comes back under.
    pub id: String,
    pub questions: Vec<Question>,
}
