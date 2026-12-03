//! The turtle panel: a canvas that is drawn again from the whole drawing after changes.

use std::f64::consts::TAU;

use leptos::html;
use leptos::prelude::*;
use thonny_app::drawing::Drawing;
use thonny_protocol::{Draw, TurtleLook};
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::ide::Ide;

#[component]
pub fn Turtle(ide: Ide) -> impl IntoView {
    let canvas: NodeRef<html::Canvas> = NodeRef::new();
    // Counts size changes of the canvas, so that it is drawn again.
    let resized = RwSignal::new(0_u32);
    let observer = StoredValue::new_local(None);

    Effect::new(move |_| {
        let Some(canvas) = canvas.get() else { return };
        let changed = Closure::<dyn Fn()>::new(move || {
            // The panel may be gone by the time the browser reports.
            let _ = resized.try_update(|count| *count = count.wrapping_add(1));
        });
        if let Ok(watching) = web_sys::ResizeObserver::new(changed.as_ref().unchecked_ref()) {
            watching.observe(&canvas);
            observer.set_value(Some((watching, changed)));
        }
    });
    on_cleanup(move || {
        observer.try_update_value(|observer| {
            if let Some((watching, _)) = observer.take() {
                watching.disconnect();
            }
        });
    });

    Effect::new(move |_| {
        resized.track();
        if let Some(canvas) = canvas.get() {
            ide.drawing.with(|drawing| paint(&canvas, drawing));
        }
    });

    view! {
        <div class="turtle-paper">
            <canvas node_ref=canvas role="img" aria-label=move || ide.text("Turtle graphics")></canvas>
        </div>
    }
}

fn paint(canvas: &HtmlCanvasElement, drawing: &Drawing) {
    let (width, height) = (f64::from(canvas.client_width()), f64::from(canvas.client_height()));
    let ratio = window().device_pixel_ratio();
    // Setting a size makes the browser allocate the picture anew, so only when it changed. A turtle
    // program repaints many times a second.
    let (device_width, device_height) = ((width * ratio) as u32, (height * ratio) as u32);
    if canvas.width() != device_width {
        canvas.set_width(device_width);
    }
    if canvas.height() != device_height {
        canvas.set_height(device_height);
    }
    let context = canvas.get_context("2d").ok().flatten();
    let Some(context) = context.and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok()) else {
        return;
    };
    // Set rather than multiplied: the context keeps its state from the last painting.
    let _ = context.set_transform(ratio, 0.0, 0.0, ratio, 0.0, 0.0);

    // Paper is white in both themes, because programs assume it. This also covers the last painting.
    context.set_fill_style_str("white");
    context.fill_rect(0.0, 0.0, width, height);
    if let Some(color) = drawing.background() {
        context.set_fill_style_str(color);
        context.fill_rect(0.0, 0.0, width, height);
    }

    let scale = drawing.scale(width / 2.0 - 12.0, height / 2.0 - 12.0);
    let place = |point: &[f64; 2]| (width / 2.0 + point[0] * scale, height / 2.0 - point[1] * scale);
    context.set_line_cap("round");
    context.set_line_join("round");
    for shape in drawing.shapes() {
        match shape {
            Draw::Line { from, to, color, width, .. } => {
                context.begin_path();
                let (x, y) = place(from);
                context.move_to(x, y);
                let (x, y) = place(to);
                context.line_to(x, y);
                context.set_line_width((width * scale).max(0.5));
                context.set_stroke_style_str(color);
                context.stroke();
            }
            Draw::Dot { at, size, color, .. } => {
                let (x, y) = place(at);
                context.begin_path();
                let _ = context.arc(x, y, size * scale / 2.0, 0.0, TAU);
                context.set_fill_style_str(color);
                context.fill();
            }
            Draw::Fill { points, color, .. } => {
                context.begin_path();
                for point in points {
                    let (x, y) = place(point);
                    context.line_to(x, y);
                }
                context.close_path();
                context.set_fill_style_str(color);
                context.fill_with_canvas_winding_rule(web_sys::CanvasWindingRule::Evenodd);
            }
            Draw::Text { at, text, color, family, size, bold, italic, align, .. } => {
                let (x, y) = place(at);
                // A point is 4/3 of a CSS pixel. The family is a name, never a piece of CSS.
                let family: String = family.chars().filter(|c| c.is_alphanumeric() || " -".contains(*c)).collect();
                context.set_font(&format!(
                    "{} {} {}px \"{family}\", sans-serif",
                    if *italic { "italic" } else { "normal" },
                    if *bold { "bold" } else { "normal" },
                    size * 4.0 / 3.0 * scale,
                ));
                context.set_text_align(align);
                context.set_fill_style_str(color);
                for (number, line) in text.split('\n').rev().enumerate() {
                    let _ = context.fill_text(line, x, y - number as f64 * size * 1.6 * scale);
                }
            }
            Draw::Stamp { look, .. } => paint_turtle(&context, look, place(&look.at)),
            _ => {}
        }
    }
    for look in drawing.visible_turtles() {
        paint_turtle(&context, look, place(&look.at));
    }
}

/// The pointer, always at the same size on screen. Points face east, y upwards.
fn paint_turtle(context: &CanvasRenderingContext2d, look: &TurtleLook, (x, y): (f64, f64)) {
    context.save();
    let _ = context.translate(x, y);
    let _ = context.rotate(-look.heading.to_radians());
    let size = look.size.clamp(0.1, 20.0);
    let _ = context.scale(size, size);
    context.set_fill_style_str(&look.fill);
    context.set_stroke_style_str(&look.color);
    context.set_line_width(1.5 / size);
    let polygon = |points: &[(f64, f64)]| {
        context.begin_path();
        for &(x, y) in points {
            context.line_to(x, y);
        }
        context.close_path();
        context.fill();
        context.stroke();
    };
    let circle = |x: f64, y: f64, radius: f64| {
        context.begin_path();
        let _ = context.arc(x, y, radius, 0.0, TAU);
        context.fill();
        context.stroke();
    };
    match look.shape.as_str() {
        "circle" => circle(0.0, 0.0, 10.0),
        "square" => polygon(&[(-10.0, -10.0), (10.0, -10.0), (10.0, 10.0), (-10.0, 10.0)]),
        "triangle" => polygon(&[(11.5, 0.0), (-5.8, -10.0), (-5.8, 10.0)]),
        "turtle" => {
            for (x, y) in [(5.0, -8.0), (5.0, 8.0), (-7.0, -7.0), (-7.0, 7.0)] {
                circle(x, y, 3.0);
            }
            circle(10.0, 0.0, 4.0);
            circle(-0.5, 0.0, 8.5);
        }
        "arrow" => polygon(&[(10.0, 0.0), (0.0, -10.0), (0.0, 10.0)]),
        // "classic": the narrow arrow, with its tip where the turtle is.
        _ => polygon(&[(0.0, 0.0), (-9.0, -5.0), (-7.0, 0.0), (-9.0, 5.0)]),
    }
    context.restore();
}
