// Run with cargo run -p notey-desktop --example review -- OUTPUT_DIRECTORY.
// Only the temporary vault below is opened. Snapshots come from the Slint window.
mod app {
    #![allow(dead_code)]
    include!("../src/main.rs");

    pub fn review() -> Result<(), Box<dyn std::error::Error>> {
        let output = std::path::PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
        let temp = tempfile::tempdir()?;
        let draft = notey_core::vault::Draft::open(temp.path(), "review")?;
        let ui = editor()?;
        configure_theme(&ui, temp.path().join("settings"));
        if std::env::args().any(|arg| arg == "--light") { ui.invoke_toggle_theme(); }
        storage::attach(&ui, draft);
        ui.set_heading("Weekly planning".into());
        ui.set_body("Meeting notes for Monday\n# Next steps\n- [x] Send the agenda\n- [ ] Confirm the room".into());
        update(&ui);
        let id = ui.get_note_id();
        let weak = ui.as_weak();
        let timer = slint::Timer::default();
        let stage = std::cell::Cell::new(0);
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(900), move || {
            let ui = weak.unwrap();
            if ui.get_busy() { return; }
            let step = stage.get();
            if let Some(name) = ["editor","notes","backup","","trash",""].get(step).filter(|n|!n.is_empty()) {
                use std::io::Write;
                let pixels = ui.window().take_snapshot().unwrap();
                let mut file = std::fs::File::create_new(output.join(format!("{name}.ppm"))).unwrap();
                write!(file,"P6\n{} {}\n255\n",pixels.width(),pixels.height()).unwrap();
                let rgb: Vec<_> = pixels.as_bytes().chunks_exact(4).flat_map(|p|p[..3].iter().copied()).collect();
                file.write_all(&rgb).unwrap();
            }
            match step {
                0 => ui.invoke_navigate("list".into()),
                1 => ui.set_files(true),
                2 => { ui.set_files(false); ui.invoke_navigate(format!("move:{id}").into()); }
                3 => ui.invoke_navigate("trash".into()),
                4 => ui.invoke_navigate(format!("restore:{id}").into()),
                _ => { assert_eq!(ui.get_notes().row_count(),0); ui.hide().unwrap(); }
            }
            stage.set(step+1);
        });
        ui.run()?;
        Ok(())
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> { app::review() }
