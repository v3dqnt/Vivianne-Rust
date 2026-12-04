//! A caret that glides to where the next character goes: the app owner's "smooth caret input", ported. Two
//! pixels wide, nine tenths of the font size tall, in the caret colour, solid (no blink), gone while text is
//! selected, on a spring of stiffness 500, damping 30 and mass 0.5. It glides along a line and jumps between
//! lines, so a wrapped box doesn't sweep it back across the whole width.
//!
//! The text engine draws its own caret too faint to see (it reads a fully clear colour as none given and uses
//! the text colour); this is a sibling element painted after the text, at the position the engine publishes
//! while it lays the text out.

use std::time::Duration;

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, EntityId, Global, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, LayoutId, Pixels, Position, Style, Window, fill, point, px,
    size,
};
use gpui_base::motion::{Spring, spring};

use super::state::{CaretFacts, TextInputState};

const WIDTH: Pixels = px(2.);
const HEIGHT_EM: f32 = 0.9;
/// Two rows closer than this are the same one: text positions are fractional.
const SAME_ROW: f32 = 0.5;

/// Stiffness 500, damping 30, mass 0.5, as the period and damping ratio this spring is told by: the period is
/// a full turn over √(500 / 0.5), the ratio 30 / (2 √(500 × 0.5)). It settles within a quarter of a pixel.
fn glide() -> Spring {
    Spring::new(Duration::from_micros(198_692))
        .with_damping(0.948_683)
        .with_epsilon(0.25)
}

pub(super) struct SmoothCaret {
    state: TextInputState,
    color: Hsla,
}

impl SmoothCaret {
    pub fn new(state: TextInputState, color: Hsla) -> Self {
        Self { state, color }
    }

    /// Where the caret is this frame and what it is clipped to; `None` while it isn't shown.
    fn place(&self, window: &mut Window, cx: &mut App) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
        let CaretFacts {
            focus,
            disabled,
            selected,
            geometry,
        } = self.state.caret_facts(cx);
        // Without the keyboard nothing is kept, so the caret appears in place when it comes back.
        if disabled || !focus.is_focused(window) || !window.is_window_active() {
            return None;
        }
        let geometry = geometry?;
        let (caret, scroll, area) = (
            geometry.cursor_bounds(),
            geometry.scroll_offset(),
            geometry.input_bounds(),
        );
        // In the text's own coordinates, so scrolling carries the caret with the text instead of springing it.
        let along = f32::from(caret.origin.x - area.origin.x - scroll.x);
        let row = f32::from(caret.origin.y - area.origin.y);
        let id = self.state.entity_id();
        let last_row = window.use_keyed_state(("smooth-caret-row", id), cx, |_, _| row);
        let same_row = (*last_row.read(cx) - row).abs() < SAME_ROW;
        last_row.update(cx, |last, _| *last = row);
        let along = spring(
            ElementId::from(("smooth-caret-x", id)),
            along,
            glide().with_travel(same_row),
            window,
            cx,
        );
        if selected {
            return None;
        }
        let scale = window.scale_factor();
        let x = area.origin.x + scroll.x + px(along);
        let x = px((f32::from(x) * scale).round() / scale);
        let font = window.text_style().font_size.to_pixels(window.rem_size());
        let height = font * HEIGHT_EM;
        let y = caret.origin.y + scroll.y + (caret.size.height - height) / 2.;
        // Room for the caret itself past either end of the text.
        let clip = Bounds::new(
            point(area.origin.x - WIDTH, area.origin.y),
            size(area.size.width + WIDTH * 2., area.size.height),
        );
        Some((Bounds::new(point(x, y), size(WIDTH, height)), clip))
    }
}

impl IntoElement for SmoothCaret {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for SmoothCaret {
    type RequestLayoutState = ();
    type PrepaintState = Option<(Bounds<Pixels>, Bounds<Pixels>)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        // Out of the row's way: it takes no room and no gap.
        let style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    // Placed here, after the text element before it has laid out and published where its caret is.
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.place(window, cx)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        placed: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some((caret, clip)) = *placed else {
            return;
        };
        window.with_content_mask(Some(ContentMask { bounds: clip }), |window| {
            window.paint_quad(fill(caret, self.color));
        });
        cx.default_global::<Drawn>().0 = Some((self.state.entity_id(), caret));
    }
}

/// The caret drawn last, for tests: which input, and where.
#[derive(Default)]
struct Drawn(Option<(EntityId, Bounds<Pixels>)>);

impl Global for Drawn {}

/// Takes the record of the smooth caret painted since the last call.
#[doc(hidden)]
pub fn take_drawn_caret(cx: &mut App) -> Option<Bounds<Pixels>> {
    cx.default_global::<Drawn>().0.take().map(|(_, bounds)| bounds)
}
