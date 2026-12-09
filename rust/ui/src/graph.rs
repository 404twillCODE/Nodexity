//! The small history graph in the overview's number panels.
use leptos::prelude::*;

#[component]
pub fn Spark(
    #[prop(into)] values: Signal<Vec<f64>>,
    /// Milliseconds since 1970, one per value.
    #[prop(into)] timestamps: Signal<Vec<f64>>,
    #[prop(into)] time_range_seconds: Signal<f64>,
    #[prop(into)] max: Signal<f64>,
    color: &'static str,
) -> impl IntoView {
    let paths = move || {
        let (values, times) = (values.get(), timestamps.get());
        let end = js_sys::Date::now();
        // Until there is a full range of history, what there is fills the width.
        let held = times.first().map_or(0.0, |first| end - first);
        let duration = (time_range_seconds.get() * 1000.0).min(held.max(20_000.0));
        let ceiling = Some(max.get()).filter(|m| m.is_finite() && *m > 0.0).unwrap_or(1.0);
        let points: Vec<(f64, f64)> = times.iter().zip(&values)
            .filter(|(t, v)| v.is_finite() && **t >= end - duration && **t <= end)
            .map(|(t, v)| ((*t - (end - duration)) / duration * 200.0, 38.0 - v.clamp(0.0, ceiling) / ceiling * 36.0))
            .collect();
        let (first, last) = (points.first()?.0, points.last()?.0);
        let line = points.iter().map(|(x, y)| format!("{x:.1} {y:.1}")).collect::<Vec<_>>().join(" L");
        Some(view! {
            <path d=format!("M{line} L{last:.1} 40 L{first:.1} 40Z") fill=color opacity=".18" />
            <path d=format!("M{line}") fill="none" stroke=color stroke-width="2" vector-effect="non-scaling-stroke" />
        })
    };
    view! {
        <svg class="spark" viewBox="0 0 200 40" preserveAspectRatio="none" aria-hidden="true">{paths}</svg>
    }
}
