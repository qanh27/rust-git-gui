//! Two panes with a divider between them that drags to resize them
//! (DESIGN.md, Pane dividers). Sizes are app-wide: every tab draws from the
//! [`Sizes`] global, and the workspace saves it to `state.json`.

use std::rc::Rc;

use gpui_kit::base::{
    InteractiveElementExt as _, ResizeHandleContext, ResizeHandleState, resize_handle,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::state::PaneSizes;
use crate::theme::{self, metrics};

/// One of the dividers people can drag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    /// Sidebar | main area.
    Sidebar,
    /// Commit list / details and diff.
    Lower,
    /// Commit details | diff.
    Details,
    /// File Status file lists | diff.
    FileLists,
    /// Staged / Unstaged.
    Staged,
}

/// How a divider sits and how far it may go.
struct Spec {
    axis: Axis,
    /// The first pane is the one with the size; otherwise the second is.
    sized_first: bool,
    /// `None` splits the room evenly.
    default: Option<f32>,
    min_sized: f32,
    min_other: f32,
}

impl Pane {
    fn spec(self) -> Spec {
        let (axis, sized_first, default, min_sized, min_other) = match self {
            Pane::Sidebar => (
                Axis::Horizontal,
                true,
                Some(f32::from(metrics::SIDEBAR_WIDTH)),
                160.,
                480.,
            ),
            Pane::Lower => (Axis::Vertical, false, Some(340.), 140., 120.),
            Pane::Details => (Axis::Horizontal, true, Some(380.), 260., 300.),
            Pane::FileLists => (Axis::Horizontal, true, Some(420.), 240., 300.),
            Pane::Staged => (Axis::Vertical, true, None, 90., 90.),
        };
        Spec {
            axis,
            sized_first,
            default,
            min_sized,
            min_other,
        }
    }

    fn slot(self, sizes: &mut PaneSizes) -> &mut Option<u32> {
        match self {
            Pane::Sidebar => &mut sizes.sidebar,
            Pane::Lower => &mut sizes.lower,
            Pane::Details => &mut sizes.details,
            Pane::FileLists => &mut sizes.file_lists,
            Pane::Staged => &mut sizes.staged,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Pane::Sidebar => "split-sidebar",
            Pane::Lower => "split-lower",
            Pane::Details => "split-details",
            Pane::FileLists => "split-file-lists",
            Pane::Staged => "split-staged",
        }
    }
}

/// The dragged sizes, read by every tab as it draws.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sizes(pub PaneSizes);

impl Global for Sizes {}

/// `size` for `pane`'s sized side, in a container `total` long: the other
/// side keeps its minimum, and when there isn't room for both the sized side
/// keeps its own.
pub fn clamp(pane: Pane, size: f32, total: f32) -> f32 {
    let spec = pane.spec();
    size.min(total - spec.min_other).max(spec.min_sized).round()
}

/// The size `pane` has been given, or its default (`None`: an even split).
fn size_of(pane: Pane, cx: &App) -> Option<f32> {
    let mut sizes = cx.try_global::<Sizes>().copied().unwrap_or_default().0;
    pane.slot(&mut sizes)
        .map(|s| s as f32)
        .or(pane.spec().default)
}

fn set_size(pane: Pane, size: Option<u32>, cx: &mut App) {
    let mut sizes = cx.try_global::<Sizes>().copied().unwrap_or_default();
    if *pane.slot(&mut sizes.0) != size {
        *pane.slot(&mut sizes.0) = size;
        cx.set_global(sizes);
    }
}

/// What a divider drag carries: which divider it is, since splits nest and
/// each one hears every drag of this type.
#[derive(Clone)]
struct SplitDrag(Pane);

impl Render for SplitDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The painted part of a divider. The pane's own 1px `rule` border is the
/// resting line, so at rest this paints nothing; engaged, a 2px cobalt line
/// covers that border and the pixel beside it.
fn appearance(handle: &ResizeHandleContext, _: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let t = theme::current(cx);
    let alpha = match handle.state() {
        ResizeHandleState::Idle => 0.,
        ResizeHandleState::Hovered => 0.5,
        ResizeHandleState::Pressed | ResizeHandleState::Dragging => 1.,
    };
    let line = Rgba {
        a: alpha,
        ..t.cobalt
    };
    let horizontal = handle.axis() == Axis::Horizontal;
    Some(
        div()
            .flex_none()
            .relative()
            .when(horizontal, |d| d.h_full().w(px(1.)))
            .when(!horizontal, |d| d.w_full().h(px(1.)))
            .child(
                div()
                    .absolute()
                    .bg(line)
                    .when(horizontal, |d| d.top_0().left(px(-1.)).h_full().w(px(2.)))
                    .when(!horizontal, |d| d.left_0().top(px(-1.)).w_full().h(px(2.))),
            )
            .into_any_element(),
    )
}

/// `first` and `second` side by side (or stacked), split by `pane`'s
/// divider. Each is laid out in a flex column that fills its side, so give
/// it `flex_1` and `min_h_0` to fill it. The split itself is `flex_1`.
pub fn split(
    pane: Pane,
    first: impl IntoElement,
    second: impl IntoElement,
    cx: &App,
) -> Stateful<Div> {
    let spec = pane.spec();
    let horizontal = spec.axis == Axis::Horizontal;
    let size = size_of(pane, cx);
    let side = || div().flex().flex_col().min_w_0().min_h_0();
    // A size saved in a bigger window gives way, down to its minimum, before
    // the other side is squeezed out.
    let sized = |d: Div| match size {
        Some(size) if horizontal => d
            .flex_none()
            .flex_shrink(1.)
            .flex_basis(px(size))
            .min_w(px(spec.min_sized)),
        Some(size) => d
            .flex_none()
            .flex_shrink(1.)
            .flex_basis(px(size))
            .min_h(px(spec.min_sized)),
        // No size yet: both sides share the room evenly.
        None => d.flex_1().flex_basis(px(0.)),
    };
    let grows = |d: Div| d.flex_1().flex_basis(px(0.));
    let (first_side, second_side) = if spec.sized_first {
        (sized(side()), grows(side()))
    } else {
        (grows(side()), sized(side()))
    };
    let handle = resize_handle::<SplitDrag, SplitDrag>((pane.id(), 0usize), spec.axis)
        .with_appearance(Rc::new(appearance))
        .on_drag(SplitDrag(pane), |drag, _, _, cx| cx.new(|_| drag.clone()))
        .on_double_click(move |_, window, cx| {
            set_size(pane, None, cx);
            window.refresh();
        });
    div()
        .id(pane.id())
        .flex_1()
        .min_w_0()
        .min_h_0()
        .flex()
        .when(!horizontal, |d| d.flex_col())
        .on_drag_move(move |event: &DragMoveEvent<SplitDrag>, window, cx| {
            if event.drag(cx).0 != pane {
                return;
            }
            let (start, total, at) = if horizontal {
                (
                    event.bounds.origin.x,
                    event.bounds.size.width,
                    event.event.position.x,
                )
            } else {
                (
                    event.bounds.origin.y,
                    event.bounds.size.height,
                    event.event.position.y,
                )
            };
            let wanted = if spec.sized_first {
                at - start
            } else {
                start + total - at
            };
            let size = clamp(pane, f32::from(wanted), f32::from(total));
            set_size(pane, Some(size as u32), cx);
            window.refresh();
        })
        .child(first_side.child(first))
        // The handle straddles the second side's leading edge, which is the
        // boundary; that side must not clip, or half the band is lost.
        .child(second_side.relative().child(second).child(handle))
}

#[cfg(test)]
mod tests {
    use super::{Pane, Sizes, clamp, split};
    use crate::state::PaneSizes;
    use gpui_kit::{
        Context, IntoElement, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, ParentElement,
        Render, Styled, TestAppContext, VisualTestContext, Window, div, point, px,
    };

    #[test]
    fn a_drag_keeps_both_minimums() {
        // Within range: as asked, to the whole pixel.
        assert_eq!(clamp(Pane::Sidebar, 300.4, 1200.), 300.);
        // Too small: the sidebar keeps 160.
        assert_eq!(clamp(Pane::Sidebar, 40., 1200.), 160.);
        // Too big: the main area keeps 480.
        assert_eq!(clamp(Pane::Sidebar, 1000., 1200.), 720.);
        // A window too small for both: the sized side keeps its minimum.
        assert_eq!(clamp(Pane::Sidebar, 300., 500.), 160.);
    }

    /// A sidebar split 1000px wide, as the repository view uses it.
    struct Harness;

    impl Render for Harness {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(1000.)).h(px(400.)).flex().child(split(
                Pane::Sidebar,
                div().flex_1(),
                div().flex_1(),
                cx,
            ))
        }
    }

    fn sidebar(cx: &mut VisualTestContext) -> Option<u32> {
        cx.update(|_, cx| {
            cx.try_global::<Sizes>()
                .copied()
                .unwrap_or_default()
                .0
                .sidebar
        })
    }

    #[gpui_kit::test]
    fn dragging_the_divider_resizes_and_a_double_click_resets(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Harness);
        cx.update(|_, cx| cx.set_global(Sizes(PaneSizes::default())));
        let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));
        let y = px(200.);
        let press = |cx: &mut VisualTestContext, x, click_count| {
            cx.simulate_event(MouseDownEvent {
                position: point(x, y),
                modifiers: Modifiers::default(),
                button: MouseButton::Left,
                click_count,
                first_mouse: false,
            })
        };
        let release = |cx: &mut VisualTestContext, x, click_count| {
            cx.simulate_event(MouseUpEvent {
                position: point(x, y),
                modifiers: Modifiers::default(),
                button: MouseButton::Left,
                click_count,
            })
        };
        draw(cx);

        // The default sidebar is 232px: the divider is there.
        cx.simulate_mouse_move(point(px(232.), y), None, Modifiers::default());
        draw(cx);
        press(cx, px(232.), 1);
        draw(cx);
        for x in [px(250.), px(300.)] {
            cx.simulate_mouse_move(point(x, y), Some(MouseButton::Left), Modifiers::default());
            draw(cx);
        }
        release(cx, px(300.), 1);
        draw(cx);
        assert_eq!(sidebar(cx), Some(300), "dragged to 300px");

        // Dragged far left, it stops at its minimum.
        press(cx, px(300.), 1);
        draw(cx);
        for x in [px(280.), px(20.)] {
            cx.simulate_mouse_move(point(x, y), Some(MouseButton::Left), Modifiers::default());
            draw(cx);
        }
        release(cx, px(20.), 1);
        draw(cx);
        assert_eq!(sidebar(cx), Some(160), "kept its minimum");

        // A double click on the divider puts the default back.
        cx.simulate_mouse_move(point(px(160.), y), None, Modifiers::default());
        draw(cx);
        for click_count in [1, 2] {
            press(cx, px(160.), click_count);
            draw(cx);
            release(cx, px(160.), click_count);
            draw(cx);
        }
        assert_eq!(sidebar(cx), None, "back to the default");
    }
}
