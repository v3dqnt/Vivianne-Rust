//! Part of `state.rs`.

use super::*;

impl Multiplayer {
    // ── Collaboration ─────────────────────────────────────────────────────────────────────────────────────────

    pub(super) async fn my_name(&self) -> String {
        self.display_name()
            .await
            .unwrap_or_else(|| "Partner".to_owned())
    }

    /// A connection to `peer` opened: tell them our HEAD, give them a moment to tell us theirs, then send what they
    /// are owed.
    pub(super) async fn on_connected(self: Arc<Self>, peer: String) {
        let Some(project) = self.projects.for_peer(&peer) else {
            return;
        };
        if let Some(head) = collab::head(&project.folder).await {
            self.send(WireMessage::GitHead { head }).await;
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
        self.flush(&project).await;
    }

    /// Sends the partner everything they are owed: undelivered activity, the commits they lack (when there is no
    /// shared remote), and our usage.
    #[allow(clippy::semicolon_if_nothing_returned)]
    pub(super) async fn flush(&self, project: &Paired) {
        let (unsent, peer_head) = collab::with_store(&project.id, |s| {
            let ids: std::collections::HashSet<String> = s.unsent.drain(..).collect();
            (
                s.my_activity
                    .iter()
                    .filter(|e| ids.contains(&e.id))
                    .cloned()
                    .collect::<Vec<ActivityEntry>>(),
                s.peer_head.clone(),
            )
        });
        for entry in unsent {
            self.send(WireMessage::Activity {
                entry: Box::new(entry),
            })
            .await;
        }
        if project
            .git_remote
            .as_deref()
            .is_none_or(|r| r.trim().is_empty())
        {
            match collab::bundle_since(&project.folder, peer_head.as_deref()).await {
                Ok(Some(b)) if b.bytes.len() <= MAX_BUNDLE_BYTES => {
                    let data = base64::engine::general_purpose::STANDARD.encode(&b.bytes);
                    self.send(WireMessage::GitBundle {
                        base: b.base,
                        head: b.head,
                        data,
                    })
                    .await;
                }
                Ok(Some(b)) => {
                    let text = format!(
                        "New commits are too large to send directly ({} MB): add a shared git remote to this project.",
                        b.bytes.len() / 1_000_000
                    );
                    collab::with_store(&project.id, |s| {
                        s.notes.push(SyncNote {
                            at: now_ms(),
                            text,
                            shown_to_agent: false,
                        })
                    });
                }
                Ok(None) | Err(_) => {}
            }
        }
        self.send(WireMessage::Usage {
            days: self.projects.usage(project),
        })
        .await;
    }

    /// A collaboration frame from `peer`. Everything in it is untrusted.
    pub(super) async fn on_message(self: Arc<Self>, peer: String, msg: WireMessage) {
        let Some(project) = self.projects.for_peer(&peer) else {
            return;
        };
        match msg {
            WireMessage::Activity { entry } => {
                if collab::record_peer_entry(&project.id, *entry) {
                    self.emit(Event::Collab(project.id.clone()));
                }
            }
            WireMessage::Usage { days } => {
                let days = collab::sanitize_usage(days);
                collab::with_store(&project.id, |s| s.peer_usage = days);
                self.emit(Event::Collab(project.id.clone()));
            }
            WireMessage::GitHead { head } => {
                let head: String = head
                    .chars()
                    .filter(char::is_ascii_hexdigit)
                    .take(64)
                    .collect();
                collab::with_store(&project.id, |s| s.peer_head = Some(head));
            }
            WireMessage::GitBundle { data, .. } => self.take_bundle(&project, &data).await,
            WireMessage::Hello { .. }
            | WireMessage::SessionMessage { .. }
            | WireMessage::Chat { .. } => {}
        }
    }

    /// The partner's commits arrived: fetch them, and merge now if no agent is working, else before the next run.
    #[allow(clippy::semicolon_if_nothing_returned)]
    pub(super) async fn take_bundle(&self, project: &Paired, data: &str) {
        let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) else {
            return;
        };
        if bytes.len() > MAX_BUNDLE_BYTES {
            return;
        }
        if let Err(e) = collab::fetch_bundle(&project.folder, &bytes).await {
            let text = format!(
                "Couldn't take your partner's commits: {}",
                collab::first_line_of(&e, 200)
            );
            collab::with_store(&project.id, |s| {
                s.notes.push(SyncNote {
                    at: now_ms(),
                    text,
                    shown_to_agent: false,
                })
            });
            self.emit(Event::Collab(project.id.clone()));
            return;
        }
        collab::with_store(&project.id, |s| s.pending_merge = true);
        if self.runs.load(Ordering::SeqCst) == 0 {
            self.merge_pending(project).await;
        }
        self.emit(Event::Collab(project.id.clone()));
    }

    /// The person looked at the partner's held commits and allows them: the commit at `refs/viv/partner` now, and only
    /// that one, is merged.
    pub async fn allow_partner_merge(&self, project: &Paired) {
        let tip = collab::partner_tip(&project.folder).await;
        collab::with_store(&project.id, |s| {
            s.approved_merge = tip;
            s.pending_merge = true;
        });
        if self.runs.load(Ordering::SeqCst) == 0 {
            self.merge_pending(project).await;
        }
        self.emit(Event::Collab(project.id.clone()));
    }

    #[allow(clippy::semicolon_if_nothing_returned)]
    pub(super) async fn merge_pending(&self, project: &Paired) {
        if !collab::read(&project.id).pending_merge {
            return;
        }
        let author = self.my_name().await;
        let approved = collab::read(&project.id).approved_merge;
        let result = collab::merge_partner(&project.folder, &author, approved.as_deref()).await;
        let head = collab::head(&project.folder).await;
        collab::with_store(&project.id, |s| {
            s.pending_merge = false;
            s.held_merge = result
                .as_ref()
                .is_err_and(|e| e.contains("so they were not merged"));
            if result.is_ok() {
                s.approved_merge = None;
            }
            match &result {
                Ok(()) => {
                    s.last_sync = Some(format!(
                        "Merged your partner's changes at {}",
                        chrono::Local::now().format("%H:%M")
                    ))
                }
                Err(note) => s.notes.push(SyncNote {
                    at: now_ms(),
                    text: note.clone(),
                    shown_to_agent: false,
                }),
            }
        });
        if let (Ok(()), Some(head)) = (&result, head) {
            self.send(WireMessage::GitHead { head }).await;
        }
        self.emit(Event::Collab(project.id.clone()));
    }

    /// Right before a run in `folder`: brings in the partner's pending commits, then adds to `history` (before the
    /// message the run is about) what the partner did that the agent has not seen. Nothing for an unpaired project.
    ///
    /// Hold the returned guard for the run: while one is held, a partner's commits wait for the run to end instead
    /// of being merged under the agent's feet. Dropping it (the run ended, or was stopped) lets them in.
    pub async fn before_run(
        self: &Arc<Self>,
        folder: &Path,
        history: &mut Vec<Message>,
    ) -> RunGuard {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let guard = RunGuard(self.clone());
        let Some(project) = self.projects.for_folder(folder) else {
            return guard;
        };
        self.merge_pending(&project).await;
        let partner = project.peer_display_name.as_deref().map_or_else(
            || "your partner".to_owned(),
            |n| collab::peer_text(n, 60).replace('"', "'"),
        );
        let block = collab::with_store(&project.id, |s| {
            let fresh: Vec<ActivityEntry> = s
                .peer_activity
                .iter()
                .filter(|e| e.at > s.seen_upto)
                .cloned()
                .collect();
            let notes: Vec<String> = s
                .notes
                .iter()
                .filter(|n| !n.shown_to_agent)
                .map(|n| n.text.clone())
                .collect();
            let block = collab::activity_block(&partner, &fresh, &s.my_activity, &notes);
            if block.is_some() {
                s.seen_upto = s
                    .peer_activity
                    .iter()
                    .map(|e| e.at)
                    .max()
                    .unwrap_or(s.seen_upto);
                s.notes.iter_mut().for_each(|n| n.shown_to_agent = true);
            }
            block
        });
        if let Some(text) = block {
            // Before the message this run is about, which is the last.
            let at = history.len().saturating_sub(1);
            history.insert(at, Message::new(Role::User, text));
        }
        guard
    }

    /// After a run in `folder`: records and sends what it did, commits and syncs the code, sends usage.
    #[allow(clippy::semicolon_if_nothing_returned)]
    pub async fn after_run(&self, folder: &Path, request: &str, new_messages: &[Message]) {
        let Some(project) = self.projects.for_folder(folder) else {
            return;
        };
        let author = self.my_name().await;
        let mut entry = collab::summarise_run(
            &author,
            request,
            new_messages,
            &folder.display().to_string(),
        );
        if let Ok(sha) =
            collab::commit_all(folder, &author, &format!("{author}: {}", entry.request)).await
        {
            entry.commit = sha;
        }
        // Nothing touched and nothing said: not worth telling the partner.
        if !entry.files.is_empty() || !entry.commands.is_empty() || !entry.outcome.is_empty() {
            let stored = entry.clone();
            collab::with_store(&project.id, |s| {
                s.unsent.push(stored.id.clone());
                s.my_activity.push(stored);
                collab::bounded(&mut s.my_activity);
            });
        }
        if project
            .git_remote
            .as_deref()
            .is_some_and(|r| !r.trim().is_empty())
            && entry.commit.is_some()
        {
            let result = collab::sync_remote(folder).await;
            collab::with_store(&project.id, |s| match &result {
                Ok(()) => {
                    s.last_sync = Some(format!(
                        "Pushed to the shared remote at {}",
                        chrono::Local::now().format("%H:%M")
                    ))
                }
                Err(e) => s.notes.push(SyncNote {
                    at: now_ms(),
                    text: format!(
                        "Sync with the shared remote failed: {}",
                        collab::first_line_of(e, 200)
                    ),
                    shown_to_agent: false,
                }),
            });
        }
        if matches!(self.status().await, Status::Connected { ref peer_id, .. } if *peer_id == project.peer_id)
        {
            self.flush(&project).await;
        }
        self.emit(Event::Collab(project.id));
    }
}
