//! Library: your instances as blocks standing in the world. They drop in one after another and lean
//! toward the pointer; Play is under each block.
use super::{block, kind_of, percent, playtime, use_lc, Inst, Nav, Phase};
use leptos::prelude::*;

#[component]
pub fn PlayButton(id: String, big: bool) -> impl IntoView {
    let lc = use_lc();
    let id = StoredValue::new(id);
    let phase = Memo::new(move |_| id.with_value(|id| lc.phase(id)));
    let label = move || match phase.get() {
        Phase::Idle => "Play".to_string(),
        Phase::Busy => {
            let run = id.with_value(|id| lc.run(id));
            match percent(&run) {
                Some(p) => format!("{p}%"),
                None => "Getting ready".to_string(),
            }
        }
        Phase::Running => "Stop".to_string(),
    };
    view! {
        <button type="button" class="pill lc-play" class:is-big=big class:is-go=move || phase.get() == Phase::Idle
            class:is-danger=move || phase.get() == Phase::Running class:is-waiting=move || phase.get() == Phase::Busy
            on:click=move |e| {
                e.stop_propagation();
                match phase.get_untracked() {
                    Phase::Idle => lc.play(id.get_value(), Some((e.client_x() as f64, e.client_y() as f64))),
                    Phase::Running | Phase::Busy => lc.stop(id.get_value()),
                }
            }>
            {label}
        </button>
    }
}


#[component]
fn Card(first: Inst, index: usize) -> impl IntoView {
    let lc = use_lc();
    let id = StoredValue::new(first.id.clone());
    let inst = Memo::new(move |previous: Option<&Inst>| {
        id.with_value(|id| lc.inst(id)).or_else(|| previous.cloned()).unwrap_or_else(|| first.clone())
    });
    let phase = Memo::new(move |_| id.with_value(|id| lc.phase(id)));
    view! {
        <article class="lc-card" class:is-running=move || phase.get() == Phase::Running class:is-busy=move || phase.get() == Phase::Busy
            style=format!("--i: {index}")>
            <button type="button" class="lc-open" on:click=move |_| lc.go(Nav::Instance(id.get_value()))>
                <span class="lc-block" data-tilt="9">{move || block(&inst.get())}</span>
                <strong>{move || inst.with(|i| i.name.clone())}</strong>
                <small>{move || inst.with(kind_of)}</small>
                <small class="lc-time">{move || inst.with(|i| playtime(i.playtime_secs))}</small>
            </button>
            <PlayButton id=id.get_value() big=false />
        </article>
    }
}

#[component]
pub fn Library() -> impl IntoView {
    let lc = use_lc();
    let playing = Memo::new(move |_| lc.instances.with(|all| all.iter().filter(|i| lc.phase(&i.id) == Phase::Running).count()));
    let rows = move || lc.instances.get().into_iter().enumerate().collect::<Vec<(usize, Inst)>>();
    let summary = move || match playing.get() {
        0 => lc.account_name().map(|n| format!("Playing as {n}")).unwrap_or_else(|| "Sign in to play".into()),
        n => format!("{n} running"),
    };
    view! {
        <div class="home lc-home custom-scrollbar">
            <div class="home-head">
                <div>
                    <h1>"Play"</h1>
                    <p class="home-count" class:is-live={ move || playing.get() > 0 }><i></i>{summary}</p>
                </div>
                <div class="home-tools">
                    <button type="button" class="pill" on:click=move |_| lc.go(Nav::Browse(None))>"Browse mods"</button>
                    <button type="button" class="pill is-go" on:click=move |_| lc.go(Nav::Create)>"New instance"</button>
                </div>
            </div>
            {move || {
                if !lc.loaded.get() {
                    view! { <div class="lc-note fade-in">"Loading…"</div> }.into_any()
                } else if lc.instances.with(Vec::is_empty) {
                    view! {
                        <div class="system-card app-empty-state p-12 text-center lc-empty">
                            <div class="lc-empty-cube" aria-hidden="true"><i></i><i></i><i></i></div>
                            <h2 class="text-xl font-semibold text-text-primary mb-2">"Your first world"</h2>
                            <p class="text-text-muted text-sm mb-6">"Make an instance, or install a modpack from Browse."</p>
                            <button type="button" class="pill is-go" on:click=move |_| lc.go(Nav::Create)>"New instance"</button>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="worlds lc-worlds">
                            <For each=rows
                                key=|(_, i)| i.id.clone()
                                children=move |(index, first)| view! { <Card first=first index=index /> } />
                            <button type="button" class="lc-card lc-new" style=move || format!("--i: {}", lc.instances.with(Vec::len)) on:click=move |_| lc.go(Nav::Create)>
                                <span class="lc-block"><span class="lc-plus">"+"</span></span>
                                <strong>"New"</strong>
                            </button>
                        </div>
                    }.into_any()
                }
            }}
        </div>
    }
}
