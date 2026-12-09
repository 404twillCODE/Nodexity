//! The app's one window, and on Windows bringing it back when its web view crashes. Other programs
//! can do that (seen: the RivaTuner overlay), leaving a blank window while the servers run on.
use crate::{desktop, selftest};
use std::{
    env,
    sync::atomic::{AtomicBool, Ordering},
    thread,
};
use tauri::{AppHandle, LogicalSize, Manager as _, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

/// Set while the window is being replaced, so losing it does not end the app.
#[derive(Default)]
pub struct Replacing(pub AtomicBool);

/// Holds the flag, and lets go of it however the work ends.
struct Hold(AppHandle);

impl Hold {
    fn take(app: &AppHandle) -> Option<Hold> {
        (!app.state::<Replacing>().0.swap(true, Ordering::SeqCst)).then(|| Hold(app.clone()))
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.0.state::<Replacing>().0.store(false, Ordering::SeqCst);
    }
}

/// Set once the first window is up. A second launch can arrive before that.
static STARTED: AtomicBool = AtomicBool::new(false);

/// Where a window was, so its replacement looks the same.
#[derive(Default)]
pub struct Place {
    /// Which also picks the screen a maximized window fills.
    position: Option<PhysicalPosition<i32>>,
    size: Option<PhysicalSize<u32>>,
    maximized: bool,
    minimized: bool,
    hidden: bool,
}

/// `NODEXITY_TEST_WINDOW=x,y,width,height` in physical pixels, for local test runs.
fn test_window() -> Option<[i32; 4]> {
    let v = env::var("NODEXITY_TEST_WINDOW").ok()?;
    let parts: Vec<i32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
    parts.try_into().ok()
}

pub fn create(app: &AppHandle, place: Place) -> tauri::Result<WebviewWindow> {
    // Linux cannot say which screen a hidden window is on, and "restore down" returns to the size
    // it was created with, so a small screen has to be allowed for here.
    let small = cfg!(target_os = "linux") && small_screen(app);
    let (size, least) = if small { ((1100.0, 680.0), (1100.0, 680.0)) } else { ((1400.0, 900.0), (1200.0, 700.0)) };
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
        .title("Nodexity")
        .inner_size(size.0, size.1)
        .min_inner_size(least.0, least.1)
        .decorations(false)
        .visible(false)
        // Web links open in the browser, never in place of the app.
        .on_navigation(desktop::allow_navigation);
    let window = selftest::attach(window).build()?;
    // A screen that cannot be measured is no reason to have no window.
    if !small {
        let _ = fit(&window);
    }
    if let Some([x, y, w, h]) = test_window() {
        window.set_min_size(None::<tauri::Size>)?;
        window.set_position(PhysicalPosition::new(x, y))?;
        window.set_size(PhysicalSize::new(w as u32, h as u32))?;
    }
    if let Some(position) = place.position {
        window.set_position(position)?;
    }
    if let Some(size) = place.size {
        window.set_size(size)?;
    }
    if !place.hidden {
        window.show()?;
        if place.maximized {
            window.maximize()?;
        }
        if place.minimized {
            window.minimize()?;
        }
    }
    #[cfg(windows)]
    recover::watch(&window);
    STARTED.store(true, Ordering::SeqCst);
    Ok(window)
}

/// A window that shows one part of the app (Minecraft servers, Play or ARK) by itself, so it can
/// sit on another screen. It is the same page with `?part=` added; the servers belong to the app,
/// so closing the window stops nothing.
pub fn open_part(app: &AppHandle, part: &str) -> tauri::Result<()> {
    if !matches!(part, "minecraft" | "play" | "ark") {
        return Ok(());
    }
    let label = format!("part-{part}");
    if let Some(window) = app.get_webview_window(&label) {
        window.show()?;
        window.unminimize()?;
        return window.set_focus();
    }
    let title = match part {
        "play" => "Nodexity: Play",
        "ark" => "Nodexity: ARK",
        _ => "Nodexity: Minecraft servers",
    };
    let window = WebviewWindowBuilder::new(app, &label, WebviewUrl::App(format!("index.html?part={part}").into()))
        .title(title)
        .inner_size(1200.0, 760.0)
        .min_inner_size(900.0, 600.0)
        .decorations(false)
        .visible(false)
        .on_navigation(desktop::allow_navigation)
        .build()?;
    // Beside the main window, never on top of it: the same screen it is on, nudged.
    if let Some([x, y, w, h]) = test_window() {
        window.set_min_size(None::<tauri::Size>)?;
        window.set_position(PhysicalPosition::new(x + 48, y + 48))?;
        window.set_size(PhysicalSize::new((w - 96).max(900) as u32, (h - 96).max(600) as u32))?;
    } else if let Some(main) = app.get_webview_window("main") {
        if let (Ok(at), Ok(monitor)) = (main.outer_position(), main.current_monitor()) {
            let _ = monitor;
            window.set_position(PhysicalPosition::new(at.x + 60, at.y + 60))?;
        }
    }
    window.show()?;
    #[cfg(windows)]
    recover::watch(&window);
    window.set_focus()
}

/// Whether the usual window, with a dock and a top bar beside it, would not fit the main screen.
fn small_screen(app: &AppHandle) -> bool {
    let main = app.primary_monitor().ok().flatten().or_else(|| app.available_monitors().ok()?.into_iter().next());
    main.is_some_and(|monitor| {
        let screen: LogicalSize<f64> = monitor.size().to_logical(monitor.scale_factor());
        screen.width < 1500.0 || screen.height < 960.0
    })
}

/// A screen smaller than the usual window gets one that fits, its buttons within reach.
fn fit(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.current_monitor()? else { return Ok(()) };
    let room: LogicalSize<f64> = monitor.work_area().size.to_logical(monitor.scale_factor());
    if room.width < 1400.0 || room.height < 900.0 {
        window.set_min_size(Some(LogicalSize::new(room.width.min(1200.0), room.height.min(700.0))))?;
        window.set_size(LogicalSize::new(room.width.min(1400.0), room.height.min(900.0)))?;
        window.center()?;
    }
    Ok(())
}

/// Opens the window again after it was given up on. From a thread of its own: making a window
/// inside a tray or second-launch handler can hang on Windows.
pub fn reopen(app: &AppHandle) {
    if !STARTED.load(Ordering::SeqCst) {
        return;
    }
    let Some(hold) = Hold::take(app) else { return };
    let app = app.clone();
    thread::spawn(move || {
        let _hold = hold;
        if app.get_webview_window("main").is_none() {
            match create(&app, Place::default()) {
                Ok(window) => {
                    let _ = window.set_focus();
                }
                Err(e) => eprintln!("Could not open the window: {e}"),
            }
        }
    });
}

#[cfg(windows)]
mod recover {
    use super::{create, Hold, Place};
    use crate::desktop;
    use std::{
        sync::{atomic::Ordering, Mutex},
        thread,
        time::{Duration, Instant},
    };
    use tauri::{AppHandle, Manager as _, WebviewWindow};
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        },
        ProcessFailedEventHandler,
    };

    /// Whether another try is worthwhile: not for something that crashes over and over.
    fn allowed() -> bool {
        static RECENT: Mutex<Vec<Instant>> = Mutex::new(Vec::new());
        let Ok(mut recent) = RECENT.lock() else { return false };
        recent.retain(|t| t.elapsed() < Duration::from_secs(300));
        recent.push(Instant::now());
        recent.len() <= 3
    }

    pub fn watch(window: &WebviewWindow) {
        let app = window.app_handle().clone();
        let result = window.with_webview(move |webview| {
            let handler = ProcessFailedEventHandler::create(Box::new(move |view, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                unsafe { args.ProcessFailedKind(&mut kind)? };
                // Other helper processes are restarted by the web view itself.
                if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED && allowed() {
                    eprintln!("The page crashed; loading it again");
                    if let Some(view) = view {
                        unsafe { view.Reload()? };
                    }
                } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                    eprintln!("The web view crashed");
                    let (app, reopen) = (app.clone(), allowed());
                    // Not from inside the dead web view's own callback.
                    thread::spawn(move || replace(&app, reopen));
                }
                Ok(())
            }));
            let mut token = 0;
            let added = unsafe { webview.controller().CoreWebView2().and_then(|view| view.add_ProcessFailed(&handler, &mut token)) };
            if let Err(e) = added {
                eprintln!("Cannot watch the web view: {e}");
            }
        });
        if let Err(e) = result {
            eprintln!("Cannot watch the web view: {e}");
        }
    }

    /// Closes the dead window and opens a new one, or after too many crashes leaves the tray icon,
    /// from which the window can be opened again or the app quit with its servers stopped.
    fn replace(app: &AppHandle, reopen: bool) {
        if app.state::<desktop::Quitting>().0.load(Ordering::SeqCst) {
            return;
        }
        // A window being reopened is finished first.
        let _hold = loop {
            match Hold::take(app) {
                Some(hold) => break hold,
                None => thread::sleep(Duration::from_millis(100)),
            }
        };
        // Every window shares the dead browser process, so the part windows go too.
        for (label, other) in app.webview_windows() {
            if label.starts_with("part-") {
                let _ = other.destroy();
            }
        }
        let Some(old) = app.get_webview_window("main") else { return };
        let minimized = old.is_minimized().unwrap_or(false);
        let maximized = old.is_maximized().unwrap_or(false);
        let place = Place {
            position: old.outer_position().ok().filter(|_| !minimized),
            size: old.inner_size().ok().filter(|_| !minimized && !maximized),
            maximized,
            minimized,
            hidden: !old.is_visible().unwrap_or(true),
        };
        let _ = old.destroy();
        // The name is free once the old window has really gone.
        for _ in 0..100 {
            if app.get_webview_window("main").is_none() {
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        let opened = reopen && create(app, place).map_err(|e| eprintln!("Could not open a new window: {e}")).is_ok();
        if !opened {
            // Without a tray there would be no way left to reach the app, so it quits properly.
            if !desktop::ensure_tray(app) {
                app.exit(1);
            }
            // The loss of the last window is reported a moment later.
            thread::sleep(Duration::from_secs(2));
        }
    }
}
