//! What a run is told when it asks something a phone cannot answer in words.

use vivianne_interaction::{Answer as Reply, AnswerItem, Intent, Question};

/// The run cannot wait for a written answer from a phone, so it is told to go on, and to say what it took for granted.
pub(super) fn use_judgement(questions: &[Question]) -> Reply {
    let answers = questions
        .iter()
        .map(|q| AnswerItem {
            id: q.id.clone(),
            selected: Vec::new(),
            custom: (!matches!(q.intent, Some(Intent::Approval { .. }))).then(|| {
                "I can't answer now. Use your best judgement and tell me what you assumed."
                    .to_owned()
            }),
        })
        .collect();
    Reply { answers }
}
