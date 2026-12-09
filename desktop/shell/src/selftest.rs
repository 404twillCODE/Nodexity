//! The self-test: a script clicks through the real screens of the built app. See SELFTEST.md.
//! Nothing here works unless the run is clearly a test on throwaway data.
use std::{env, fs, io::Write, path::PathBuf, time::Duration};
use tauri::{webview::PageLoadEvent, AppHandle, Manager as _, Runtime, WebviewWindowBuilder};

const WALKTHROUGH: &str = include_str!("../selftest/walkthrough.js");

/// The data folder, only when `NODEXITY_SELFTEST` and `NODEXITY_DATA_DIR` are both set and the
/// folder holds `selftest.marker`.
fn data_dir() -> Option<PathBuf> {
    env::var_os("NODEXITY_SELFTEST")?;
    // An empty value would send the app to the real data folder, so it does not count.
    let data = PathBuf::from(env::var_os("NODEXITY_DATA_DIR").filter(|v| !v.is_empty())?);
    data.join("selftest.marker").is_file().then_some(data)
}

#[tauri::command]
pub fn selftest_log(line: String) -> Result<(), String> {
    let data = data_dir().ok_or("not a self-test run")?;
    println!("{line}");
    let file = fs::OpenOptions::new().create(true).append(true).open(data.join("selftest-report.txt"));
    file.and_then(|mut f| writeln!(f, "{line}")).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn selftest_done(app: AppHandle, passed: bool) -> Result<(), String> {
    data_dir().ok_or("not a self-test run")?;
    app.exit(if passed { 0 } else { 1 });
    Ok(())
}

/// Runs the walkthrough once the page has loaded, and never lets a stuck run hang.
pub fn attach<'a, R: Runtime, M: tauri::Manager<R>>(
    window: WebviewWindowBuilder<'a, R, M>,
) -> WebviewWindowBuilder<'a, R, M> {
    if data_dir().is_none() {
        return window;
    }
    window.on_page_load(|window, payload| {
        if payload.event() == PageLoadEvent::Finished {
            let _ = window.eval(WALKTHROUGH);
            let handle = window.app_handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(150));
                let _ = selftest_log("FAIL the self-test did not finish in time".into());
                handle.exit(1);
            });
        }
    })
}
