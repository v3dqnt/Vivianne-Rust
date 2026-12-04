//! The view that plays a mini character's loop; ask for one with [`CharacterView::new`] wherever an agent needs a
//! face. The characters are drawn by `host/src/characters`.

// What every screen stands on is in `ui-base`; the names stay as they were, so `crate::theme` still reads.
pub(crate) use vivianne_ui_base::{backend, motion, theme};

use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div, img, px};
pub use vivianne_ui_base::characters::{ANIMATIONS, Frames, NAMES, ensure};

/// A character playing one animation, `size` points square. Draws nothing until its pictures are ready.
pub struct CharacterView {
    frames: Option<Frames>,
    at: usize,
    /// Drawn since the last step; a view nobody drew (its page closed or scrolled away) stops playing.
    seen: bool,
    size: f32,
    problem: Option<String>,
}

impl CharacterView {
    /// One tick of the loop: whether to keep playing. It plays once round and rests on the first picture, and stops
    /// early when nobody drew it since the last tick.
    fn step(&mut self, count: usize) -> bool {
        if !std::mem::take(&mut self.seen) {
            return false;
        }
        self.at = (self.at + 1) % count;
        self.at != 0
    }

    pub fn new(name: &str, animation: &str, size: f32, cx: &mut Context<Self>) -> Self {
        let (name, animation) = (name.to_owned(), animation.to_owned());
        cx.spawn(async move |this, cx| {
            let Some(done) = crate::backend::spawn(async move {
                tokio::task::spawn_blocking(move || ensure(&name, &animation))
                    .await
                    .map_err(|e| e.to_string())
                    .and_then(|r| r)
            }) else {
                return;
            };
            let frames = match done.await {
                Ok(Ok(frames)) => frames,
                Ok(Err(e)) => {
                    let _ = this.update(cx, |v, cx| {
                        v.problem = Some(e);
                        cx.notify();
                    });
                    return;
                }
                Err(_) => return,
            };
            let (count, ms) = (frames.paths.len(), frames.ms.max(40));
            if this
                .update(cx, |v, cx| {
                    v.frames = Some(frames);
                    cx.notify();
                })
                .is_err()
            {
                return;
            }
            // Many loops are one picture (a held pose): nothing to play.
            // Reduced motion: the first picture, still.
            if count < 2 || crate::motion::reduced() {
                return;
            }
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(ms))
                    .await;
                let keep = this
                    .update(cx, |v, cx| {
                        let keep = v.step(count);
                        if v.at == 0 || keep {
                            cx.notify();
                        }
                        keep
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        })
        .detach();
        Self {
            frames: None,
            at: 0,
            seen: false,
            size,
            problem: None,
        }
    }
}

impl Render for CharacterView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        self.seen = true;
        let holder = div().size(px(self.size)).flex_none();
        match (&self.frames, &self.problem) {
            (Some(frames), _) => {
                holder.child(img(frames.paths[self.at % frames.paths.len()].clone()).size_full())
            }
            (None, Some(why)) => holder.child(
                div()
                    .text_size(vivianne_ui_base::theme::rem(10.0))
                    .text_color(crate::theme::color(crate::theme::palette().danger))
                    .child(why.clone()),
            ),
            (None, None) => holder,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_plays_once_round_then_rests_and_stops_when_unseen() {
        let mut view = CharacterView {
            frames: None,
            at: 0,
            seen: true,
            size: 10.0,
            problem: None,
        };
        assert!(view.step(3));
        view.seen = true;
        assert!(view.step(3));
        assert_eq!(view.at, 2);
        view.seen = true;
        assert!(!view.step(3), "one cycle, then it rests");
        assert_eq!(view.at, 0);
        view.seen = false;
        assert!(!view.step(3), "nobody drew it, so it stops");
        assert_eq!(view.at, 0);
    }
}
