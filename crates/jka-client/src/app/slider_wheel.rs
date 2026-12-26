//! Mouse wheel on the egui sliders (Studio, editors, companion windows):
//! dragging a slider selects it, and the wheel then changes it while the
//! pointer is on it. Steps go in as accessibility requests, which egui sliders
//! already answer, so no slider needs its own code and keyboard focus stays put.
use egui::accesskit::{Action, ActionRequest, TreeId};
use egui::{Context, Event, Id, MouseWheelUnit, PlatformOutput, PointerButton, RawInput, WidgetType};

#[derive(Clone, Copy, Default)]
struct Selected {
    slider: Option<Id>,
    /// Part of a notch from a fine-grained wheel.
    rest: f32,
}

fn key() -> Id {
    Id::new("slider_wheel")
}

/// Before the frame: turn wheel events over the selected slider into steps.
pub(super) fn begin(ctx: &Context, raw: &mut RawInput) {
    let mut state = ctx.data(|d| d.get_temp::<Selected>(key())).unwrap_or_default();
    let Some(slider) = state.slider else { return };
    let rect = ctx.read_response(slider).map(|response| response.interact_rect);
    let mut pointer = ctx.pointer_latest_pos();
    let mut steps = 0.0;
    raw.events.retain(|event| {
        let over = |at: Option<egui::Pos2>| rect.zip(at).is_some_and(|(rect, at)| rect.contains(at));
        match event {
            Event::PointerMoved(at) => pointer = Some(*at),
            Event::PointerButton { pos, pressed: true, button: PointerButton::Primary, .. } if !over(Some(*pos)) => {
                state = Selected::default();
            }
            Event::MouseWheel { unit, delta, modifiers, .. }
                if state.slider.is_some() && !modifiers.any() && over(pointer) =>
            {
                steps += delta.y * match unit {
                    MouseWheelUnit::Line => 1.0,
                    MouseWheelUnit::Point => 1.0 / 40.0,
                    MouseWheelUnit::Page => 3.0,
                };
                return false;
            }
            _ => {}
        }
        true
    });
    if state.slider.is_some() {
        state.rest += steps;
        let whole = state.rest.trunc();
        state.rest -= whole;
        let action = if whole > 0.0 { Action::Increment } else { Action::Decrement };
        for _ in 0..whole.abs().min(20.0) as usize {
            raw.events.push(Event::AccessKitActionRequest(ActionRequest {
                action,
                target_tree: TreeId::ROOT,
                target_node: slider.accesskit_id(),
                data: None,
            }));
        }
    }
    ctx.data_mut(|d| d.insert_temp(key(), state));
}

/// Inside the frame, after the windows: mark the selected slider.
pub(super) fn outline(ctx: &Context) {
    let selected = ctx.data(|d| d.get_temp::<Selected>(key())).and_then(|state| state.slider);
    if let Some(response) = selected.and_then(|slider| ctx.read_response(slider)) {
        let color = ctx.global_style().visuals.selection.stroke.color;
        ctx.layer_painter(response.layer_id).with_clip_rect(response.interact_rect.expand(3.0)).rect_stroke(
            response.rect.expand(2.0), 3.0, egui::Stroke::new(1.0, color), egui::StrokeKind::Outside);
    }
}

/// After the frame: a slider that changed while held becomes the selected one.
pub(super) fn end(ctx: &Context, output: &PlatformOutput) {
    let changed = output.events.iter().any(|event| {
        matches!(event, egui::output::OutputEvent::ValueChanged(info) if info.typ == WidgetType::Slider)
    });
    if let Some(slider) = ctx.dragged_id().filter(|_| changed) {
        ctx.data_mut(|d| d.insert_temp(key(), Selected { slider: Some(slider), rest: 0.0 }));
    }
}
