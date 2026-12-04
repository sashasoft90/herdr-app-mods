//! herdr-webview: system webviews (WebView2 on Windows) glued over the Browser panes of the Herdr app.
//!
//! The `webview` mod talks to this helper through small JSON files in one state folder:
//!   view-<id>.json  pane -> helper  {id, pane, visible, x, y, width, height, url}  or  {id, closed: true}
//!                   (x, y, width, height: the pane's content area in Herdr's window px)
//!   cmd-<id>.json   pane -> helper  {seq, action: "go" | "back" | "forward" | "reload" | "devtools", url?}
//!   open.json       link -> helper  {seq, url, pane}   (a Ctrl-click into a tab that has a Browser pane)
//!   info-<id>.json  helper -> pane  {url, title}
//!   config.json     person          {mode: "owned" | "child"}   (default owned)
//!
//! `herdr-webview start <dir>` starts the helper detached and returns at once; `run <dir>` is the helper itself.
//! One helper per user (a named mutex); it quits when Herdr's window is gone.

#![cfg_attr(windows, windows_subsystem = "windows")]

use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Window, WindowBuilder};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

mod win;

#[derive(Deserialize, Clone, Default, Debug)]
struct View {
    #[serde(default)]
    pane: Option<String>,
    #[serde(default)]
    visible: bool,
    #[serde(default)]
    x: f64,
    #[serde(default)]
    y: f64,
    #[serde(default)]
    width: f64,
    #[serde(default)]
    height: f64,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    closed: bool,
}

#[derive(Deserialize)]
struct Cmd {
    seq: serde_json::Value,
    action: String,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Deserialize)]
struct Open {
    seq: serde_json::Value,
    url: String,
    #[serde(default)]
    pane: Option<String>,
}

#[derive(Deserialize, Default)]
struct Config {
    #[serde(default)]
    mode: Option<String>,
}

#[derive(Debug)]
enum UserEvent {
    Url(String, String),
    Title(String, String),
    Navigate(String, String),
}

struct Pane {
    window: Window,
    webview: WebView,
    view: View,
    cmd_seq: Option<serde_json::Value>,
    rect: Option<(i32, i32, i32, i32)>,
    shown: bool,
    url: String,
    title: String,
    info_dirty: bool,
}

struct App {
    dir: PathBuf,
    child_mode: bool,
    herdr: isize,
    herdr_lost: Option<Instant>,
    stamps: HashMap<String, SystemTime>,
    views: HashMap<String, View>,
    panes: HashMap<String, Pane>,
    open_seq: Option<serde_json::Value>,
    context: WebContext,
    proxy: EventLoopProxy<UserEvent>,
}

fn log(dir: &Path, msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("webview.log")) {
        let secs = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "{} {}", secs, msg);
    }
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

impl App {
    fn tick(&mut self, target: &EventLoopWindowTarget<UserEvent>) -> bool {
        // Herdr's window: follow it, and quit a few seconds after it is gone.
        if self.herdr == 0 || !win::is_window(self.herdr) {
            self.herdr = win::find_herdr().unwrap_or(0);
            if self.herdr == 0 {
                let lost = *self.herdr_lost.get_or_insert_with(Instant::now);
                if lost.elapsed() > Duration::from_secs(5) {
                    log(&self.dir, "herdr gone, exiting");
                    return false;
                }
            } else {
                self.herdr_lost = None;
            }
        }

        self.read_views();
        self.read_commands();
        self.read_open();

        // A shown pane without a webview gets one.
        let needy: Vec<String> = self
            .views
            .iter()
            .filter(|(id, v)| v.visible && v.width > 40.0 && v.height > 40.0 && !self.panes.contains_key(*id))
            .map(|(id, _)| id.clone())
            .collect();
        if self.herdr != 0 {
            for id in needy {
                let view = self.views[&id].clone();
                match self.create(target, &id, &view) {
                    Ok(pane) => {
                        log(&self.dir, &format!("created {id}"));
                        self.panes.insert(id, pane);
                    }
                    Err(e) => log(&self.dir, &format!("create {id} failed: {e}")),
                }
            }
        }

        self.place_all();
        self.write_infos();
        true
    }

    fn read_views(&mut self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else { return };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(id) = name.strip_prefix("view-").and_then(|n| n.strip_suffix(".json")) else { continue };
            let id = id.to_string();
            let path = entry.path();
            let Some(stamp) = mtime(&path) else { continue };
            if self.stamps.get(&id) == Some(&stamp) {
                continue;
            }
            let Some(view) = read_json::<View>(&path) else { continue };
            self.stamps.insert(id.clone(), stamp);
            if view.closed {
                if self.panes.remove(&id).is_some() {
                    log(&self.dir, &format!("closed {id}"));
                }
                self.views.remove(&id);
                self.stamps.remove(&id);
                for f in [format!("view-{id}.json"), format!("cmd-{id}.json"), format!("info-{id}.json")] {
                    let _ = std::fs::remove_file(self.dir.join(f));
                }
                continue;
            }
            if let Some(pane) = self.panes.get_mut(&id) {
                pane.view = view.clone();
            }
            self.views.insert(id, view);
        }
    }

    fn read_commands(&mut self) {
        for (id, pane) in self.panes.iter_mut() {
            let path = self.dir.join(format!("cmd-{id}.json"));
            let Some(cmd) = read_json::<Cmd>(&path) else { continue };
            if pane.cmd_seq.as_ref() == Some(&cmd.seq) {
                continue;
            }
            pane.cmd_seq = Some(cmd.seq.clone());
            let wv = &pane.webview;
            let _ = match cmd.action.as_str() {
                "go" => cmd.url.as_deref().map(|u| wv.load_url(&normalize(u))).unwrap_or(Ok(())),
                "back" => wv.evaluate_script("history.back()"),
                "forward" => wv.evaluate_script("history.forward()"),
                "reload" => wv.reload(),
                "devtools" => {
                    wv.open_devtools();
                    Ok(())
                }
                _ => Ok(()),
            };
        }
    }

    fn read_open(&mut self) {
        let Some(open) = read_json::<Open>(&self.dir.join("open.json")) else { return };
        if self.open_seq.as_ref() == Some(&open.seq) {
            return;
        }
        let first = self.open_seq.is_none();
        self.open_seq = Some(open.seq.clone());
        if first {
            return; // a request from before this helper started
        }
        let target = self.panes.values().find(|p| p.view.pane.is_some() && p.view.pane == open.pane);
        if let Some(pane) = target {
            let _ = pane.webview.load_url(&normalize(&open.url));
        }
    }

    fn create(&mut self, target: &EventLoopWindowTarget<UserEvent>, id: &str, view: &View) -> Result<Pane, String> {
        use tao::platform::windows::WindowBuilderExtWindows;
        let mut builder = WindowBuilder::new()
            .with_title("Herdr Browser")
            .with_decorations(false)
            .with_visible(false)
            .with_resizable(false)
            .with_skip_taskbar(true)
            .with_undecorated_shadow(false);
        builder = if self.child_mode { builder.with_parent_window(self.herdr) } else { builder.with_owner_window(self.herdr) };
        let window = builder.build(target).map_err(|e| e.to_string())?;

        let url = normalize(view.url.as_deref().unwrap_or("about:blank"));
        let (p1, p2, p3) = (self.proxy.clone(), self.proxy.clone(), self.proxy.clone());
        let (i1, i2, i3) = (id.to_string(), id.to_string(), id.to_string());
        let webview = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_url(&url)
            .with_devtools(true)
            .with_navigation_handler(move |u| {
                let _ = p1.send_event(UserEvent::Url(i1.clone(), u));
                true
            })
            .with_document_title_changed_handler(move |t| {
                let _ = p2.send_event(UserEvent::Title(i2.clone(), t));
            })
            // target=_blank and window.open: open in this pane instead of a new window.
            .with_new_window_req_handler(move |u, _features| {
                let _ = p3.send_event(UserEvent::Navigate(i3.clone(), u));
                NewWindowResponse::Deny
            })
            .build(&window)
            .map_err(|e| e.to_string())?;
        Ok(Pane {
            window,
            webview,
            view: view.clone(),
            cmd_seq: read_json::<Cmd>(&self.dir.join(format!("cmd-{id}.json"))).map(|c| c.seq),
            rect: None,
            shown: false,
            url: url.clone(),
            title: String::new(),
            info_dirty: true,
        })
    }

    fn place_all(&mut self) {
        let iconic = self.herdr == 0 || win::is_iconic(self.herdr);
        let scale = if self.herdr != 0 { win::dpi(self.herdr) as f64 / 96.0 } else { 1.0 };
        let origin = if self.herdr != 0 && !self.child_mode { win::client_origin(self.herdr) } else { (0, 0) };
        for pane in self.panes.values_mut() {
            let v = &pane.view;
            let show = !iconic && v.visible && v.width > 40.0 && v.height > 40.0;
            let hwnd = win::hwnd_of(&pane.window);
            if !show {
                if pane.shown {
                    win::hide(hwnd);
                    pane.shown = false;
                }
                continue;
            }
            let rect = (
                origin.0 + (v.x * scale).round() as i32,
                origin.1 + (v.y * scale).round() as i32,
                (v.width * scale).round() as i32,
                (v.height * scale).round() as i32,
            );
            if pane.rect != Some(rect) || !pane.shown {
                win::place(hwnd, rect);
                pane.rect = Some(rect);
                pane.shown = true;
            }
        }
    }

    fn write_infos(&mut self) {
        for (id, pane) in self.panes.iter_mut() {
            if !pane.info_dirty {
                continue;
            }
            pane.info_dirty = false;
            let info = serde_json::json!({ "url": pane.url, "title": pane.title });
            let _ = std::fs::write(self.dir.join(format!("info-{id}.json")), info.to_string());
        }
    }

    fn user_event(&mut self, e: UserEvent) {
        match e {
            UserEvent::Url(id, u) => {
                if let Some(p) = self.panes.get_mut(&id) {
                    p.url = u;
                    p.info_dirty = true;
                }
            }
            UserEvent::Title(id, t) => {
                if let Some(p) = self.panes.get_mut(&id) {
                    p.title = t;
                    p.info_dirty = true;
                }
            }
            UserEvent::Navigate(id, u) => {
                if let Some(p) = self.panes.get(&id) {
                    let _ = p.webview.load_url(&u);
                }
            }
        }
    }
}

/// "localhost:5173" -> "http://localhost:5173", "example.com" -> "https://example.com", words -> a search.
fn normalize(input: &str) -> String {
    let s = input.trim();
    if s.is_empty() {
        return "about:blank".into();
    }
    if s.contains("://") || s.starts_with("about:") || s.starts_with("data:") || s.starts_with("file:") {
        return s.into();
    }
    let host = s.split(['/', '?', '#']).next().unwrap_or("");
    let local = host.starts_with("localhost") || host.starts_with("127.") || host.starts_with("0.0.0.0") || host.starts_with('[');
    if local {
        return format!("http://{s}");
    }
    if !s.contains(' ') && host.contains('.') {
        return format!("https://{s}");
    }
    let q: String = s
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("https://www.bing.com/search?q={q}")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (cmd, dir) = match (args.get(1), args.get(2)) {
        (Some(c), Some(d)) => (c.clone(), PathBuf::from(d)),
        _ => {
            eprintln!("usage: herdr-webview start|run <state-dir>");
            std::process::exit(2);
        }
    };
    let _ = std::fs::create_dir_all(&dir);
    match cmd.as_str() {
        "start" => {
            if let Err(e) = win::spawn_detached(&dir) {
                eprintln!("herdr-webview: could not start: {e}");
                std::process::exit(1);
            }
        }
        "run" => run(dir),
        _ => {
            eprintln!("usage: herdr-webview start|run <state-dir>");
            std::process::exit(2);
        }
    }
}

fn run(dir: PathBuf) {
    if !win::single_instance() {
        return;
    }
    let config: Config = read_json(&dir.join("config.json")).unwrap_or_default();
    let child_mode = config.mode.as_deref() == Some("child");
    log(&dir, &format!("started, mode {}", if child_mode { "child" } else { "owned" }));

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let data = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("herdr-webview");
    let mut app = App {
        dir,
        child_mode,
        herdr: 0,
        herdr_lost: None,
        stamps: HashMap::new(),
        views: HashMap::new(),
        panes: HashMap::new(),
        open_seq: None,
        context: WebContext::new(Some(data)),
        proxy: event_loop.create_proxy(),
    };
    event_loop.run(move |event, target, control_flow| {
        match event {
            Event::NewEvents(StartCause::Init) | Event::NewEvents(StartCause::ResumeTimeReached { .. }) => {
                if !app.tick(target) {
                    app.panes.clear();
                    *control_flow = ControlFlow::Exit;
                    return;
                }
            }
            Event::UserEvent(e) => app.user_event(e),
            _ => {}
        }
        if *control_flow != ControlFlow::Exit {
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(30));
        }
    });
}
