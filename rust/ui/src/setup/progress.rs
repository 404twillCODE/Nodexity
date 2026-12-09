use leptos::prelude::*;

const STEPS: [&str; 4] = ["Save preferences", "Prepare server", "Configure server", "Open dashboard"];

#[component]
pub fn SetupProgress(#[prop(optional)] startup: bool, #[prop(into)] status: Signal<String>, #[prop(into)] title: String) -> impl IntoView {
    let animated = if super::reduced_motion() { "" } else { "progress-emblem-animated" };
    let stage = Memo::new(move |_| {
        let text = status.get().to_lowercase();
        let has = |word: &str| text.contains(word);
        if has("opening") {
            3
        } else if has("installing") || has("starting") {
            2
        } else if has("download") || has("port") {
            1
        } else {
            0
        }
    });
    view! {
        <section class="setup-progress-card" aria-label=if startup { "Opening Nodexity" } else { "Finishing setup" }>
            <div class="progress-brand"><img src="/art/logo.png" alt="" />" NODEXITY"</div>
            <div class=format!("progress-emblem {animated}")><svg viewBox="0 0 32 32" fill="none" stroke="currentColor" stroke-width="1.3" aria-hidden="true"><path d="m16 3 12 7v13l-12 7-12-7V10Zm0 14v13M4 10l12 7 12-7M10 6l12 7" /></svg></div>
            <span class="progress-eyebrow">{if startup { "YOUR WORKSPACE" } else { "THE LAST STEP" }}</span>
            <h1>{title}</h1>
            <p class="progress-description">{if startup { "Getting everything ready for you." } else { "We’re preparing your workspace. Your dashboard will open as soon as it’s ready." }}</p>
            <div class="progress-current" role="status" aria-live="polite">
                <span class="progress-activity"></span>
                {move || view! { <span class="progress-status-in">{status.get()}</span> }}
            </div>
            {(!startup).then(|| view! {
                <ol class="progress-pipeline" aria-label="Setup progress">
                    {STEPS.into_iter().enumerate().map(|(index, step)| view! {
                        <li class=move || if index < stage.get() { "is-done" } else if index == stage.get() { "is-active" } else { "" }
                            aria-current=move || (index == stage.get()).then_some("step")>
                            <span>{move || if index < stage.get() { "✓".to_string() } else { format!("0{}", index + 1) }}</span>
                            {step}
                        </li>
                    }).collect_view()}
                </ol>
            })}
            <p class="progress-footnote">{if startup { "Local-first. Built for your worlds." } else { "Downloads may take a few minutes. Keep Nodexity open." }}</p>
        </section>
    }
}
