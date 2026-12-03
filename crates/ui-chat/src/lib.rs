//! The chat screen: transcript (or the empty state), composer, status line.

// What every screen stands on is in `ui-base`; the names stay as they were, so `crate::theme` still reads.
pub(crate) use vivianne_ui_settings as settings;
pub(crate) use vivianne_ui_signin as signin;
pub(crate) use vivianne_ui_base::{backend, demo, notify, theme, ui_state};

pub mod agent_setup;
mod bubbles;
mod cards;
mod composer;
mod controls;
mod items;
mod masked;
mod menu;
mod models;
mod motion;
mod own_tools;
mod rewind;
mod run;
mod session;
mod thread_usage;
mod toolcalls;
mod transcript;
mod typeset;
mod voice;
mod working;

pub use controls::{confirm, needs_risk_ok};

use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::combobox::{ComboboxEvent, ComboboxState};
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::message_scroller::{MessageScroller, MessageScrollerState};
use gpui_kit::component::searchable_list::{SearchableListItem as _, SearchableVec};
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, PathPromptOptions, StyleRefinement,
    Subscription, Window, div, px,
};
use tokio::runtime::Runtime;
use vivianne_providers::env::Selection;

use crate::theme::color;
use composer::{Composer, Mode, Thinking, compose_message, display_message};
use items::{Change, Item, NoticeKind, apply};
use models::{ModelChoice, Picker, choices};
use session::{Finished, Session};

pub use session::{RESUME_PROMPT, Session as ChatSession};

/// What a chat asks the app to do.
#[derive(Debug, Clone)]
pub enum ChatEvent {
    /// Show the repository's page.
    OpenGit,
    /// Work in another project: its folder.
    SwitchProject(PathBuf),
    /// Save this conversation to a file.
    Export,
    NewThread,
}

impl gpui_kit::EventEmitter<ChatEvent> for ChatView {}

/// What a chat needs from the app around it to find models and switch between them.
pub struct ChatHost {
    pub runtime: Arc<Runtime>,
    pub workspace: PathBuf,
}

const PLACEHOLDER: &str = "Message Vivianne…";
/// Agent events that arrive faster than this are applied together, so a fast stream redraws the
/// transcript a few dozen times a second rather than once per token.
const EVENT_BATCH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(40);

pub struct ChatView {
    items: Vec<Item>,
    composer: Composer,
    menu: gpui_kit::Entity<menu::MenuBox>,
    controls: controls::Controls,
    /// Which rows of the transcript are on screen; only those are laid out and drawn.
    scroller: Entity<MessageScrollerState>,
    /// `Err` holds what is wrong with the setup, shown as the composer hint.
    session: Result<Session, String>,
    /// The provider and model the next message goes to.
    selection: Selection,
    host: ChatHost,
    /// Every model the saved keys reach; empty until they are looked up.
    models: Vec<ModelChoice>,
    picker: Picker,
    /// Name of the project folder, shown on the empty screen.
    project: String,
    /// The branch the project folder is on, shown beside the project in the composer.
    branch: Option<String>,
    /// What the app draws just above the message box.
    above_composer: Option<gpui_kit::AnyView>,
    running: bool,
    /// Since when, and what is holding it up.
    working: working::Working,
    /// An undo of the last run is under way.
    undoing: bool,
    /// Tool calls and hidden things the person has opened, by id.
    folded_tools: HashSet<String>,
    /// Tool calls opening or closing right now, and which way: `true` is opening.
    moving: std::collections::HashMap<String, bool>,
    /// What the person has done with the cards in replies.
    cards: std::collections::HashMap<String, cards::CardState>,
    /// What this thread has used, shown in the status row. Read again after each reply.
    thread_usage: Option<vivianne_ai::inference::usage_store::DayUsage>,
    /// The usage store's version when `thread_usage` was last read.
    usage_version: u64,
    /// The thread's name and who gave it (`user` or `auto`); `None` until something has been said.
    title: Option<(String, &'static str)>,
    /// What the newest run changed in the project, for the side panel and for undoing it.
    changes: Option<vivianne_runtime::checkpoints::LastRun>,
    /// The same run per file with line counts, including edits git does not see; kept for the conversation's life.
    summary: Option<vivianne_runtime::changes::ChangesSummary>,
    /// What the person picks on a notification arrives here, from whatever thread the system uses.
    toasts: futures::channel::mpsc::UnboundedSender<(String, crate::notify::Choice)>,
    /// What an automation still has to say after the reply it is waiting for, one step at a time.
    steps: VecDeque<vivianne_runtime::automation::Step>,
    _input_events: Subscription,
    _picker_events: Subscription,
}

/// Starting points shown before the first message. Picking one fills the composer.
const SUGGESTIONS: [&str; 3] = [
    "Summarise this project",
    "Find and fix a bug",
    "Write tests for a module",
];

impl ChatView {
    pub fn new(
        session: Result<Session, String>,
        selection: Selection,
        project: String,
        host: ChatHost,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hint = match &session {
            Ok(_) => PLACEHOLDER.to_owned(),
            Err(problem) => problem.clone(),
        };
        let composer = Composer::new(hint, window, cx);
        // The `@` and `/` menu around the text box; a command changes the composer's setting.
        let menu = cx.new(|cx| menu::MenuBox::new(composer.input.clone(), cx));
        cx.subscribe_in(&menu, window, |chat, _menu, command, window, cx| {
            chat.run_command(*command, window, cx);
        })
        .detach();
        let input_events = cx.subscribe_in(
            &composer.input,
            window,
            |chat, _input, event, window, cx| {
                match event {
                    InputEvent::PressEnter { .. } => chat.send(window, cx),
                    // The send button's enabled state follows the text.
                    InputEvent::Change => cx.notify(),
                    _ => {}
                }
            },
        );
        let picker: Picker = cx.new(|cx| {
            ComboboxState::new(
                SearchableVec::new(Vec::<ModelChoice>::new()),
                vec![],
                window,
                cx,
            )
            .searchable(true)
        });
        let picker_events = cx.subscribe_in(&picker, window, |chat, _picker, event, window, cx| {
            if let ComboboxEvent::Change(values) = event
                && let Some(value) = values.first()
            {
                chat.select_model(value, window, cx);
            }
        });
        Self::look_up_models(&host, window, cx);
        let (toasts, mut toast_choices) =
            futures::channel::mpsc::unbounded::<(String, crate::notify::Choice)>();
        cx.spawn_in(window, async move |chat, cx| {
            use futures::StreamExt as _;
            while let Some((id, choice)) = toast_choices.next().await {
                if chat
                    .update_in(cx, |chat, window, cx| {
                        chat.answer_from_notification(&id, choice, window, cx)
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            items: Vec::new(),
            composer,
            menu,
            controls: controls::Controls::default(),
            scroller: cx.new(|cx| MessageScrollerState::new(0, cx)),
            session,
            selection,
            host,
            models: Vec::new(),
            picker,
            project,
            branch: None,
            above_composer: None,
            running: false,
            working: working::Working::default(),
            undoing: false,
            folded_tools: HashSet::new(),
            moving: std::collections::HashMap::new(),
            cards: std::collections::HashMap::new(),
            thread_usage: None,
            usage_version: 0,
            title: None,
            changes: None,
            summary: None,
            toasts,
            steps: VecDeque::new(),
            _input_events: input_events,
            _picker_events: picker_events,
        }
    }

    /// Ask every provider with a saved key which models it offers, without holding up the window.
    fn look_up_models(host: &ChatHost, window: &mut Window, cx: &mut Context<Self>) {
        let (found, models) = tokio::sync::oneshot::channel();
        host.runtime.spawn(async move {
            let (discovered, agents) = tokio::join!(
                vivianne_ai::host::discover_models(false),
                vivianne_providers::acp::harnesses()
            );
            // Only agents whose launcher is here can run.
            let agents: Vec<(String, String)> = agents
                .into_iter()
                .filter(|a| a.available)
                .map(|a| (a.id, a.name))
                .collect();
            let _ = found.send((discovered, agents));
        });
        cx.spawn_in(window, async move |chat, cx| {
            let Ok((discovered, agents)) = models.await else {
                return;
            };
            chat.update_in(cx, |chat, window, cx| {
                chat.show_models(&discovered, &agents, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn show_models(
        &mut self,
        discovered: &[vivianne_ai::ai::model_discovery::DiscoveredModel],
        agents: &[(String, String)],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.models = choices(discovered, agents);
        self.refresh_context();
        let current = ModelChoice::value_of(&self.selection.provider, &self.selection.model);
        let items = SearchableVec::new(self.models.clone());
        self.picker.update(cx, |picker, cx| {
            picker.set_items(items, window, cx);
            picker.set_selected_values(&[current], window, cx);
        });
        cx.notify();
    }

    /// Puts the picker's tick back on the model the thread is really using, after a pick that did not switch:
    /// a tick left on the pick would make picking it again do nothing.
    fn show_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = ModelChoice::value_of(&self.selection.provider, &self.selection.model);
        self.picker.update(cx, |picker, cx| {
            picker.set_selected_values(&[current], window, cx)
        });
    }

    /// Switch the thread to the picked model; the conversation so far stays.
    fn select_model(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(choice) = self.models.iter().find(|m| m.value() == value).cloned() else {
            return;
        };
        if self.running {
            self.push_item(
                Item::Notice("Wait for the reply to finish before switching models.".to_owned()),
                cx,
            );
            self.show_selection(window, cx);
            return;
        }
        if choice.is_agent() {
            self.use_coding_agent(&choice, window, cx);
            return;
        }
        let (team, access) = self.kept_controls();
        match crate::agent_setup::agent_for(
            &choice.provider,
            &choice.id,
            &self.host.workspace,
            team,
            access,
        ) {
            Ok(agent) => {
                // The next thread starts on this model.
                crate::ui_state::save_model(&choice.provider, &choice.id);
                self.use_agent(agent, &choice, cx);
            }
            Err(problem) => {
                self.push_item(
                    Item::Alert(
                        NoticeKind::Error,
                        format!("Can't use {}: {problem}", choice.name),
                    ),
                    cx,
                );
                self.show_selection(window, cx);
            }
        }
    }

    /// Hand the thread to a coding agent, once it is known to be signed in: an agent that isn't would answer
    /// the first message with an authentication error.
    fn use_coding_agent(
        &mut self,
        choice: &ModelChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.push_item(
            Item::Notice(format!("Checking that {} is signed in…", choice.name)),
            cx,
        );
        let id = choice.id.clone();
        let Some(answer) = crate::backend::spawn(async move {
            vivianne_providers::acp::check_auth(&id, vivianne_providers::acp::Depth::Quick).await
        }) else {
            self.push_item(
                Item::Notice(
                    "Coding agents aren't available: the app's services didn't start.".to_owned(),
                ),
                cx,
            );
            self.show_selection(window, cx);
            return;
        };
        let choice = choice.clone();
        cx.spawn_in(window, async move |chat, cx| {
            let Ok(result) = answer.await else { return };
            chat.update_in(cx, |chat, window, cx| {
                chat.after_sign_in_check(&choice, result, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Switches to the agent if it is signed in. Otherwise the picker goes back to the model in use and the
    /// agent is signed in from here: in a window with its own terminal, or the browser the agent opens.
    fn after_sign_in_check(
        &mut self,
        choice: &ModelChoice,
        result: Result<vivianne_providers::acp::AuthState, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use vivianne_providers::acp::{AuthKind, AuthState};
        match result {
            Ok(AuthState::SignedIn) => self.switch_to_coding_agent(choice, cx),
            Ok(AuthState::NeedsSignIn(methods)) => {
                self.show_selection(window, cx);
                let chat = cx.entity().downgrade();
                let picked = choice.clone();
                let switch: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
                    let _ = chat.update(cx, |chat, cx| chat.switch_to_coding_agent(&picked, cx));
                });
                let terminal = methods.iter().find_map(|m| {
                    (m.kind == AuthKind::Terminal)
                        .then(|| m.command.clone())
                        .flatten()
                });
                let browser = methods
                    .iter()
                    .find(|m| m.kind == AuthKind::Agent)
                    .map(|m| m.id.clone());
                if let Some(command) = terminal {
                    self.push_item(Item::Notice(format!("{} needs you to sign in. A window is opening to do it; this chat switches by itself once you have.", choice.name)), cx);
                    crate::signin::open(&choice.id, &choice.name, &command, switch, cx);
                } else if let Some(method) = browser {
                    self.push_item(Item::Notice(format!("{} needs you to sign in. Finish in the browser window that opens; this chat switches by itself.", choice.name)), cx);
                    self.sign_in_with_browser(choice, &method, window, cx);
                } else {
                    self.push_item(Item::Notice(format!("{} needs you to sign in, and offers no way Vivianne can run. Sign in to it once in a terminal.", choice.name)), cx);
                }
            }
            Ok(AuthState::Failed(why)) | Err(why) => {
                self.push_item(
                    Item::Alert(
                        NoticeKind::Error,
                        format!(
                            "Can't use {}: {why} Set it up in Settings, Providers, Coding agents.",
                            choice.name
                        ),
                    ),
                    cx,
                );
                self.show_selection(window, cx);
            }
        }
    }

    /// Runs the agent's own sign-in (which opens a browser) and switches to it when that worked.
    fn sign_in_with_browser(
        &mut self,
        choice: &ModelChoice,
        method: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (id, method) = (choice.id.clone(), method.to_owned());
        let Some(answer) =
            crate::backend::spawn(
                async move { vivianne_providers::acp::sign_in(&id, &method).await },
            )
        else {
            return;
        };
        let choice = choice.clone();
        cx.spawn_in(window, async move |chat, cx| {
            let Ok(result) = answer.await else { return };
            crate::backend::note_sign_in(&choice.id, &result);
            chat.update_in(cx, |chat, window, cx| match result {
                Ok(vivianne_providers::acp::AuthState::SignedIn) => {
                    chat.switch_to_coding_agent(&choice, cx)
                }
                Ok(vivianne_providers::acp::AuthState::NeedsSignIn(_)) => {
                    chat.push_item(
                        Item::Notice(format!(
                            "{} still isn't signed in. Pick it again to retry.",
                            choice.name
                        )),
                        cx,
                    );
                    chat.show_selection(window, cx);
                }
                Ok(vivianne_providers::acp::AuthState::Failed(why)) | Err(why) => {
                    chat.push_item(
                        Item::Alert(
                            NoticeKind::Error,
                            format!("Signing in to {} failed: {why}", choice.name),
                        ),
                        cx,
                    );
                    chat.show_selection(window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Hand the thread to a coding agent. The conversation so far stays in the transcript; the agent starts
    /// its own session the first time it is asked.
    fn switch_to_coding_agent(&mut self, choice: &ModelChoice, cx: &mut Context<Self>) {
        let Some(backend) = crate::backend::get() else {
            self.push_item(
                Item::Notice(
                    "Coding agents aren't available: the app's services didn't start.".to_owned(),
                ),
                cx,
            );
            return;
        };
        let workspace = self.host.workspace.clone();
        // A coding agent runs its own tools, which nothing here holds to the thread's mode.
        let unheld = self.unheld_notice();
        match self.session.as_mut() {
            Ok(session) => session.use_harness(&choice.id, backend.acp.clone(), workspace),
            Err(_) => {
                let Ok(agent) = crate::agent_setup::placeholder_agent(&self.host.workspace) else {
                    return;
                };
                let mut session = Session::new(
                    agent,
                    self.host.runtime.clone(),
                    self.host.workspace.clone(),
                );
                session.use_harness(&choice.id, backend.acp.clone(), workspace);
                self.session = Ok(session);
            }
        }
        self.selection = Selection {
            provider: choice.provider.clone(),
            model: choice.id.clone(),
        };
        if let Some(thread) = self.thread_id().map(str::to_owned) {
            // Its process starts now, so the first message doesn't wait for it.
            let (acp, id) = (backend.acp.clone(), choice.id.clone());
            let folder = self.host.workspace.display().to_string();
            crate::backend::spawn(async move { acp.prepare(&thread, &id, &folder).await });
        }
        self.refresh_context();
        vivianne_telemetry::track(
            "model.switch",
            serde_json::json!({ "provider": choice.provider, "model": choice.id }),
        );
        self.push_item(Item::Notice(format!("{} will work in this project's folder with its own tools, and asks before it acts.{unheld}", choice.name)), cx);
    }

    /// The user's answer to a coding agent's request.
    fn answer_approval(&mut self, id: &str, allow: bool, cx: &mut Context<Self>) {
        // Answered here, so the notification asking the same thing is taken down.
        crate::notify::withdraw(id);
        if let Ok(session) = &self.session {
            session.answer(id, allow);
        }
        if let Some(index) = items::answer_approval(&mut self.items, id, allow) {
            self.scroller.update(cx, |scroller, cx| {
                scroller.remeasure_items(index..index + 1, cx)
            });
        }
        cx.notify();
    }

    fn use_agent(
        &mut self,
        agent: vivianne_runtime::Agent,
        choice: &ModelChoice,
        cx: &mut Context<Self>,
    ) {
        match self.session.as_mut() {
            Ok(session) => session.switch_agent(agent, choice.context_window),
            Err(_) => {
                self.session = Ok(Session::new(
                    agent,
                    self.host.runtime.clone(),
                    self.host.workspace.clone(),
                ))
            }
        }
        self.selection = Selection {
            provider: choice.provider.clone(),
            model: choice.id.clone(),
        };
        vivianne_telemetry::track(
            "model.switch",
            serde_json::json!({ "provider": choice.provider, "model": choice.id }),
        );
        if choice.tools == Some(false) {
            self.push_item(
                Item::Alert(NoticeKind::Warning, format!("{} does not list tool calling, so it may not be able to read or change anything here. Pick another model for work in the project.", choice.name)),
                cx,
            );
        }
        if let Err(problem) = vivianne_ai::host::remember_last_model(&choice.provider, &choice.id) {
            self.push_item(
                Item::Notice(format!(
                    "Switched, but couldn't remember the choice: {problem}"
                )),
                cx,
            );
        }
        cx.notify();
    }

    /// Add an item at the end of the transcript.
    fn push_item(&mut self, item: Item, cx: &mut Context<Self>) {
        self.items.push(item);
        self.scroller
            .update(cx, |scroller, cx| scroller.append(1, cx));
        cx.notify();
    }

    /// Fold a batch of agent events in, telling the list only which rows changed.
    fn apply_events(&mut self, events: &[vivianne_runtime::AgentEvent], cx: &mut Context<Self>) {
        for event in events {
            self.working.saw(event);
            // Something waiting on you while the window is not in front: say so where you will see it.
            if let vivianne_runtime::AgentEvent::Approval { id, title } = event
                && cx.active_window().is_none()
            {
                let toasts = self.toasts.clone();
                let tag = id.clone();
                crate::notify::show(
                    id,
                    "Vivianne needs your approval",
                    title,
                    crate::notify::Quick::ApproveReject,
                    move |choice| {
                        let _ = toasts.unbounded_send((tag.clone(), choice));
                    },
                );
            }
            match apply(&mut self.items, event) {
                Change::Nothing => {}
                Change::Appended => {
                    self.scroller
                        .update(cx, |scroller, cx| scroller.append(1, cx));
                    self.settle_reasoning(self.items.len().checked_sub(2), cx);
                }
                Change::Updated(index) => {
                    self.scroller.update(cx, |scroller, cx| {
                        scroller.remeasure_items(index..index + 1, cx)
                    });
                }
            }
        }
        cx.notify();
    }

    /// Sets what is drawn just above the message box.
    pub fn set_above_composer(&mut self, view: gpui_kit::AnyView, cx: &mut Context<Self>) {
        self.above_composer = Some(view);
        cx.notify();
    }

    /// Puts `text` in the composer and sends it, as if it had been typed: for work another view hands the agent.
    pub fn ask(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .input
            .update(cx, |input, cx| input.set_value(text.to_owned(), window, cx));
        self.send(window, cx);
    }

    /// Sending while the agent is working says it to the run: the agent reads it before its next step, and a reply that
    /// was about to end goes on to answer it.
    fn steer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.composer.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            return;
        }
        let Ok(session) = self.session.as_ref() else {
            return;
        };
        if !session.steer(&text) {
            self.push_item(
                Item::Notice("This coding agent cannot be steered while it works; send it again when it has finished.".to_owned()),
                cx,
            );
            return;
        }
        self.push_item(Item::User(text), cx);
        self.composer
            .input
            .update(cx, |input, cx| input.clean(window, cx));
        cx.notify();
    }

    fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            self.steer(window, cx);
            return;
        }
        let Ok(session) = self.session.as_mut() else {
            return;
        };
        let text = self.composer.input.read(cx).value().to_string();
        let files = &self.composer.attachments;
        if text.trim().is_empty() && files.is_empty() {
            return;
        }
        let quoted: String = self
            .composer
            .quotes
            .iter()
            .map(|q| vivianne_runtime::quotes::quote(q))
            .collect();
        let started = session.send(
            format!("{quoted}{}", compose_message(&text, files)),
            self.composer.thinking,
        );
        let Some(run) = started else {
            let refusal = session.take_refusal();
            if let Some(why) = refusal {
                self.push_item(Item::Alert(NoticeKind::Warning, why), cx);
            }
            return;
        };
        let shown = format!("{quoted}{}", display_message(&text, files));
        if self.title.is_none() {
            self.ask_for_title(&text, cx);
        }
        self.push_item(Item::User(shown), cx);
        self.composer.attachments.clear();
        self.composer.quotes.clear();
        self.composer
            .input
            .update(cx, |input, cx| input.clean(window, cx));
        self.follow(run, window, cx);
    }

    /// What the person chose on a notification.
    fn answer_from_notification(
        &mut self,
        id: &str,
        choice: crate::notify::Choice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::notify::Choice;
        match choice {
            Choice::Approve => self.answer_approval(id, true, cx),
            Choice::Reject => self.answer_approval(id, false, cx),
            Choice::Reply(text) => {
                self.composer
                    .input
                    .update(cx, |input, cx| input.set_value(text, window, cx));
                self.send(window, cx);
                window.activate_window();
            }
            Choice::Open => window.activate_window(),
        }
    }

    /// A finished reply, said on the desktop when the window is not in front and the person asked for it
    /// (`notifications.enabled` in settings.json, as in the old app; off by default).
    fn notify_finished(&self, cx: &mut Context<Self>) {
        let Ok(session) = &self.session else { return };
        let Some(history) = session.history() else {
            return;
        };
        let body = crate::notify::last_reply(history);
        let toasts = self.toasts.clone();
        crate::backend::run(
            cx,
            async { vivianne_ai::host::read_settings_json().await },
            move |settings, _cx| {
                if settings["notifications"]["enabled"].as_bool() == Some(true) {
                    let tag = uuid::Uuid::new_v4().to_string();
                    let reply_tag = tag.clone();
                    crate::notify::show(
                        &tag,
                        "Vivianne",
                        &body,
                        crate::notify::Quick::Reply,
                        move |choice| {
                            let _ = toasts.unbounded_send((reply_tag.clone(), choice));
                        },
                    );
                }
            },
        );
    }

    fn finish(&mut self, finished: Option<Finished>, cx: &mut Context<Self>) {
        self.running = false;
        self.settle_reasoning(self.items.len().checked_sub(1), cx);
        if let Ok(session) = self.session.as_mut()
            && let Some(error) = match finished {
                Some(finished) => session.finish(finished),
                None => Some(session.lost()),
            }
        {
            self.push_item(Item::Alert(NoticeKind::Error, error.to_string()), cx);
            // A workflow does not go on after a step that failed.
            self.steps.clear();
        }
        self.refresh_thread_usage(cx);
        self.refresh_context();
        self.refresh_changes(cx);
        // The agent may have changed branch.
        self.refresh_branch(cx);
        self.save();
        if cx.active_window().is_none() {
            self.notify_finished(cx);
        }
        cx.notify();
    }

    /// What the newest run changed, read from the checkpoints taken around it.
    #[must_use]
    pub fn changes(&self) -> Option<&vivianne_runtime::checkpoints::LastRun> {
        self.changes.as_ref()
    }

    /// What the newest run changed per file, with line counts.
    #[must_use]
    pub fn change_summary(&self) -> Option<&vivianne_runtime::changes::ChangesSummary> {
        self.summary.as_ref()
    }

    fn refresh_changes(&mut self, cx: &mut Context<Self>) {
        let Ok(session) = &self.session else { return };
        let recorder = session.change_recorder();
        let (folder, thread) = (
            session.folder().to_path_buf(),
            session.thread_id().to_owned(),
        );
        let chat = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move {
                let run = vivianne_runtime::checkpoints::last_run(&folder, &thread).await;
                let summary = match &recorder {
                    Some(recorder) => recorder.latest().await,
                    None => None,
                };
                (run, summary)
            },
            move |(found, summary), cx| {
                chat.update(cx, |chat, cx| {
                    chat.changes = found.ok().flatten();
                    chat.summary = summary;
                    cx.notify();
                })
                .ok();
            },
        );
    }

    /// Undoes the newest run: the files it changed are restored and the ones it created are removed. A file that
    /// changed again since is left alone, and nothing else in the project is touched.
    pub fn undo_last_run(&mut self, cx: &mut Context<Self>) {
        if self.undoing {
            return;
        }
        let (Ok(session), Some(run)) = (&self.session, &self.changes) else {
            return;
        };
        if self.running {
            self.push_item(
                Item::Notice(
                    "Wait for the reply to finish, or stop it, before undoing it.".to_owned(),
                ),
                cx,
            );
            return;
        }
        let (folder, thread, before) = (
            session.folder().to_path_buf(),
            session.thread_id().to_owned(),
            run.before,
        );
        self.undoing = true;
        let chat = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move { vivianne_runtime::checkpoints::undo::undo_run(&folder, &thread, before).await },
            move |result, cx| {
                chat.update(cx, |chat, cx| {
                    chat.undoing = false;
                    let notice = match result {
                        Ok(done) if done.failed.is_empty() => Item::Notice(done.said()),
                        Ok(done) => Item::Alert(NoticeKind::Warning, done.said()),
                        Err(problem) => Item::Alert(
                            NoticeKind::Error,
                            format!("Couldn't undo the last run: {problem}"),
                        ),
                    };
                    chat.push_item(notice, cx);
                    chat.refresh_changes(cx);
                })
                .ok();
            },
        );
    }

    /// Tells the agent how large the chosen model's window is, so it condenses before the window fills.
    fn refresh_context(&mut self) {
        let window = self.window();
        if let Ok(session) = &self.session {
            session.set_context_window(window);
        }
    }

    /// How many tokens the chosen model holds, when its provider says.
    fn window(&self) -> Option<u32> {
        self.models
            .iter()
            .find(|m| m.provider == self.selection.provider && m.id == self.selection.model)
            .and_then(|m| m.context_window)
    }

    /// Reads what the thread has used so far, for the status row. Everything the turn spent was recorded before
    /// the turn's events ended, so this sees it.
    fn refresh_thread_usage(&mut self, cx: &mut Context<Self>) {
        self.usage_version = vivianne_ai::inference::usage_store::version();
        let Ok(session) = &self.session else { return };
        let thread = session.thread_id().to_owned();
        let chat = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move { vivianne_ai::inference::usage_store::thread_total(&thread).await },
            move |total, cx| {
                chat.update(cx, |chat, cx| {
                    chat.thread_usage = Some(total);
                    cx.notify();
                })
                .ok();
            },
        );
    }

    /// Stop the run in progress.
    fn cancel(&mut self, cx: &mut Context<Self>) {
        if !self.running {
            return;
        }
        if let Ok(session) = self.session.as_mut() {
            session.cancel();
        }
        self.running = false;
        self.settle_reasoning(self.items.len().checked_sub(1), cx);
        self.push_item(Item::Notice("Stopped.".to_owned()), cx);
    }

    /// Starts an automation here: names the thread, sends its first prompt, and keeps its later steps to send as
    /// each reply ends.
    pub fn run_automation(
        &mut self,
        name: &str,
        prompt: &str,
        steps: Vec<vivianne_runtime::automation::Step>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.title = Some((name.to_owned(), vivianne_runtime::title::USER));
        self.steps = steps.into();
        self.ask(prompt, window, cx);
    }

    /// Says something in the thread that is not part of the conversation (an export finished, say).
    pub fn notify_user(&mut self, text: String, cx: &mut Context<Self>) {
        self.push_item(Item::Notice(text), cx);
    }

    /// Sends a scheduled task's message here; a conversation it just made takes the task's name.
    pub fn run_scheduled(
        &mut self,
        title: &str,
        message: &str,
        new: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if new {
            self.title = Some((title.to_owned(), vivianne_runtime::title::USER));
        }
        self.ask(message, window, cx);
    }

    /// The next step of an automation, when the reply it waited for is done. A step that asks first is put in the
    /// composer for the person to send instead.
    fn next_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = self.steps.pop_front() else {
            return;
        };
        if step.ask_first {
            self.push_item(
                Item::Notice(
                    "The next step waits for your OK: it is in the message box. Send it to go on."
                        .to_owned(),
                ),
                cx,
            );
            self.composer
                .input
                .update(cx, |input, cx| input.set_value(step.prompt, window, cx));
        } else {
            self.ask(&step.prompt, window, cx);
        }
    }

    /// Offers to take up a task the app was closed in the middle of: says so, and puts the message that resumes it in
    /// the box for the person to send.
    pub fn offer_resume(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.push_item(Item::Notice("This task was interrupted when the app closed. Send the message below to carry on, or ignore it.".to_owned()), cx);
        self.composer
            .input
            .update(cx, |input, cx| input.set_value(RESUME_PROMPT, window, cx));
    }

    /// The project folder this thread works in.
    pub fn workspace(&self) -> &std::path::Path {
        &self.host.workspace
    }

    /// Nothing has been said yet.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Reads the branch of the project folder.
    pub fn refresh_branch(&mut self, cx: &mut Context<Self>) {
        let (folder, chat) = (
            self.host.workspace.display().to_string(),
            cx.entity().downgrade(),
        );
        crate::backend::run(
            cx,
            async move {
                vivianne_tools::git::summary(&folder)
                    .await
                    .map(|s| s.branch)
                    .filter(|b| !b.is_empty())
            },
            move |branch, cx| {
                chat.update(cx, |chat, cx| {
                    if chat.branch != branch {
                        chat.branch = branch;
                        cx.notify();
                    }
                })
                .ok();
            },
        );
    }

    /// Asks which folder to add as a project, then works in it.
    fn add_project_folder(cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Add".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(folder) = paths.into_iter().next()
            {
                // Remembering it is best effort: the project is used either way.
                let _ = vivianne_runtime::projects::add_folder(&folder);
                this.update(cx, |_chat, cx| cx.emit(ChatEvent::SwitchProject(folder)))
                    .ok();
            }
        })
        .detach();
    }

    /// Open the system file picker and attach what is chosen.
    fn pick_files(cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Attach".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                this.update(cx, |chat, cx| chat.attach_paths(&paths, cx))
                    .ok();
            }
        })
        .detach();
    }

    fn attach_paths(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.composer.attach(paths);
        cx.notify();
    }

    fn remove_attachment(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.composer.attachments.len() {
            self.composer.attachments.remove(index);
            cx.notify();
        }
    }

    /// Fold or unfold one tool call's output.
    fn toggle_tool(&mut self, id: &str, cx: &mut Context<Self>) {
        let flipped = !self.folded_tools.remove(id);
        if flipped {
            self.folded_tools.insert(id.to_owned());
        }
        let row = self
            .items
            .iter()
            .position(|i| matches!(i, Item::Tool(t) if t.id == id))
            .or_else(|| working::row_of(id));
        // A failed call starts open, so for it the click that adds the mark closes it.
        let failed = row.is_some_and(|at| matches!(&self.items[at], Item::Tool(t) if t.is_error));
        let opening = motion::open_after(flipped, failed);
        self.moving.insert(id.to_owned(), opening);
        self.animate(row, id.to_owned(), opening, cx);
        cx.notify();
    }

    /// Follows a row that is opening or closing: the list keeps the height it measured, so the row is measured again
    /// on every frame of the movement, or nothing would be seen to move.
    fn animate(&mut self, row: Option<usize>, id: String, opening: bool, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            for _ in 0..motion::FRAMES {
                if this.update(cx, |chat, cx| chat.remeasure(row, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(motion::FRAME).await;
            }
            let _ = this.update(cx, |chat, cx| {
                // Another click meanwhile has its own movement to finish.
                if chat.moving.get(&id) == Some(&opening) {
                    chat.moving.remove(&id);
                }
                chat.remeasure(row, cx);
            });
        })
        .detach();
    }

    /// A reasoning row that is no longer being added to folds away, so it is measured again.
    fn settle_reasoning(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        if row.is_some_and(|at| matches!(self.items.get(at), Some(Item::Thought(_)))) {
            self.remeasure(row, cx);
        }
    }

    /// A row's height changed (all of them, when which one is not known): the list measures again.
    fn remeasure(&mut self, row: Option<usize>, cx: &mut Context<Self>) {
        let range = match row {
            Some(at) if at < self.items.len() => at..at + 1,
            _ => 0..self.items.len(),
        };
        self.scroller.update(cx, |scroller, cx| scroller.remeasure_items(range, cx));
        cx.notify();
    }

    /// The conversation as it is after going back to before the message at `index`.
    fn rewound(&mut self, index: usize, thread: String, history: Vec<vivianne_core::Message>, cx: &mut Context<Self>) {
        if let Ok(session) = self.session.as_mut() {
            session.restore(thread, history);
        }
        self.items.truncate(index);
        let count = self.items.len();
        self.scroller = cx.new(|cx| MessageScrollerState::new(count, cx));
        self.moving.clear();
        self.cards.clear();
        cx.notify();
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if mode == Mode::Plan && self.composer.mode != Mode::Plan {
            self.controls.before_plan = self.composer.mode;
        }
        self.composer.mode = mode;
        if let Ok(session) = self.session.as_mut() {
            session.set_mode(mode);
        }
        self.refresh_context();
        cx.notify();
    }

    fn set_thinking(&mut self, level: Thinking, cx: &mut Context<Self>) {
        self.composer.thinking = level;
        cx.notify();
    }

    /// Tab title: the first thing the user said, shortened.
    #[must_use]
    pub fn title(&self) -> String {
        if let Some((title, _)) = &self.title {
            return shorten(title, TITLE_MAX_CHARS);
        }
        let first = self.items.iter().find_map(|item| match item {
            Item::User(text) => Some(text.as_str()),
            _ => None,
        });
        match first {
            None => NEW_THREAD_TITLE.to_owned(),
            Some(text) => saved_title(text),
        }
    }

    /// The thread's id: the name its usage and its saved file go by.
    #[must_use]
    pub fn thread_id(&self) -> Option<&str> {
        self.session.as_ref().ok().map(Session::thread_id)
    }

    /// Fills the thread from a saved one: what was said, its name and its mode.
    pub fn restore(&mut self, saved: vivianne_runtime::store::SavedThread, cx: &mut Context<Self>) {
        let Ok(session) = self.session.as_mut() else {
            return;
        };
        self.items = items::from_history(&saved.history);
        let stored = crate::ui_state::thread(&saved.id);
        session.restore(saved.id, saved.history);
        session.set_mode(saved.mode);
        self.composer.mode = saved.mode;
        self.restore_controls(&stored, cx);
        self.title = Some((
            saved.title,
            if saved.title_source == vivianne_runtime::title::USER {
                vivianne_runtime::title::USER
            } else {
                vivianne_runtime::title::AUTO
            },
        ));
        self.scroller
            .update(cx, |scroller, cx| scroller.append(self.items.len(), cx));
        self.refresh_context();
        cx.notify();
    }

    /// Writes the thread to disk so it survives closing the app. Nothing is written while a run owns the history
    /// or before anything has been said.
    fn save(&self) {
        let Ok(session) = &self.session else { return };
        let Some(history) = session.history().filter(|h| !h.is_empty()) else {
            return;
        };
        self.remember_controls();
        let (title, source) = vivianne_runtime::title::decide(
            self.title.as_ref().map(|(t, s)| (t.as_str(), *s)),
            vivianne_runtime::title::first_ask(history),
        );
        let thread = vivianne_runtime::store::SavedThread {
            id: session.thread_id().to_owned(),
            workspace: self.host.workspace.display().to_string(),
            title,
            title_source: source.to_owned(),
            provider: self.selection.provider.clone(),
            model: self.selection.model.clone(),
            mode: self.composer.mode,
            updated_at: vivianne_runtime::store::now(),
            history: history.to_vec(),
            parent: None,
        };
        // A failed save is not worth interrupting anyone for: the next turn saves again.
        crate::backend::spawn(async move { vivianne_runtime::store::save(&thread) });
    }

    /// Asks the model for a better title than the cleaned first sentence, without holding up the reply.
    fn ask_for_title(&mut self, first_ask: &str, cx: &mut Context<Self>) {
        self.title = Some((
            vivianne_runtime::title::fallback_title(first_ask),
            vivianne_runtime::title::AUTO,
        ));
        let Some(agent) = self.session.as_ref().ok().and_then(Session::agent) else {
            return;
        };
        let (text, chat) = (first_ask.to_owned(), cx.entity().downgrade());
        crate::backend::run(
            cx,
            async move { agent.title(&text).await },
            move |title, cx| {
                let Some(title) = title else { return };
                chat.update(cx, |chat, cx| {
                    // A name the person gave while the model was thinking wins.
                    if chat
                        .title
                        .as_ref()
                        .is_none_or(|(_, by)| *by != vivianne_runtime::title::USER)
                    {
                        chat.title = Some((title, vivianne_runtime::title::AUTO));
                        cx.notify();
                    }
                })
                .ok();
            },
        );
    }

    #[must_use]
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// Says something in the transcript that is neither the person's nor the agent's.
    pub fn note(&mut self, text: &str, cx: &mut Context<Self>) {
        self.push_item(Item::Notice(text.to_owned()), cx);
    }

    /// What the agent wrote in answer to the last message, for another thread that asked it something. A turn that
    /// only ran tools wrote nothing, and is not given the one before's.
    pub fn last_reply(&self) -> Option<String> {
        for item in self.items.iter().rev() {
            match item {
                Item::Assistant(text) => return Some(text.clone()),
                Item::User(_) => return None,
                _ => {}
            }
        }
        None
    }

    /// The coding agent's plan limits, as it last reported them.
    fn plan_line(&self) -> Option<String> {
        if self.selection.provider != crate::models::AGENT_PROVIDER {
            return None;
        }
        vivianne_providers::acp::limit_line(&self.selection.model)
    }

    /// Small status line under the composer.
    /// What the thread has used, quietly under the composer. The model is on the composer already, and the send
    /// button says when the agent is working, so this is the one thing left to say.
    fn usage_line(&self) -> impl IntoElement {
        div()
            .w_full()
            .max_w(px(theme::COLUMN_MAX))
            .h(px(18.0))
            .flex()
            .justify_end()
            .px(px(4.0))
            .text_size(px(theme::TEXT_XS))
            .text_color(color(theme::palette().ink_subtle))
            .children(self.plan_line())
            .child(div().flex_1())
            .children(self.thread_usage.as_ref().and_then(|usage| {
                thread_usage::line(usage, self.selection.provider == crate::models::AGENT_PROVIDER)
            }))
    }

    /// The screen before the first message: the question, the composer right under it (where the eye already is),
    /// and a few starting points as small choices beneath. Once something is said, the composer moves to the bottom.
    fn empty_state(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(px(theme::SIDE_PAD))
            .pb(px(72.0))
            .child(
                div()
                    .w_full()
                    .max_w(px(theme::COLUMN_MAX))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .px(px(4.0))
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_TITLE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("What are we working on?"),
                            )
                            .child(div().text_color(color(theme::palette().ink_muted)).child(
                                format!(
                                    "Ask about {}, or have the agent change something in it.",
                                    self.project
                                ),
                            )),
                    )
                    .children(self.above_composer.clone())
                    .child(composer::render(self, window, cx))
                    .child(div().flex().flex_wrap().gap(px(8.0)).px(px(2.0)).children(
                        SUGGESTIONS.iter().enumerate().map(|(index, text)| {
                            div()
                                .id(("suggestion", index))
                                .h(px(30.0))
                                .px(px(12.0))
                                .flex()
                                .items_center()
                                .rounded(px(theme::RADIUS_CONTROL))
                                .border_1()
                                .border_color(color(theme::palette().hairline_strong))
                                .cursor_pointer()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(color(theme::palette().ink_muted))
                                .hover(|chip| {
                                    chip.bg(color(theme::palette().surface_2))
                                        .text_color(color(theme::palette().ink))
                                })
                                .on_click(cx.listener(move |chat, _event, window, cx| {
                                    chat.prefill(SUGGESTIONS[index], window, cx);
                                }))
                                .child(*text)
                        }),
                    )),
            )
    }

    /// Puts `text` in front of what is already in the composer, as a Markdown blockquote the person can answer under.
    fn quote_into_composer(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.trim();
        if !text.is_empty() && !self.composer.quotes.iter().any(|q| q == text) {
            self.composer.quotes.push(text.to_owned());
        }
        window.focus(&self.composer.input.read(cx).focus_handle(cx), cx);
        cx.notify();
    }

    fn remove_quote(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.composer.quotes.len() {
            self.composer.quotes.remove(index);
            cx.notify();
        }
    }

    fn prefill(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .input
            .update(cx, |input, cx| input.set_value(text, window, cx));
        window.focus(&self.composer.input.read(cx).focus_handle(cx), cx);
    }

    /// The conversation: a virtual list, so a long transcript costs no more to draw than a short one.
    fn transcript(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let chat = cx.entity();
        let row = StyleRefinement::default()
            .max_w(px(theme::COLUMN_MAX))
            .mx_auto()
            .pb(px(theme::GAP));
        let list = StyleRefinement::default().px(px(theme::SIDE_PAD));
        div().id("transcript").flex_1().min_h_0().child(
            MessageScroller::new(
                "messages",
                self.scroller.clone(),
                move |index, _window, app| {
                    chat.update(app, |chat, cx| {
                        // A plan awaiting approval is the last reply while planning, once the agent has stopped.
                        let plan = controls::approvable(chat.composer.mode, chat.running, chat.last_reply().as_deref())
                            .then(|| chat.items.iter().rposition(|i| matches!(i, Item::Assistant(_))))
                            .flatten();
                        let live = chat.running.then(|| chat.items.len().checked_sub(1)).flatten();
                        let rows = transcript::Rows { open: &chat.folded_tools, moving: &chat.moving, cards: &chat.cards, plan, live };
                        match chat.items.get(index) {
                            Some(item) => transcript::render_item(index, item, &rows, cx),
                            None => div().into_any_element(),
                        }
                    })
                },
            )
            .with_row_style(row)
            .with_list_style(list),
        )
    }
}

impl Focusable for ChatView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.composer.input.read(cx).focus_handle(cx)
    }
}

impl Render for ChatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            // No fill of its own: the app paints the page behind it, with the corner that curves into the rail.
            .text_color(color(theme::palette().ink))
            .text_size(px(14.0))
            .text_size(px(theme::TEXT_BASE))
            .map(|screen| {
                if self.items.is_empty() {
                    screen.child(self.empty_state(window, cx))
                } else {
                    screen.child(self.transcript(cx)).child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(theme::SIDE_PAD))
                            .pb(px(10.0))
                            .children(self.above_composer.clone())
                            .children(self.running.then(|| working::line(&self.working, &self.items)))
                            .child(composer::render(self, window, cx))
                            .child(self.usage_line()),
                    )
                }
            })
    }
}

const NEW_THREAD_TITLE: &str = "New thread";
const TITLE_MAX_CHARS: usize = 28;

/// A thread's title as any list shows it: a credential in it masked, then cut to one short line. Open threads and
/// the saved ones in the sidebar both go through this, so neither can show a pasted key (B1).
#[must_use]
pub fn saved_title(text: &str) -> String {
    shorten(&vivianne_runtime::secrets::mask(text), TITLE_MAX_CHARS)
}

/// Cut `text` to `max` characters on one line, adding an ellipsis when shortened.
fn shorten(text: &str, max: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= max {
        return one_line;
    }
    let cut: String = one_line.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

#[cfg(test)]
mod tests {
    use super::{TITLE_MAX_CHARS, saved_title, shorten};

    #[test]
    fn a_saved_title_is_masked_and_capped_like_an_open_one() {
        let key = "sk-abcdefghij1234567890abcd";
        let said = saved_title(&format!("use {key} now"));
        assert!(!said.contains("1234567890"), "{said}");
        assert!(said.chars().count() <= TITLE_MAX_CHARS + 1);
        let long = saved_title(&"word ".repeat(100));
        assert!(long.chars().count() <= TITLE_MAX_CHARS + 1);
        assert!(long.ends_with('\u{2026}'));
    }

    #[test]
    fn short_text_is_kept_whole() {
        assert_eq!(shorten("fix the bug", 28), "fix the bug");
    }

    #[test]
    fn newlines_collapse_to_one_line() {
        assert_eq!(shorten("fix\n  the\nbug", 28), "fix the bug");
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis_on_characters_not_bytes() {
        assert_eq!(shorten("ééééé ééééé", 7), "ééééé é…");
    }
}
