//! The plotter beside the shell. What is drawn, and between which values, is decided in
//! `thonny_app::plot`; the lines are stretched to the panel, the captions are ordinary text.

use leptos::prelude::*;
use thonny_app::CommandId;
use thonny_app::plot::{LINES, Picture, Plot};

use crate::ide::Ide;

/// The colours repeat after ten series and the dashes after four, so that colour is not the only
/// thing that tells two series apart.
fn series_class(series: usize) -> String {
    format!("plot-series series-{} dash-{}", series % 10, series % 4)
}

/// A share of the plot as a coordinate of its drawing, which is 100 wide and high.
fn place(share: f64) -> f64 {
    // Far outside the drawing is as good as just outside, and stays a number a browser accepts.
    (share * 100.0).clamp(-1000.0, 1000.0)
}

fn lines(picture: &Picture) -> impl IntoView + use<> {
    let guides = picture
        .ticks
        .iter()
        .map(|(value, _)| {
            let down = place(picture.down(*value));
            view! { <line class="plot-guide" x1="0" x2="100" y1=down y2=down></line> }
        })
        .collect_view();
    let series = picture
        .series
        .iter()
        .enumerate()
        .flat_map(|(series, segments)| segments.iter().map(move |segment| (series, segment)))
        .map(|(series, segment)| {
            let points = segment
                .values
                .iter()
                .enumerate()
                .map(|(at, value)| {
                    let across = place(Picture::across(segment.start + at));
                    format!("{across:.3},{:.3}", place(picture.down(*value)))
                })
                .collect::<Vec<_>>()
                .join(" ");
            view! { <polyline class=series_class(series) points=points></polyline> }
        })
        .collect_view();
    view! {
        <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">
            {guides}
            {series}
        </svg>
    }
}

/// The text of the newest lines, with the mark of each series where its number stands.
fn legend(parts: &[String]) -> impl IntoView + use<> {
    parts
        .iter()
        .enumerate()
        .map(|(at, part)| {
            let mark = at.checked_sub(1).map(|series| {
                view! {
                    <svg class="plot-mark" viewBox="0 0 20 6" aria-hidden="true">
                        <line class=series_class(series) x1="0" x2="20" y1="3" y2="3"></line>
                    </svg>
                }
            });
            view! {
                {mark}
                <span>{part.clone()}</span>
            }
        })
        .collect_view()
}

#[component]
pub fn Plotter(ide: Ide) -> impl IntoView {
    let plot = StoredValue::new(Plot::default());
    let picture = RwSignal::new(Picture::default());
    let refit = RwSignal::new(0u32);

    Effect::new(move |_| {
        refit.track();
        let newest = ide.shell.with(|log| log.program_lines(LINES));
        if let Some(next) = plot.try_update_value(|plot| plot.update(&newest)) {
            picture.set(next);
        }
    });

    let empty = move || picture.with(|picture| picture.series.is_empty());
    let ticks = move || {
        picture.with(|picture| {
            picture
                .ticks
                .iter()
                .map(|(value, caption)| {
                    let top = format!("top: {:.3}%", place(picture.down(*value)));
                    view! { <span style=top>{caption.clone()}</span> }
                })
                .collect_view()
        })
    };
    let fit_label = move || ide.text("Fit the range to the values in view");
    let close_label = move || format!("{}: {}", ide.text("Close"), ide.text("Plotter"));
    view! {
        <div class="plotter" role="group" aria-label=move || ide.text("Plotter")>
            <button
                type="button"
                class="plot-area"
                aria-label=fit_label
                title=fit_label
                class:empty=empty
                on:click=move |_| {
                    plot.update_value(Plot::reset);
                    refit.update(|times| *times = times.wrapping_add(1));
                }
            >
                <span class="plot-frame">
                    {move || picture.with(lines)} <span class="plot-ticks" aria-hidden="true">{ticks}</span>
                </span>
            </button>
            <button
                type="button"
                class="plot-close"
                aria-label=close_label
                title=close_label
                on:click=move |_| ide.execute(CommandId::TogglePlotter)
            >
                "×"
            </button>
            {move || {
                empty()
                    .then(|| view! {
                        <p class="plot-info">
                            {move || ide.text("Plotter visualizes series of numbers printed to the Shell.")}
                        </p>
                    })
            }}
            <div class="plot-legend">
                {move || picture.with(|picture| (!picture.series.is_empty()).then(|| legend(&picture.legend)))}
            </div>
        </div>
    }
}
