//! The usage graphs on the server overview and dashboard.
use leptos::prelude::*;

#[component]
pub fn AreaGraph(
    #[prop(into)] values: Signal<Vec<f64>>,
    /// Milliseconds since 1970, one per value.
    #[prop(into)] timestamps: Signal<Vec<f64>>,
    #[prop(into)] time_range_seconds: Signal<f64>,
    #[prop(into)] max: Signal<f64>,
    #[prop(into)] label: String,
    format_tick: Callback<f64, String>,
    #[prop(into)] current_value: Signal<Option<String>>,
) -> impl IntoView {
    const WIDTH: f64 = 480.0;
    const HEIGHT: f64 = 150.0;
    const LEFT: f64 = 58.0;
    const RIGHT: f64 = 16.0;
    const TOP: f64 = 12.0;
    const BOTTOM: f64 = 26.0;
    let gradient = format!("graph-{}", label.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-"));
    let name = label.clone();
    let aria = label.clone();
    let chart = move || {
        let (values, times) = (values.get(), timestamps.get());
        let (range, max) = (time_range_seconds.get(), max.get());
        let end = js_sys::Date::now();
        let duration = range * 1000.0;
        let ceiling = if max.is_finite() && max > 0.0 { max } else { 1.0 };
        let x = move |t: f64| LEFT + (t - (end - duration)) / duration * (WIDTH - LEFT - RIGHT);
        let y = move |v: f64| TOP + (HEIGHT - TOP - BOTTOM) * (1.0 - v.min(ceiling) / ceiling);
        let samples: Vec<(f64, f64)> = times.iter().zip(&values)
            .filter(|(t, v)| v.is_finite() && **t >= end - duration && **t <= end)
            .map(|(t, v)| (*t, v.max(0.0))).collect();
        let points = samples.iter().map(|(t, v)| format!("{:.1},{:.1}", x(*t), y(*v))).collect::<Vec<_>>().join(" ");
        let first = samples.first().copied();
        let last = samples.last().copied();
        let lines = [0.0, 0.5, 1.0].into_iter().map(|f| {
            let at = y(f * ceiling);
            view! {
                <g>
                    <line x1=LEFT x2=WIDTH - RIGHT y1=at y2=at stroke="#292929" stroke-dasharray="3 5" />
                    <text x=LEFT - 10.0 y=at + 4.0 text-anchor="end">{format_tick.run(f * ceiling)}</text>
                </g>
            }
        }).collect_view();
        let area = (samples.len() > 1).then(|| {
            let (first, last) = (first.unwrap_or_default(), last.unwrap_or_default());
            view! {
                <polygon points=format!("{},{} {points} {},{}", x(first.0), y(0.0), x(last.0), y(0.0)) fill=format!("url(#{gradient})") />
                <polyline points=points.clone() fill="none" stroke="#2ef2a2" stroke-width="2" stroke-linejoin="round" vector-effect="non-scaling-stroke" />
            }
        });
        view! {
            <defs>
                <linearGradient id=gradient.clone() x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0%" stop-color="#2ef2a2" stop-opacity=".18" />
                    <stop offset="100%" stop-color="#2ef2a2" stop-opacity="0" />
                </linearGradient>
            </defs>
            {lines}
            {area}
            {last.map(|(t, v)| view! { <circle cx=x(t) cy=y(v) r="3" fill="#2ef2a2"><title>{format_tick.run(v)}</title></circle> })}
            {last.is_none().then(|| view! { <text x=WIDTH / 2.0 y=HEIGHT / 2.0 text-anchor="middle">"Collecting live samples…"</text> })}
            <text x=LEFT y=HEIGHT - 4.0>{format!("{} min ago", range / 60.0)}</text>
            <text x=WIDTH - RIGHT y=HEIGHT - 4.0 text-anchor="end">"Now"</text>
        }
    };
    view! {
        <section class="activity-chart" aria-label=format!("{label} history")>
            <div class="activity-chart-heading"><h3>{name}</h3><strong>{move || current_value.get().unwrap_or_else(|| "Waiting for data".into())}</strong></div>
            <svg viewBox=format!("0 0 {WIDTH} {HEIGHT}") role="img"
                aria-label=move || format!("{aria}: {}, last {} minutes", current_value.get().unwrap_or_else(|| "collecting data".into()), time_range_seconds.get() / 60.0)>
                {chart}
            </svg>
        </section>
    }
}
