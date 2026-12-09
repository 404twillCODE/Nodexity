//! The small history graph in the overview's number panels.
use leptos::prelude::*;

/// A top for the graph that sits a little above the highest reading, so small use still shows.
fn ceiling(peak: f64, floor: f64, max: f64) -> f64 {
    (peak * 1.3).max(floor).min(max)
}

#[component]
pub fn Spark(
    #[prop(into)] values: Signal<Vec<f64>>,
    /// Milliseconds since 1970, one per value.
    #[prop(into)] timestamps: Signal<Vec<f64>>,
    #[prop(into)] time_range_seconds: Signal<f64>,
    /// The most there can be.
    #[prop(into)] max: Signal<f64>,
    /// The graph never zooms in further than this.
    floor: f64,
    color: &'static str,
) -> impl IntoView {
    let paths = move || {
        let (values, times) = (values.get(), timestamps.get());
        let end = *times.last()?;
        let start = (end - time_range_seconds.get() * 1000.0).max(*times.first()?);
        let seen: Vec<(f64, f64)> = times.iter().zip(&values)
            .filter(|(t, v)| v.is_finite() && **t >= start)
            .map(|(t, v)| (*t, *v))
            .collect();
        let top = ceiling(seen.iter().fold(0.0, |m, s| m.max(s.1)), floor, max.get().max(floor));
        // The history fills the width from the first reading, and squeezes up until the whole
        // range is there. After that the oldest readings leave on the left.
        let span = (end - start).max(1.0);
        let y = |v: f64| 38.0 - v.clamp(0.0, top) / top * 34.0;
        let mut points: Vec<(f64, f64)> = seen.iter().map(|(t, v)| ((t - start) / span * 200.0, y(*v))).collect();
        if points.len() == 1 {
            points = vec![(0.0, points[0].1), (200.0, points[0].1)];
        }
        let line = points.iter().map(|(x, y)| format!("{x:.1} {y:.1}")).collect::<Vec<_>>().join(" L");
        Some(view! {
            <path d=format!("M{line} L200 40 L0 40Z") fill=color opacity=".18" />
            <path d=format!("M{line}") fill="none" stroke=color stroke-width="2" vector-effect="non-scaling-stroke" />
        })
    };
    view! {
        <svg class="spark" viewBox="0 0 200 40" preserveAspectRatio="none" aria-hidden="true">{paths}</svg>
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn small_use_is_not_drawn_flat_and_the_top_never_passes_the_most() {
        assert_eq!(super::ceiling(1.0, 2.0, 100.0), 2.0);
        assert_eq!(super::ceiling(90.0, 2.0, 100.0), 100.0);
    }
}
