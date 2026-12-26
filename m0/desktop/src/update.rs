//! Offers new releases from GitHub. Only a plain request for the public list leaves the computer.
use super::Editor;
use notey_core::update::{Update, ask_later, find, should_ask, verify};
use slint::ComponentHandle;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const LIST: &str = "https://api.github.com/repos/Kishalay15/notes/releases?per_page=10";
/// Tells the new version that the old one may still be closing.
pub const RESTARTED: &str = "--after-update";

type Found = Arc<Mutex<Option<Update>>>;

/// The program to replace, and how its download's name ends. Only installed copies have one.
struct Copy {
    exe: PathBuf,
    ending: &'static str,
    list: String,
}

fn copy() -> Option<Copy> {
    let exe = std::env::current_exe().ok()?;
    let ending = if cfg!(windows) {
        "-windows-x64.exe"
    } else {
        "-linux-x64.deb"
    };
    // Development builds only update from a local test server.
    let test = std::env::var("NOTEY_FEED")
        .ok()
        .filter(|_| cfg!(debug_assertions));
    let real = if cfg!(windows) {
        !cfg!(debug_assertions)
    } else {
        exe == Path::new("/usr/bin/notey")
    };
    let list = test.or_else(|| real.then(|| LIST.into()))?;
    Some(Copy { exe, ending, list })
}

fn curl(address: &str) -> Command {
    // The full path, so that a curl.exe next to a downloaded Notey is never run.
    let mut command = Command::new(if cfg!(windows) {
        let system = std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into());
        Path::new(&system).join("System32\\curl.exe")
    } else {
        "curl".into()
    });
    // -q first: a personal .curlrc must not add anything to the request.
    command.args(["-q", "-fsSL", "-A", "Notey", "--connect-timeout", "15"]);
    command.args(["--speed-limit", "1", "--speed-time", "30", address]);
    if !cfg!(debug_assertions) {
        command.args(["--proto", "=https"]);
    }
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // no console window
    command.stdin(Stdio::null()).stderr(Stdio::null());
    command
}

fn now() -> u64 {
    std::time::UNIX_EPOCH.elapsed().map_or(0, |t| t.as_secs())
}

/// Starts looking for updates. Returns the program to start again once the window has closed.
pub fn attach(ui: &Editor, later: PathBuf) -> impl Fn() -> Option<PathBuf> + use<> {
    let restart = Arc::new(AtomicBool::new(false));
    let copy = copy().map(Arc::new);
    let found = Found::default();
    popup(ui, later.clone(), found.clone());
    if let Some(copy) = copy.clone() {
        // Left behind by the last update on Windows.
        let _ = std::fs::remove_file(copy.exe.with_extension("old"));
        install_on_click(ui, copy.clone(), found.clone(), restart.clone());
        let weak = ui.as_weak();
        std::thread::spawn(move || {
            loop {
                // Offline is normal here. The next round tries again.
                if let Ok(list) = curl(&copy.list).output()
                    && let Some(update) = find(
                        &String::from_utf8_lossy(&list.stdout),
                        env!("CARGO_PKG_VERSION"),
                        copy.ending,
                    )
                {
                    let ask = should_ask(&later, &update.version, now());
                    let found = found.clone();
                    let offered =
                        weak.upgrade_in_event_loop(move |ui| offer(&ui, &found, update, ask));
                    if offered.is_err() {
                        return;
                    }
                }
                std::thread::sleep(Duration::from_secs(6 * 60 * 60));
            }
        });
    }
    move || {
        copy.as_ref()
            .filter(|_| restart.load(Relaxed))
            .map(|c| c.exe.clone())
    }
}

fn offer(ui: &Editor, found: &Found, update: Update, ask: bool) {
    if ui.get_update_shown() {
        return;
    }
    ui.set_update_version(update.version.as_str().into());
    ui.set_update_asking(ask);
    *found.lock().unwrap() = Some(update);
}

fn popup(ui: &Editor, later: PathBuf, found: Found) {
    let weak = ui.as_weak();
    ui.on_update_later(move || {
        let Some(ui) = weak.upgrade() else { return };
        ui.set_update_shown(false);
        if let Some(update) = found.lock().unwrap().as_ref() {
            // Forgetting this only means asking again sooner.
            let _ = ask_later(&later, &update.version, now());
        }
    });
}

fn install_on_click(ui: &Editor, copy: Arc<Copy>, found: Found, restart: Arc<AtomicBool>) {
    if !cfg!(windows) {
        ui.set_update_note(" Your computer will ask for your password.".into());
    }
    let cancel = Arc::new(Mutex::new(Arc::new(AtomicBool::new(false))));
    let current = cancel.clone();
    ui.on_update_cancel(move || current.lock().unwrap().store(true, Relaxed));
    let weak = ui.as_weak();
    ui.on_update_now(move || {
        let (Some(ui), Some(update)) = (weak.upgrade(), found.lock().unwrap().clone()) else {
            return;
        };
        ui.set_update_problem("".into());
        ui.set_update_progress(0.);
        let stop = Arc::new(AtomicBool::new(false));
        *cancel.lock().unwrap() = stop.clone();
        let (weak, copy, restart) = (weak.clone(), copy.clone(), restart.clone());
        std::thread::spawn(move || {
            let progress = |part: f32| {
                let _ = weak.upgrade_in_event_loop(move |ui| {
                    ui.set_update_installing(part >= 1.);
                    ui.set_update_progress(if part >= 1. { -1. } else { part });
                });
            };
            let save = || {
                let (saved, answer) = std::sync::mpsc::channel();
                let asked = weak.upgrade_in_event_loop(move |ui| {
                    let _ = saved.send(ui.invoke_update_save());
                });
                asked.is_ok() && answer.recv() == Ok(true)
            };
            let result = install(&copy, &update, &stop, progress, save);
            let _ = weak.upgrade_in_event_loop(move |ui| {
                ui.set_update_progress(-1.);
                ui.set_update_installing(false);
                match result {
                    Ok(()) => {
                        restart.store(true, Relaxed);
                        ui.set_update_shown(false);
                        ui.set_update_version("".into());
                        ui.window()
                            .dispatch_event(slint::platform::WindowEvent::CloseRequested);
                    }
                    Err(_) if stop.load(Relaxed) => {}
                    Err(problem) => ui.set_update_problem(problem.into()),
                }
            });
        });
    });
}

/// Downloads, checks and installs. `progress` gets 1 once the download is checked.
fn install(
    copy: &Copy,
    update: &Update,
    stop: &AtomicBool,
    progress: impl Fn(f32),
    save: impl Fn() -> bool,
) -> Result<(), String> {
    let mut folder = tempfile::Builder::new();
    // Nobody else may change the file between the check and the install.
    #[cfg(unix)]
    folder.permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700));
    let folder = folder
        .tempdir()
        .map_err(|e| format!("No room for the download: {e}"))?;
    let name = update.url.rsplit('/').next().unwrap_or_default();
    let file = folder.path().join(name);
    // The test server keeps the files next to its list.
    let address = match copy.list.rsplit_once('/') {
        Some((server, _)) if copy.list != LIST => format!("{server}/{name}"),
        _ => update.url.clone(),
    };
    let mut curl = curl(&address)
        .args(["--max-filesize", &update.size.to_string(), "-o"])
        .arg(&file)
        .spawn()
        .map_err(|e| format!("The download could not start: {e}"))?;
    let done = loop {
        match curl.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if !stop.load(Relaxed) => {}
            _ => {
                let _ = curl.kill();
                let _ = curl.wait();
                return Err("The download was stopped.".into());
            }
        }
        let size = std::fs::metadata(&file).map_or(0, |m| m.len());
        progress((size as f32 / update.size as f32).min(0.99));
        std::thread::sleep(Duration::from_millis(150));
    };
    if !done {
        return Err("The download stopped. Check your internet connection.".into());
    }
    verify(&file, update)?;
    if stop.load(Relaxed) {
        return Err("The download was stopped.".into());
    }
    progress(1.);
    if !save() {
        return Err("Your note could not be saved, so nothing was installed.".into());
    }
    if cfg!(windows) {
        return swap(&copy.exe, &file).map_err(|e| {
            format!("Notey could not be replaced in its folder: {e}. The old version still works.")
        });
    }
    let status = Command::new("pkexec")
        .args(["apt-get", "install", "-y", "-o", "DPkg::Lock::Timeout=60"])
        .arg(&file)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("The system's installer did not open: {e}"))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(126 | 127) => {
            Err("The update was not installed, because the password was not given.".into())
        }
        _ => Err("The system could not install the update. The old version still works.".into()),
    }
}

/// Puts `new` in place of a running program, which Windows only allows to be renamed.
fn swap(exe: &Path, new: &Path) -> io::Result<()> {
    let old = exe.with_extension("old");
    // Copied next to it first, so that only renames can go wrong once the old one moves.
    let ready = exe.with_extension("new");
    std::fs::copy(new, &ready).inspect_err(|_| {
        let _ = std::fs::remove_file(&ready);
    })?;
    let _ = std::fs::remove_file(&old);
    let moved = std::fs::rename(exe, &old);
    let result = moved.and_then(|_| {
        std::fs::rename(&ready, exe).inspect_err(|_| {
            let _ = std::fs::rename(&old, exe);
        })
    });
    if result.is_err() {
        let _ = std::fs::remove_file(&ready);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn swap_keeps_a_working_exe() {
        let folder = tempfile::tempdir().unwrap();
        let [exe, new] = ["Notey.exe", "download"].map(|n| folder.path().join(n));
        fs::write(&exe, "old").unwrap();
        // The download is gone: the old program is back in place.
        assert!(swap(&exe, &new).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
        for version in ["new", "newer"] {
            // Also with a leftover from the update before.
            fs::write(&new, version).unwrap();
            swap(&exe, &new).unwrap();
            assert_eq!(fs::read_to_string(&exe).unwrap(), version);
        }
    }

    #[test]
    fn keys_stay_in_the_popup() {
        use slint::platform::{Key, WindowEvent};
        i_slint_backend_testing::init_no_event_loop();
        let ui = crate::editor().unwrap();
        ui.set_body("hello".into());
        crate::update(&ui);
        ui.show().unwrap();
        let settle = || i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
        let press = |text: slint::SharedString| {
            ui.window()
                .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
            ui.window()
                .dispatch_event(WindowEvent::KeyReleased { text });
            settle();
        };
        let pressed = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let log = pressed.clone();
        ui.on_navigate(move |_| log.borrow_mut().push_str("navigate "));
        let log = pressed.clone();
        ui.on_update_now(move || log.borrow_mut().push_str("now "));
        let log = pressed.clone();
        ui.on_update_later(move || log.borrow_mut().push_str("later "));
        let log = pressed.clone();
        ui.on_update_cancel(move || log.borrow_mut().push_str("cancel "));
        ui.window()
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        ui.set_update_shown(true);
        settle();
        for key in [Key::Backtab, Key::Tab] {
            for _ in 0..12 {
                press(key.into());
                press("z".into());
            }
        }
        assert_eq!(ui.get_body(), "hello");
        assert_eq!(pressed.take(), "");
        press(Key::Return.into());
        press(Key::Tab.into());
        press(Key::Return.into());
        assert_eq!(pressed.take(), "now later ");
        // The keyboard still works while downloading, and after a problem.
        ui.set_update_progress(0.5);
        settle();
        press(Key::Return.into());
        ui.set_update_progress(-1.);
        ui.set_update_installing(true);
        settle();
        press(Key::Return.into());
        press(Key::Escape.into());
        ui.set_update_installing(false);
        ui.set_update_problem("Stopped".into());
        settle();
        press(Key::Escape.into());
        assert_eq!(pressed.take(), "cancel later ");
        assert_eq!(ui.get_body(), "hello");
    }

    #[test]
    fn popup_waits_and_remembers() {
        i_slint_backend_testing::init_no_event_loop();
        let later = tempfile::tempdir().unwrap();
        let later = later.path().join("later");
        let ui = crate::editor().unwrap();
        ui.show().unwrap();
        let settle = || {
            // Once to start the delay, once to let it pass.
            for _ in 0..2 {
                i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(400));
            }
        };
        let found = Found::default();
        popup(&ui, later.clone(), found.clone());
        let update = |version: &str| Update {
            version: version.into(),
            url: String::new(),
            size: 1,
            sha256: String::new(),
        };
        // Someone is writing.
        ui.set_can_undo(true);
        offer(&ui, &found, update("0.2.0"), true);
        settle();
        assert!(!ui.get_update_shown());
        ui.set_listing(true);
        settle();
        assert!(ui.get_update_shown());
        assert_eq!(ui.get_update_version(), "0.2.0");

        ui.invoke_update_later();
        settle();
        assert!(!ui.get_update_shown() && !ui.get_update_version().is_empty());
        assert!(!should_ask(&later, "0.2.0", now()));
        offer(&ui, &found, update("0.2.0"), false);
        settle();
        assert!(!ui.get_update_shown());
        // Nothing changes under an open popup.
        ui.set_update_shown(true);
        offer(&ui, &found, update("0.3.0"), true);
        assert_eq!(ui.get_update_version(), "0.2.0");
    }
}
