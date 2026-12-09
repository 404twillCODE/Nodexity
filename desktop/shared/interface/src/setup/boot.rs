use leptos::{ev, prelude::*};
use std::time::Duration;

/// The opening: a grass block assembles itself from its six sides and turns to face you.
#[component]
pub fn BootSequence(on_complete: Callback<()>) -> impl IntoView {
    let complete = RwSignal::new(false);
    // Stays false while the finished screen fades out.
    let gone = RwSignal::new(false);
    let timers = StoredValue::new(Vec::<TimeoutHandle>::new());
    let stop = move || {
        timers.try_update_value(|all| all.drain(..).for_each(|t| t.clear()));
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
        later(450, Box::new(move || { gone.try_set(true); }));
        on_complete.run(());
    };
    later(2800, Box::new(finish));

    let keys = window_event_listener(ev::keydown, move |_| finish());
    on_cleanup(move || {
        keys.remove();
        stop();
    });

    view! {
        {move || (!gone.get()).then(|| view! {
            <div class="app-boot-screen boot fixed inset-0 z-50" class:is-done=move || complete.get() on:click=move |_| finish()>
                <div class="boot-stage" aria-hidden="true">
                    <div class="boot-cube">
                        {["top", "bottom", "front", "back", "left", "right"].map(|side| view! { <i class=side></i> }).collect_view()}
                    </div>
                    <div class="boot-shadow"></div>
                </div>
                <h1 class="boot-name">
                    {"Nodexity".chars().enumerate().map(|(i, c)| view! { <span style=format!("--i: {i}")>{c.to_string()}</span> }).collect_view()}
                </h1>
                <p class="boot-skip">"Click or press a key to skip"</p>
            </div>
        })}
    }
}
