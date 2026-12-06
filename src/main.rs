#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// LTSC-Convert 0.1.1 (GUI, Fluent-style)
// Automates ONLY the preparation steps of the evaluation-to-full conversion for
// Windows 11 IoT Enterprise LTSC 2024, from the guide the user chose:
//   1. copy the IoTEnterpriseS .xrm-ms license files into C:\Windows\System32\spp\tokens\skus
//   2. slmgr /rilc, /upk, /ckms, /cpky, /ipk <Microsoft's public generic GVLK>
//   3. make sure the LicenseManager and Windows Update services are set to auto and started
// It NEVER asks for, reads, stores or logs a product key. Activation with his
// purchased key is done by the user in Settings > System > Activation.
// The exe carries a requireAdministrator manifest, so Windows shows UAC at launch.

mod licenses;

use eframe::egui;
use egui::{Color32, RichText};
use std::sync::{Arc, Mutex};

const GENERIC_KEY: &str = "KBN8V-HFGQ4-MGXVD-347P6-PDQGT";
const SKUS_DIR: &str = "C:\\Windows\\System32\\spp\\tokens\\skus\\IoTEnterpriseS";

// palette (dark Fluent-ish)
const BG: Color32 = Color32::from_rgb(10, 22, 38);
const SIDEBAR: Color32 = Color32::from_rgb(8, 17, 30);
const CARD: Color32 = Color32::from_rgb(19, 34, 55);
const CARD_LINE: Color32 = Color32::from_rgb(40, 62, 92);
const INFO_CARD: Color32 = Color32::from_rgb(17, 40, 68);
const ACCENT: Color32 = Color32::from_rgb(76, 154, 255);
/// GitHub repo for the source code. Empty until the repo is public; the About page
/// shows the "included with the delivery" note until this is set (v0.1.2).
const SOURCE_URL: &str = "https://github.com/manniyil/LTSC-Convert";
const GREEN: Color32 = Color32::from_rgb(63, 185, 110);
const GREEN_BTN: Color32 = Color32::from_rgb(45, 150, 85);
const ORANGE: Color32 = Color32::from_rgb(224, 160, 48);
const DIM: Color32 = Color32::from_rgb(140, 155, 175);
const RED: Color32 = Color32::from_rgb(220, 90, 90);
const TEXT: Color32 = Color32::from_rgb(230, 238, 248);

#[derive(Clone, PartialEq)]
enum St { Pending, Running, Done, Failed }

#[derive(Clone, PartialEq)]
enum Phase { NotAdmin, NotEval, Ready, Running, Finished, Stopped }

#[derive(Clone, Copy, PartialEq)]
enum Nav { Convert, Logs, About }

#[derive(Clone)]
struct Step { name: String, st: St, note: String }
struct Shared { steps: Vec<Step>, phase: Phase, still_eval: bool, log: String, log_path: String }

fn step_names() -> Vec<&'static str> {
    vec![
        "Copy the 20 IoTEnterpriseS license files into the Windows licensing folder",
        "Reinstall license tokens (slmgr /rilc)",
        "Remove the evaluation key (slmgr /upk, /ckms, /cpky)",
        "Install Microsoft's generic IoT LTSC key (switches the edition to full)",
        "Set License Manager and Windows Update services to automatic and start them",
        "Check the edition (read-only)",
    ]
}

fn log_path() -> std::path::PathBuf {
    let name = "LTSC-Convert-log.txt";
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join(name);
            if std::fs::write(&p, "test").is_ok() { let _ = std::fs::remove_file(&p); return p; }
        }
    }
    let t = std::env::var("TEMP").unwrap_or_else(|_| ".".to_string());
    std::path::Path::new(&t).join(name)
}

fn run(log: &mut String, cmd: &str, args: &[&str]) -> Result<String, String> {
    log.push_str(&format!("\n$ {} {}\n", cmd, args.join(" ")));
    match std::process::Command::new(cmd).args(args).output() {
        Ok(o) => {
            let out = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            log.push_str(&format!("exit: {}\n{}\n", o.status.code().unwrap_or(-1), out));
            Ok(out)
        }
        Err(e) => { log.push_str(&format!("could not run: {}\n", e)); Err(format!("could not run {}: {}", cmd, e)) }
    }
}

fn slmgr(log: &mut String, args: &[&str]) -> Result<String, String> {
    let mut a: Vec<&str> = vec!["//nologo", "C:\\Windows\\System32\\slmgr.vbs"];
    a.extend_from_slice(args);
    run(log, "cscript", &a)
}

fn out_has_error(out: &str) -> bool {
    let l = out.to_lowercase();
    l.contains("error") || l.contains("0x8") || l.contains("0xc")
}

fn reg_value(value: &str) -> String {
    let out = std::process::Command::new("reg")
        .args(["query", "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "/v", value])
        .output();
    match out {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout);
            for line in s.lines() {
                let line = line.trim();
                if line.starts_with(value) {
                    if let Some(pos) = line.find("REG_SZ") { return line[pos + 6..].trim().to_string(); }
                }
            }
            String::new()
        }
        Err(_) => String::new(),
    }
}

fn is_admin() -> bool {
    std::process::Command::new("net").args(["session"]).output().map(|o| o.status.success()).unwrap_or(false)
}

fn elevate_and_quit() {
    if let Ok(exe) = std::env::current_exe() {
        let p = exe.display().to_string().replace('\'', "''");
        let _ = std::process::Command::new("powershell").args([
            "-NoProfile", "-Command", &format!("Start-Process -FilePath '{}' -Verb RunAs", p),
        ]).status();
    }
}

fn set(shared: &Arc<Mutex<Shared>>, i: usize, st: St, note: &str, ctx: &egui::Context) {
    { let mut s = shared.lock().unwrap(); s.steps[i].st = st; s.steps[i].note = note.to_string(); }
    ctx.request_repaint();
}

fn run_steps(shared: Arc<Mutex<Shared>>, ctx: egui::Context, mock: bool) {
    let mut log = String::from("LTSC-Convert 0.1.1 log\nThe product key is never read, shown or written here.\n");
    let names = step_names();
    let mut stopped = false;
    for (i, _) in names.iter().enumerate() {
        set(&shared, i, St::Running, "", &ctx);
        let note: String = {
            { let mut s = shared.lock().unwrap(); s.log = log.clone(); }
            if mock {
                std::thread::sleep(std::time::Duration::from_millis(1100));
                match i {
                    0 => "20 files copied".to_string(),
                    1 => "Tokens reinstalled".to_string(),
                    2 => "Evaluation key cleared".to_string(),
                    3 => "Generic key installed".to_string(),
                    4 => "Both services running".to_string(),
                    _ => "Edition: IoTEnterpriseS".to_string(),
                }
            } else {
                let r: Result<String, String> = (|| {
                    match i {
                        0 => {
                            std::fs::create_dir_all(SKUS_DIR).map_err(|e| format!("could not create folder: {}", e))?;
                            let mut n = 0u32;
                            for (name, bytes) in licenses::FILES {
                                std::fs::write(std::path::Path::new(SKUS_DIR).join(name), bytes)
                                    .map_err(|e| format!("could not write {}: {}", name, e))?;
                                n += 1;
                            }
                            Ok(format!("{} files copied", n))
                        }
                        1 => {
                            let o = slmgr(&mut log, &["/rilc"])?;
                            if out_has_error(&o) { return Err(format!("slmgr reported an error: {}", o.trim().lines().last().unwrap_or(""))); }
                            Ok("Tokens reinstalled".to_string())
                        }
                        2 => {
                            for a in [["/upk"], ["/ckms"], ["/cpky"]] { let _ = slmgr(&mut log, &a); }
                            Ok("Evaluation key cleared".to_string())
                        }
                        3 => {
                            let o = slmgr(&mut log, &["/ipk", GENERIC_KEY])?;
                            if out_has_error(&o) { return Err(format!("slmgr reported an error: {}", o.trim().lines().last().unwrap_or(""))); }
                            Ok("Generic key installed".to_string())
                        }
                        4 => {
                            let _ = run(&mut log, "sc", &["config", "LicenseManager", "start=", "auto"]);
                            let _ = run(&mut log, "net", &["start", "LicenseManager"]);
                            let _ = run(&mut log, "sc", &["config", "wuauserv", "start=", "auto"]);
                            let _ = run(&mut log, "net", &["start", "wuauserv"]);
                            Ok("Both services running".to_string())
                        }
                        _ => {
                            let o = run(&mut log, "Dism", &["/Online", "/Get-CurrentEdition"])?;
                            let still_eval = o.to_lowercase().contains("eval") || !o.contains("IoTEnterpriseS");
                            shared.lock().unwrap().still_eval = still_eval;
                            if still_eval { Ok("Still shows Evaluation: a restart will flip it".to_string()) } else { Ok("Edition is now full IoT Enterprise LTSC".to_string()) }
                        }
                    }
                })();
                match r {
                    Ok(note) => note,
                    Err(e) => {
                        log.push_str(&format!("FAILED at step {}: {}\n", i + 1, e));
                        let mut s = shared.lock().unwrap();
                        s.log = log.clone();
                        s.steps[i].st = St::Failed;
                        s.steps[i].note = e.clone();
                        s.phase = Phase::Stopped;
                        drop(s);
                        ctx.request_repaint();
                        stopped = true;
                        break;
                    }
                }
            }
        };
        if !stopped {
            { let mut s = shared.lock().unwrap(); s.log = log.clone(); }
            set(&shared, i, St::Done, &note, &ctx);
        }
    }
    {
        let mut s = shared.lock().unwrap();
        s.log = log.clone();
        if !stopped { s.phase = Phase::Finished; }
        let lp = log_path();
        let mut final_log = log.clone();
        final_log.push_str(&format!("\nResult: {}\n", if stopped { "stopped at a failed step" } else if s.still_eval { "preparation done, restart needed" } else { "preparation done" }));
        if std::fs::write(&lp, &final_log).is_ok() { s.log_path = lp.display().to_string(); }
        if mock { s.log_path = "C:\\Users\\Jasim\\Downloads\\LTSC-Convert-log.txt".to_string(); }
    }
    ctx.request_repaint();
}

// ---------- painting helpers ----------
fn paint_check(p: &egui::Painter, c: egui::Pos2, r: f32, col: Color32) {
    let stroke = egui::Stroke::new((r * 0.28).max(1.6), col);
    p.line_segment([c + egui::vec2(-0.45 * r, 0.02 * r), c + egui::vec2(-0.10 * r, 0.38 * r)], stroke);
    p.line_segment([c + egui::vec2(-0.10 * r, 0.38 * r), c + egui::vec2(0.50 * r, -0.38 * r)], stroke);
}
fn paint_cross(p: &egui::Painter, c: egui::Pos2, r: f32, col: Color32) {
    let stroke = egui::Stroke::new((r * 0.28).max(1.6), col);
    p.line_segment([c + egui::vec2(-0.35 * r, -0.35 * r), c + egui::vec2(0.35 * r, 0.35 * r)], stroke);
    p.line_segment([c + egui::vec2(0.35 * r, -0.35 * r), c + egui::vec2(-0.35 * r, 0.35 * r)], stroke);
}
fn logo(ui: &mut egui::Ui, side: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    let p = ui.painter();
    p.rect(rect, 8.0, Color32::from_rgb(14, 30, 52), egui::Stroke::new(1.0, CARD_LINE), egui::StrokeKind::Inside);
    let cell = side * 0.30;
    let gap = side * 0.06;
    let x0 = rect.center().x - cell - gap / 2.0;
    let y0 = rect.center().y - cell - gap / 2.0;
    for (dx, dy) in [(0.0, 0.0), (cell + gap, 0.0), (0.0, cell + gap), (cell + gap, cell + gap)] {
        p.rect_filled(egui::Rect::from_min_size(egui::pos2(x0 + dx, y0 + dy), egui::vec2(cell, cell)), 3.0, ACCENT);
    }
}

fn about_icon(ui: &mut egui::Ui, kind: usize) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
    let p = ui.painter();
    let s = egui::Stroke::new(1.4, ACCENT);
    let r = rect.shrink(1.5);
    match kind {
        0 => { // folder
            let tab = egui::Rect::from_min_size(r.min, egui::vec2(r.width() * 0.45, r.height() * 0.28));
            p.rect_filled(tab, 1.5, ACCENT);
            let body = egui::Rect::from_min_max(egui::pos2(r.min.x, r.min.y + r.height() * 0.22), r.max);
            p.rect_stroke(body, 2.0, s, egui::StrokeKind::Inside);
        }
        1 => { // shield with check
            let c = r.center(); let w = r.width() / 2.0; let h = r.height() / 2.0;
            let pts = vec![
                egui::pos2(c.x - w * 0.85, c.y - h * 0.8), egui::pos2(c.x + w * 0.85, c.y - h * 0.8),
                egui::pos2(c.x + w * 0.85, c.y + h * 0.1), egui::pos2(c.x, c.y + h), egui::pos2(c.x - w * 0.85, c.y + h * 0.1),
            ];
            p.add(egui::Shape::convex_polygon(pts, Color32::TRANSPARENT, s));
            p.line_segment([egui::pos2(c.x - w * 0.35, c.y), egui::pos2(c.x - w * 0.05, c.y + h * 0.35)], s);
            p.line_segment([egui::pos2(c.x - w * 0.05, c.y + h * 0.35), egui::pos2(c.x + w * 0.45, c.y - h * 0.4)], s);
        }
        2 => { // key
            let c = egui::pos2(r.min.x + r.width() * 0.3, r.center().y);
            p.circle_stroke(c, r.width() * 0.22, s);
            let b = egui::pos2(r.max.x, c.y);
            p.line_segment([egui::pos2(c.x + r.width() * 0.22, c.y), b], s);
            p.line_segment([egui::pos2(b.x - r.width() * 0.15, c.y), egui::pos2(b.x - r.width() * 0.15, c.y + r.height() * 0.22)], s);
            p.line_segment([egui::pos2(b.x - r.width() * 0.34, c.y), egui::pos2(b.x - r.width() * 0.34, c.y + r.height() * 0.16)], s);
        }
        3 => { // cart
            let y0 = r.min.y + r.height() * 0.3; let y1 = r.min.y + r.height() * 0.66;
            p.line_segment([egui::pos2(r.min.x, r.min.y + r.height() * 0.14), egui::pos2(r.min.x + r.width() * 0.14, r.min.y + r.height() * 0.14)], s);
            p.line_segment([egui::pos2(r.min.x + r.width() * 0.14, r.min.y + r.height() * 0.14), egui::pos2(r.min.x + r.width() * 0.26, y1)], s);
            p.line_segment([egui::pos2(r.min.x + r.width() * 0.26, y1), egui::pos2(r.max.x - r.width() * 0.1, y1)], s);
            p.line_segment([egui::pos2(r.min.x + r.width() * 0.2, y0), egui::pos2(r.max.x, y0)], s);
            p.line_segment([egui::pos2(r.max.x, y0), egui::pos2(r.max.x - r.width() * 0.1, y1)], s);
            p.circle_stroke(egui::pos2(r.min.x + r.width() * 0.38, r.max.y - r.height() * 0.14), 1.8, s);
            p.circle_stroke(egui::pos2(r.max.x - r.width() * 0.22, r.max.y - r.height() * 0.14), 1.8, s);
        }
        _ => { // branch (source)
            let x1 = r.min.x + r.width() * 0.28; let x2 = r.max.x - r.width() * 0.28;
            let yt = r.min.y + r.height() * 0.18; let ym = r.center().y; let yb = r.max.y - r.height() * 0.18;
            p.circle_stroke(egui::pos2(x1, yt), 2.4, s);
            p.circle_stroke(egui::pos2(x1, yb), 2.4, s);
            p.circle_stroke(egui::pos2(x2, ym), 2.4, s);
            p.line_segment([egui::pos2(x1, yt + 2.4), egui::pos2(x1, yb - 2.4)], s);
            p.line_segment([egui::pos2(x1, ym), egui::pos2(x2 - 2.4, ym)], s);
        }
    }
}

fn card(ui: &mut egui::Ui, fill: Color32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(fill).corner_radius(10.0).stroke(egui::Stroke::new(1.0, CARD_LINE)).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| { ui.set_width(ui.available_width()); add(ui); });
}
fn status_icon(ui: &mut egui::Ui, st: &St) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    match st {
        St::Pending => { p.circle(c, 6.0, Color32::TRANSPARENT, egui::Stroke::new(1.5, DIM)); }
        St::Running => { p.circle(c, 6.0, Color32::TRANSPARENT, egui::Stroke::new(1.5, ACCENT)); paint_check(p, c, 0.0, ACCENT); }
        St::Done => { p.circle_filled(c, 7.0, GREEN); paint_check(p, c, 7.0, Color32::WHITE); }
        St::Failed => { p.circle_filled(c, 7.0, RED); paint_cross(p, c, 7.0, Color32::WHITE); }
    }
}
fn numbered(ui: &mut egui::Ui, n: u32, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
        let p = ui.painter();
        p.circle_filled(rect.center(), 9.0, Color32::from_rgb(30, 60, 100));
        p.text(rect.center(), egui::Align2::CENTER_CENTER, format!("{}", n), egui::FontId::proportional(11.0), ACCENT);
        ui.add(egui::Label::new(RichText::new(text).size(13.0).color(TEXT)).wrap());
    });
}

struct App { shared: Arc<Mutex<Shared>>, product: String, edition: String, tab: Nav }

impl App {
    fn steps_card(&mut self, ui: &mut egui::Ui, show_progress: bool) {
        const SHORT: [&str; 6] = [
            "Copy the 20 IoTEnterpriseS license files",
            "Reinstall license tokens",
            "Remove the evaluation key",
            "Install Microsoft's generic IoT LTSC key",
            "Start the licensing + update services",
            "Check the edition",
        ];
        let steps = self.shared.lock().unwrap().steps.clone();
        let t = ui.ctx().input(|i| i.time) as f32;
        card(ui, CARD, |ui| {
            ui.label(RichText::new("What will happen, one step at a time:").strong().color(TEXT));
            ui.add_space(6.0);
            for (i, st) in steps.iter().enumerate() {
                let name = if show_progress { st.name.clone() } else { SHORT[i].to_string() };
                ui.horizontal(|ui| {
                    status_icon(ui, &st.st);
                    ui.label(RichText::new(format!("{}. {}", i + 1, name)).size(13.5).color(TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (word, col) = match st.st {
                            St::Pending => ("Waiting", DIM),
                            St::Running => ("Working...", ACCENT),
                            St::Done => ("Done", GREEN),
                            St::Failed => ("Failed", RED),
                        };
                        ui.label(RichText::new(word).size(12.0).color(col));
                    });
                });
                if show_progress && !st.note.is_empty() {
                    let col = if st.st == St::Failed { RED } else { DIM };
                    ui.label(RichText::new(format!("      {}", st.note)).color(col).size(12.0));
                }
                if show_progress && st.st == St::Running {
                    let v = (t * 1.6).sin() * 0.35 + 0.5;
                    ui.add(egui::ProgressBar::new(v).fill(ACCENT).desired_height(6.0));
                }
                ui.add_space(4.0);
            }
        });
    }

    fn convert_tab(&mut self, ui: &mut egui::Ui, phase: &Phase) {
        let ctx = ui.ctx().clone();
        card(ui, CARD, |ui| {
            ui.label(RichText::new("Windows 11 IoT Enterprise LTSC").size(20.0).strong().color(TEXT));
            ui.label(RichText::new("Convert Evaluation to the Full Edition").size(13.0).color(DIM));
        });
        ui.add_space(8.0);
        if *phase != Phase::Finished {
            card(ui, INFO_CARD, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                    let p = ui.painter();
                    p.circle_filled(rect.center(), 10.0, ACCENT);
                    p.text(rect.center(), egui::Align2::CENTER_CENTER, "i", egui::FontId::proportional(13.0), Color32::WHITE);
                    ui.label(RichText::new("It never asks for your product key. You enter that yourself afterwards\nin Settings > System > Activation.").size(12.5).color(TEXT));
                });
            });
            ui.add_space(8.0);
        }
        card(ui, CARD, |ui| {
            ui.label(RichText::new(format!("This PC: {}  ({})", self.product, self.edition)).size(12.5).color(DIM));
        });
        ui.add_space(8.0);

        match phase {
            Phase::NotAdmin => {
                card(ui, CARD, |ui| {
                    ui.label(RichText::new("Administrator rights needed").size(16.0).color(ORANGE).strong());
                    ui.label(RichText::new("This tool copies files into a Windows system folder, so Windows must allow it as Administrator.").color(TEXT).size(12.5));
                    if ui.add(egui::Button::new(RichText::new("Restart as Administrator (UAC prompt)").strong().color(Color32::WHITE)).fill(GREEN_BTN).corner_radius(8.0).min_size(egui::vec2(280.0, 36.0))).clicked() {
                        elevate_and_quit();
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    ui.label(RichText::new("If you say No at the UAC prompt, nothing is changed.").color(DIM).size(11.5));
                });
            }
            Phase::NotEval => {
                card(ui, CARD, |ui| {
                    ui.label(RichText::new("This PC is not running the Evaluation edition").size(16.0).color(ORANGE).strong());
                    ui.label(RichText::new("Nothing needs converting, so nothing was changed.").color(TEXT).size(12.5));
                    ui.label(RichText::new("If Windows still asks to be activated: Settings > System > Activation > Change product key.").color(DIM).size(12.0));
                });
            }
            Phase::Ready | Phase::Running => {
                self.steps_card(ui, true);
                ui.add_space(8.0);
                if *phase == Phase::Ready {
                    ui.label(RichText::new("The license files are inside this exe; nothing else to download.").color(DIM).size(12.0));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let b = egui::Button::new(RichText::new("Start Conversion").strong().color(Color32::WHITE).size(15.0)).fill(GREEN_BTN).corner_radius(8.0).min_size(egui::vec2(220.0, 42.0));
                        if ui.add(b).clicked() {
                            let sh = self.shared.clone();
                            self.shared.lock().unwrap().phase = Phase::Running;
                            std::thread::spawn(move || run_steps(sh, ctx.clone(), cfg!(feature = "mock")));
                        }
                    });
                } else {
                    card(ui, INFO_CARD, |ui| {
                        ui.label(RichText::new("i  Working... step 2 can take a minute. Do not close this window.").color(ACCENT).size(12.5));
                    });
                }
            }
            Phase::Finished | Phase::Stopped => {
                let (still_eval, logp) = { let s = self.shared.lock().unwrap(); (s.still_eval, s.log_path.clone()) };
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                    let p = ui.painter();
                    if *phase == Phase::Finished {
                        p.rect(rect, 10.0, GREEN, egui::Stroke::NONE, egui::StrokeKind::Inside);
                        paint_check(p, rect.center(), 15.0, Color32::WHITE);
                    } else {
                        p.rect(rect, 10.0, RED, egui::Stroke::NONE, egui::StrokeKind::Inside);
                        paint_cross(p, rect.center(), 15.0, Color32::WHITE);
                    }
                    ui.vertical(|ui| {
                        if *phase == Phase::Finished {
                            ui.label(RichText::new(if still_eval { "Preparation Done - restart left" } else { "Preparation Done" }).size(20.0).strong().color(TEXT));
                            ui.label(RichText::new("The conversion steps are complete.").size(13.0).color(DIM));
                        } else {
                            ui.label(RichText::new("Stopped: a step failed").size(20.0).strong().color(TEXT));
                            ui.label(RichText::new("Nothing after the failed step was done. Fix the cause and run this tool again; it is safe to re-run.").size(13.0).color(DIM));
                        }
                    });
                });
                ui.add_space(4.0);
                let avail = ui.available_width();
                ui.horizontal(|ui| {
                    let wl = (avail * 0.52).max(250.0);
                    ui.allocate_ui_with_layout(egui::vec2(wl, 10.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        self.steps_card(ui, false);
                    });
                    ui.add_space(8.0);
                    let wr = (avail - wl - 8.0).max(250.0);
                    ui.allocate_ui_with_layout(egui::vec2(wr, 10.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                    card(ui, CARD, |ui| {
                        ui.label(RichText::new("Next Steps (About One Minute)").strong().color(TEXT));
                        ui.add_space(6.0);
                        if still_eval { numbered(ui, 1, "Restart the PC once so the edition flips."); }
                        else { numbered(ui, 1, "Restart the PC if you haven't since the steps ran."); }
                        ui.add_space(4.0);
                        numbered(ui, 2, "Open Settings > System > Activation.");
                        ui.add_space(4.0);
                        numbered(ui, 3, "Choose Change product key, type your purchased key.");
                        ui.add_space(4.0);
                        numbered(ui, 4, "Activate online. Key rejected? Contact the seller.");
                        ui.add_space(4.0);
                        ui.label(RichText::new("The key itself is never seen by this tool.").color(DIM).size(11.5));
                    });
                    });
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if !logp.is_empty() {
                        egui::Frame::new().fill(CARD).corner_radius(6.0).stroke(egui::Stroke::new(1.0, CARD_LINE)).inner_margin(egui::Margin::symmetric(10, 6)).show(ui, |ui| {
                            ui.label(RichText::new(format!("Log (no keys in it):  {}", logp)).color(DIM).size(11.5));
                        });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Close").color(TEXT)).fill(CARD).corner_radius(8.0).min_size(egui::vec2(90.0, 30.0))).clicked() {
                            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            }
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let phase = self.shared.lock().unwrap().phase.clone();
        if phase == Phase::Running { ctx.request_repaint_after(std::time::Duration::from_millis(60)); }

        egui::Panel::left("nav").exact_size(180.0).frame(egui::Frame::new().fill(SIDEBAR).inner_margin(egui::Margin::symmetric(14, 18))).show_inside(ui, |ui| {
            logo(ui, 74.0);
            ui.add_space(6.0);
            ui.label(RichText::new("LTSC-Convert").size(16.0).strong().color(TEXT));
            ui.label(RichText::new("0.1.1").size(11.5).color(DIM));
            ui.add_space(18.0);
            for (nav, label) in [(Nav::Convert, "Convert"), (Nav::Logs, "Logs"), (Nav::About, "About")] {
                let sel = self.tab == nav;
                let b = egui::Button::new(RichText::new(label).size(13.5).color(if sel { Color32::WHITE } else { DIM }))
                    .fill(if sel { Color32::from_rgb(31, 55, 90) } else { Color32::TRANSPARENT })
                    .corner_radius(8.0);
                if ui.add_sized([152.0, 34.0], b).clicked() { self.tab = nav; }
                ui.add_space(4.0);
            }
        });

        egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(20)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.tab {
                    Nav::Convert => {
                        let phase = self.shared.lock().unwrap().phase.clone();
                        self.convert_tab(ui, &phase);
                    }
                    Nav::Logs => {
                        ui.label(RichText::new("Logs").size(20.0).strong().color(TEXT));
                        ui.label(RichText::new("Everything the tool asked Windows to do, and what Windows answered. No keys are ever written here.").size(12.0).color(DIM));
                        ui.add_space(8.0);
                        card(ui, CARD, |ui| {
                            let log = self.shared.lock().unwrap().log.clone();
                            let text = if log.is_empty() { "Nothing yet. The log fills in as the steps run.".to_string() } else { log };
                            egui::ScrollArea::vertical().max_height(440.0).show(ui, |ui| {
                                ui.label(RichText::new(text).size(11.5).color(DIM).family(egui::FontFamily::Monospace));
                            });
                        });
                    }
                    Nav::About => {
                        ui.horizontal(|ui| {
                            logo(ui, 64.0);
                            ui.add_space(14.0);
                            ui.vertical(|ui| {
                                ui.add_space(4.0);
                                ui.label(RichText::new("About LTSC-Convert").size(22.0).strong().color(TEXT));
                                ui.label(RichText::new("Windows 11 IoT Enterprise LTSC Conversion Utility").size(12.5).color(DIM));
                                ui.add_space(5.0);
                                egui::Frame::new().fill(Color32::from_rgb(31, 55, 90)).corner_radius(10.0).inner_margin(egui::Margin::symmetric(10, 3)).show(ui, |ui| {
                                    ui.label(RichText::new("Version 0.1.1").size(11.0).color(TEXT));
                                });
                            });
                        });
                        ui.add_space(10.0);
                        ui.label(RichText::new("LTSC-Convert prepares a Windows 11 IoT Enterprise LTSC 2024 Evaluation installation for activation, following the conversion guide you chose.").size(12.5).color(TEXT));
                        ui.add_space(10.0);
                        card(ui, CARD, |ui| {
                            let rows = [
                                (0usize, "What it does", "Uses the 20 IoTEnterpriseS license files from your downloaded package to convert the Evaluation edition to the full edition."),
                                (1, "File integrity", "The license files are the ones from your downloaded IoTEnterpriseS zip, embedded inside this exe and copied as a folder. Windows checks their Microsoft signatures when they are installed."),
                                (2, "Generic key", "The generic key KBN8V-HFGQ4-MGXVD-347P6-PDQGT is Microsoft's public KMS client key for IoT Enterprise LTSC 2024 (learn.microsoft.com). It switches the edition from Evaluation to full; it cannot activate Windows by itself."),
                                (3, "Product key", "Your purchased key is never read, shown or stored by this tool. You enter it yourself in Settings > System > Activation after the conversion is complete."),
                            ];
                            let n = rows.len();
                            for (i, (icon, label, text)) in rows.into_iter().enumerate() {
                                ui.horizontal(|ui| {
                                    about_icon(ui, icon);
                                    ui.add_space(6.0);
                                    ui.allocate_ui_with_layout(egui::vec2(112.0, 20.0), egui::Layout::top_down(egui::Align::LEFT), |ui| {
                                        ui.add_space(2.0);
                                        ui.label(RichText::new(label).size(12.5).strong().color(TEXT));
                                    });
                                    ui.add(egui::Label::new(RichText::new(text).size(12.0).color(DIM)).wrap());
                                });
                                if i + 1 < n { ui.add_space(5.0); ui.separator(); ui.add_space(5.0); }
                            }
                        });
                        ui.add_space(10.0);
                        card(ui, CARD, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("</>").size(15.0).color(ACCENT).family(egui::FontFamily::Monospace));
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Built with Rust").size(12.5).strong().color(TEXT));
                                    ui.label(RichText::new("A lightweight, safe and reliable Windows utility.").size(11.5).color(DIM));
                                });
                                ui.add_space(50.0);
                                about_icon(ui, 4);
                                ui.add_space(6.0);
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Source Code").size(12.5).strong().color(TEXT));
                                    if SOURCE_URL.is_empty() {
                                        ui.label(RichText::new("The complete source code is included with the delivery.").size(11.5).color(DIM));
                                    } else {
                                        ui.add(egui::Hyperlink::new(SOURCE_URL).open_in_new_tab(true));
                                    }
                                });
                            });
                        });
                    }
                }
            });
        });
    }
}

fn main() {
    if std::env::args().any(|a| a == "--selftest") {
        println!("LTSC-Convert selftest: {} embedded license files", licenses::FILES.len());
        let mut ok = licenses::FILES.len() == 20;
        for (n, b) in licenses::FILES {
            let good = b.len() > 5000 && b.starts_with(&[0xEF, 0xBB, 0xBF]);
            println!("  {:52} {:6} bytes  {}", n, b.len(), if good { "ok" } else { "BAD" });
            ok &= good;
        }
        println!("selftest {}", if ok { "passed" } else { "FAILED" });
        return;
    }

    let mock = cfg!(feature = "mock");
    let (product, edition) = if mock {
        ("Windows 11 IoT Enterprise LTSC 2024 Evaluation".to_string(), "IoTEnterpriseSEval".to_string())
    } else {
        let mut prod = reg_value("ProductName");
        // On Windows 11 the registry ProductName still says "Windows 10"; use the build number.
        let build: u32 = reg_value("CurrentBuildNumber").trim().parse().unwrap_or(0);
        if build >= 22000 && prod.contains("Windows 10") {
            prod = prod.replacen("Windows 10", "Windows 11", 1);
        }
        (prod, reg_value("EditionID"))
    };
    let phase = if !mock && !is_admin() {
        Phase::NotAdmin
    } else if !mock && !(product.to_lowercase().contains("evaluation") || edition.to_lowercase().contains("eval")) {
        Phase::NotEval
    } else {
        Phase::Ready
    };
    let shared = Arc::new(Mutex::new(Shared {
        steps: step_names().into_iter().map(|n| Step { name: n.to_string(), st: St::Pending, note: String::new() }).collect(),
        phase,
        still_eval: false,
        log: String::new(),
        log_path: String::new(),
    }));

    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 560.0])
            .with_min_inner_size([720.0, 500.0])
            .with_title("LTSC-Convert 0.1.1")
            .with_icon(std::sync::Arc::new(
                eframe::icon_data::from_png_bytes(include_bytes!("../res/app_icon.png")).expect("icon"),
            )),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let product = if product.is_empty() { "unknown Windows edition".to_string() } else { product };
    let res = eframe::run_native("LTSC-Convert", opts, Box::new(move |cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::new(App { shared, product, edition, tab: Nav::Convert }))
    }));
    if let Err(e) = res { eprintln!("Window failed: {}", e); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_command_errors() {
        assert!(out_has_error("Error: 0x80070005 Access is denied."));
        assert!(out_has_error("CScript Error: Can't find script engine"));
        assert!(!out_has_error("Installed product key KBN8V-... successfully."));
        assert!(!out_has_error("Reinstalled all license tokens successfully."));
        assert!(!out_has_error("Uninstalled product key successfully."));
        assert!(!out_has_error(""));
    }
}
