use leptos::{ev, prelude::*};
use std::time::Duration;

/// Text and the moment (ms) each line appears.
const LINES: [(&str, u64); 7] = [
    ("Nodexity Server Manager", 0),
    ("> Initializing core systems...", 500),
    ("> Server Manager... OK", 1100),
    ("> Process Controller... OK", 1700),
    ("> Console Interface... OK", 2300),
    ("> File System... OK", 2900),
    ("System ready.", 3500),
];

#[component]
pub fn BootSequence(on_complete: Callback<()>) -> impl IntoView {
    let shown = RwSignal::new(0usize);
    let typed = RwSignal::new(0usize);
    let complete = RwSignal::new(false);
    let skipped = RwSignal::new(false);
    // Stays false while the finished screen fades out.
    let gone = RwSignal::new(false);
    let timers = StoredValue::new(Vec::<TimeoutHandle>::new());
    let typing = StoredValue::new(None::<IntervalHandle>);

    let stop = move || {
        timers.try_update_value(|all| all.drain(..).for_each(|t| t.clear()));
        if let Some(interval) = typing.try_update_value(Option::take).flatten() {
            interval.clear();
        }
    };
    let later = move |ms: u64, run: Box<dyn FnOnce()>| {
        if let Ok(timer) = set_timeout_with_handle(run, Duration::from_millis(ms)) {
            timers.try_update_value(|all| all.push(timer));
        }
    };
    let finish = move || {
        if complete.try_get_untracked() != Some(false) {
            return;
        }
        stop();
        complete.set(true);
        later(400, Box::new(move || { gone.try_set(true); }));
        on_complete.run(());
    };

    for (index, (_, delay)) in LINES.into_iter().enumerate() {
        later(delay, Box::new(move || {
            typed.try_set(0);
            shown.try_set(index + 1);
            if index == LINES.len() - 1 {
                later(500, Box::new(finish));
            }
        }));
    }
    later(5000, Box::new(finish));
    typing.set_value(set_interval_with_handle(move || {
        let Some(count) = shown.try_get_untracked() else { return };
        if count > 0 && typed.get_untracked() < LINES[count - 1].0.chars().count() {
            typed.update(|t| *t += 1);
        }
    }, Duration::from_millis(30)).ok());

    let skip = move || {
        if complete.try_get_untracked() == Some(false) {
            skipped.set(true);
            finish();
        }
    };
    let keys = window_event_listener(ev::keydown, move |_| skip());
    on_cleanup(move || {
        keys.remove();
        stop();
    });

    let line = move |index: usize| {
        let text = LINES[index].0;
        view! {
            <div class="whitespace-pre terminal-line fade-in">
                {move || {
                    if shown.get() == index + 1 && !skipped.get() {
                        let count = typed.get();
                        view! {
                            <span class="terminal-text">
                                {text.chars().take(count).collect::<String>()}
                                {(count < text.chars().count()).then(|| view! { <span class="terminal-cursor">"█"</span> })}
                            </span>
                        }.into_any()
                    } else {
                        text.into_any()
                    }
                }}
            </div>
        }
    };

    view! {
        {move || (!gone.get()).then(|| view! {
            <div class="app-boot-screen fixed inset-0 z-50 flex items-center justify-center bg-background"
                style="transition: opacity 0.4s cubic-bezier(0.4, 0, 0.2, 1)"
                style:opacity=move || if complete.get() { "0" } else { "1" }
                style:pointer-events=move || if complete.get() { "none" } else { "auto" }
                on:click=move |_| skip()>
                <div class="terminal-loader">
                    <div class="terminal-header">
                        <div class="terminal-title">"Nodexity"</div>
                        <div class="terminal-controls">
                            <div class="control close"></div>
                            <div class="control minimize"></div>
                            <div class="control maximize"></div>
                        </div>
                    </div>
                    <div class="terminal-content">
                        <div class="space-y-0.5">
                            <For each=move || 0..shown.get() key=|i| *i children=line />
                        </div>
                        {move || (!skipped.get()).then(|| view! {
                            <div class="mt-4 text-[10px] uppercase tracking-wider terminal-skip" style="animation: fade-in 0.3s ease 1.2s both">
                                "Press any key or click to skip"
                            </div>
                        })}
                    </div>
                </div>
            </div>
        })}
    }
}
