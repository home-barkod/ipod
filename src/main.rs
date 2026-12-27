use gtk::prelude::*;
use gtk::{cairo, gdk, gdk_pixbuf::Pixbuf, gio, glib, pango};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    process::Command,
    time::{Duration, Instant},
};

const IMAGE: &[u8] = include_bytes!("ipod.png");
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

const CROP: (f64, f64, f64, f64) = (60.0, 67.0, 348.0, 578.0);
const SCREEN: (f64, f64, f64, f64) = (90.0, 105.0, 286.0, 213.0);
const WHEEL: (f64, f64) = (233.0, 478.0);
const MIN_SCALE: f64 = 0.5;
const MAX_SCALE: f64 = 2.0;

#[derive(Default, Clone)]
struct Track {
    bus: String,
    title: String,
    artist: String,
    playing: bool,
    position: i64,
    length: i64,
}

fn call(bus: &str, path: &str, iface: &str, method: &str, args: Option<&glib::Variant>) -> Option<glib::Variant> {
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .ok()?
        .call_sync(Some(bus), path, iface, method, args, None, gio::DBusCallFlags::NONE, 200, gio::Cancellable::NONE)
        .ok()
}

fn number(v: Option<&glib::Variant>) -> i64 {
    v.and_then(|v| v.get::<i64>().or_else(|| v.get::<u64>().map(|n| n as i64)))
        .unwrap_or(0)
}

fn read_player(bus: &str) -> Option<Track> {
    let reply = call(bus, PATH, "org.freedesktop.DBus.Properties", "GetAll", Some(&(PLAYER,).to_variant()))?;
    let props: HashMap<String, glib::Variant> = reply.child_value(0).get()?;
    let meta: HashMap<String, glib::Variant> = props.get("Metadata").and_then(|v| v.get()).unwrap_or_default();
    let text = |key: &str| meta.get(key).and_then(|v| v.get::<String>()).unwrap_or_default();
    Some(Track {
        bus: bus.to_string(),
        title: text("xesam:title"),
        artist: meta
            .get("xesam:artist")
            .and_then(|v| v.get::<Vec<String>>())
            .map(|a| a.join(", "))
            .unwrap_or_default(),
        playing: props.get("PlaybackStatus").and_then(|v| v.get::<String>()).as_deref() == Some("Playing"),
        position: number(props.get("Position")),
        length: number(meta.get("mpris:length")),
    })
}

fn current_track(last: &str) -> Track {
    let names: Vec<String> = call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "ListNames", None)
        .and_then(|r| r.child_value(0).get())
        .unwrap_or_default();
    let mut players: Vec<Track> = names
        .iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2.") && !n.ends_with(".playerctld"))
        .filter_map(|n| read_player(n))
        .collect();
    players.sort_by_key(|t| (!t.playing, t.bus != last, t.title.is_empty()));
    players.into_iter().next().unwrap_or_default()
}

fn clock(us: i64) -> String {
    let s = us.max(0) / 1_000_000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn text(cr: &cairo::Context, s: &str, size: f64, bold: bool, alpha: f64, x: f64, y: f64, w: f64, align: pango::Alignment) {
    let layout = pangocairo::functions::create_layout(cr);
    let mut font = pango::FontDescription::from_string("Noto Sans");
    font.set_absolute_size(size * pango::SCALE as f64);
    if bold {
        font.set_weight(pango::Weight::Bold);
    }
    layout.set_font_description(Some(&font));
    layout.set_single_paragraph_mode(true);
    layout.set_text(s);
    layout.set_width((w * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    layout.set_alignment(align);
    cr.set_source_rgba(0.92, 0.94, 0.97, alpha);
    cr.move_to(x, y);
    pangocairo::functions::show_layout(cr, &layout);
}

fn marquee(cr: &cairo::Context, s: &str, size: f64, bold: bool, alpha: f64, x: f64, y: f64, w: f64, secs: f64) -> bool {
    const SPEED: f64 = 35.0;
    const PAUSE: f64 = 1.5;
    const GAP: f64 = 45.0;

    let layout = pangocairo::functions::create_layout(cr);
    let mut font = pango::FontDescription::from_string("Noto Sans");
    font.set_absolute_size(size * pango::SCALE as f64);
    if bold {
        font.set_weight(pango::Weight::Bold);
    }
    layout.set_font_description(Some(&font));
    layout.set_single_paragraph_mode(true);
    layout.set_text(s);
    let full = layout.pixel_size().0 as f64;
    cr.set_source_rgba(0.92, 0.94, 0.97, alpha);

    if full <= w {
        cr.move_to(x + (w - full) / 2.0, y);
        pangocairo::functions::show_layout(cr, &layout);
        return false;
    }
    let distance = full + GAP;
    let offset = (secs % (PAUSE + distance / SPEED) - PAUSE).max(0.0) * SPEED;
    let _ = cr.save();
    cr.rectangle(x, y - 4.0, w, size * 2.0);
    cr.clip();
    for copy in [0.0, distance] {
        cr.move_to(x - offset + copy, y);
        pangocairo::functions::show_layout(cr, &layout);
    }
    let _ = cr.restore();
    true
}

fn draw(cr: &cairo::Context, image: &Pixbuf, t: &Track, secs: f64, volume: Option<f64>) -> bool {
    cr.translate(-CROP.0, -CROP.1);
    cr.set_source_pixbuf(image, 0.0, 0.0);
    let _ = cr.paint();

    let (sx, sy, sw, sh) = SCREEN;
    let (x, w) = (sx + 18.0, sw - 36.0);
    use pango::Alignment::{Center, Left, Right};

    let bar = sy + 147.0;
    let line = |done: f64| {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.18);
        cr.rectangle(x, bar, w, 3.0);
        let _ = cr.fill();
        cr.set_source_rgba(0.92, 0.94, 0.97, 1.0);
        cr.rectangle(x, bar, w * done.clamp(0.0, 1.0), 3.0);
        let _ = cr.fill();
    };
    let show_volume = |level: f64| {
        line(level);
        text(cr, "Volume", 12.0, false, 0.6, x, bar + 11.0, w, Left);
        text(cr, &format!("{:.0}%", level * 100.0), 12.0, false, 0.6, x, bar + 11.0, w, Right);
    };

    if t.bus.is_empty() {
        text(cr, "Nothing playing", 17.0, false, 0.6, x, sy + sh / 2.0 - 12.0, w, Center);
        if let Some(level) = volume {
            show_volume(level);
        }
        return false;
    }
    let title = if t.title.is_empty() { "Unknown title" } else { &t.title };
    let title_moves = marquee(cr, title, 21.0, true, 1.0, x, sy + 57.0, w, secs);
    let artist_moves = marquee(cr, &t.artist, 15.0, false, 0.6, x, sy + 90.0, w, secs);

    if let Some(level) = volume {
        show_volume(level);
        return title_moves || artist_moves;
    }
    line(if t.length > 0 { t.position as f64 / t.length as f64 } else { 0.0 });

    text(cr, &clock(t.position), 12.0, false, 0.6, x, bar + 11.0, w, Left);
    if t.length > 0 {
        text(cr, &format!("-{}", clock(t.length - t.position)), 12.0, false, 0.6, x, bar + 11.0, w, Right);
    }
    title_moves || artist_moves
}

fn button_at(x: f64, y: f64) -> Option<&'static str> {
    let (dx, dy) = (x - WHEEL.0, y - WHEEL.1);
    let r = dx.hypot(dy);
    if r <= 38.0 {
        Some("PlayPause")
    } else if r > 114.0 {
        None
    } else if dx.abs() > dy.abs() {
        Some(if dx < 0.0 { "Previous" } else { "Next" })
    } else if dy > 0.0 {
        Some("PlayPause")
    } else {
        None
    }
}

fn pactl(args: &[&str]) -> Option<String> {
    let out = Command::new("pactl").env("LC_ALL", "C").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parent(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat.rsplit(')').next()?.split_whitespace().nth(1)?.parse().ok()
}

fn player_pid(bus: &str) -> Option<u32> {
    let reply = call(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
        "GetConnectionUnixProcessID",
        Some(&(bus,).to_variant()),
    )?;
    let pid: u32 = reply.child_value(0).get()?;
    if bus.ends_with("plasma-browser-integration") {
        parent(pid)
    } else {
        Some(pid)
    }
}

fn belongs_to(stream: &str, bus: &str, pid: Option<u32>) -> bool {
    let value = |key: &str| {
        stream
            .lines()
            .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(" = "))
            .map(|v| v.trim_matches('"').to_lowercase())
    };
    let name = bus
        .trim_start_matches("org.mpris.MediaPlayer2.")
        .split('.')
        .next()
        .unwrap_or_default()
        .to_lowercase();
    if ["application.name", "application.process.binary"].iter().any(|k| value(k).is_some_and(|v| v == name)) {
        return true;
    }
    let mut current = value("application.process.id").and_then(|v| v.parse::<u32>().ok());
    while let (Some(process), Some(target)) = (current, pid) {
        if process == target {
            return true;
        }
        current = parent(process).filter(|p| *p > 1);
    }
    false
}

fn stream_volume(bus: &str, step: i32) -> Option<f64> {
    let list = pactl(&["list", "sink-inputs"])?;
    let pid = player_pid(bus);
    let mut level = None;
    for stream in list.split("Sink Input #").skip(1) {
        if !belongs_to(stream, bus, pid) {
            continue;
        }
        let id = stream.lines().next()?.trim();
        let now: i32 = stream
            .lines()
            .find(|l| l.trim().starts_with("Volume:"))?
            .split('%')
            .next()?
            .split_whitespace()
            .last()?
            .parse()
            .ok()?;
        let new = (now + step).clamp(0, 100);
        pactl(&["set-sink-input-volume", id, &format!("{new}%")])?;
        level = Some(new as f64 / 100.0);
    }
    level
}

fn mpris_volume(bus: &str) -> Option<f64> {
    let reply = call(bus, PATH, "org.freedesktop.DBus.Properties", "GetAll", Some(&(PLAYER,).to_variant()))?;
    let props: HashMap<String, glib::Variant> = reply.child_value(0).get()?;
    props.get("Volume")?.get()
}

fn player_volume(bus: &str, step: i32) -> Option<f64> {
    let new = (mpris_volume(bus)? + step as f64 / 100.0).clamp(0.0, 1.0);
    let args = (PLAYER, "Volume", new.to_variant()).to_variant();
    call(bus, PATH, "org.freedesktop.DBus.Properties", "Set", Some(&args))?;
    mpris_volume(bus)
}

fn change_volume(bus: &str, step: i32) -> Option<f64> {
    stream_volume(bus, step).or_else(|| player_volume(bus, step))
}

fn angle(x: f64, y: f64) -> f64 {
    (y - WHEEL.1).atan2(x - WHEEL.0).to_degrees()
}

fn on_menu(x: f64, y: f64) -> bool {
    let (dx, dy) = (x - WHEEL.0, y - WHEEL.1);
    let r = dx.hypot(dy);
    r > 38.0 && r <= 114.0 && dy < 0.0 && -dy >= dx.abs()
}

fn scale_file() -> std::path::PathBuf {
    glib::user_config_dir().join("ipod-scale")
}

fn set_size(area: &gtk::DrawingArea, scale: f64) {
    area.set_content_width((CROP.2 * scale).round() as i32);
    area.set_content_height((CROP.3 * scale).round() as i32);
}

fn build(app: &gtk::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    let css = gtk::CssProvider::new();
    css.load_from_data("window.ipod { background: transparent; box-shadow: none; }");
    gtk::style_context_add_provider_for_display(
        &gdk::Display::default().expect("no display"),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );

    let loader = gtk::gdk_pixbuf::PixbufLoader::new();
    loader.write(IMAGE).expect("bad image");
    loader.close().expect("bad image");
    let image = loader.pixbuf().expect("bad image");

    let track = Rc::new(RefCell::new(current_track("")));
    let area = gtk::DrawingArea::new();
    let saved = std::fs::read_to_string(scale_file()).ok().and_then(|v| v.trim().parse::<f64>().ok());
    let scale = Rc::new(Cell::new(saved.unwrap_or(1.0).clamp(MIN_SCALE, MAX_SCALE)));
    set_size(&area, scale.get());
    let started = Rc::new(Cell::new(Instant::now()));
    let scrolling = Rc::new(Cell::new(false));
    let volume = Rc::new(Cell::new(None::<(f64, Instant)>));
    area.set_draw_func(glib::clone!(@strong track, @strong started, @strong scrolling, @strong scale, @strong volume => move |_, cr, _, _| {
        cr.scale(scale.get(), scale.get());
        let secs = started.get().elapsed().as_secs_f64();
        let level = volume
            .get()
            .filter(|(_, at)| at.elapsed() < Duration::from_millis(1500))
            .map(|(level, _)| level);
        scrolling.set(draw(cr, &image, &track.borrow(), secs, level));
    }));
    glib::timeout_add_local(Duration::from_millis(33), glib::clone!(@weak area, @strong scrolling => @default-return glib::ControlFlow::Break, move || {
        if scrolling.get() {
            area.queue_draw();
        }
        glib::ControlFlow::Continue
    }));

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("iPod")
        .decorated(false)
        .resizable(false)
        .child(&area)
        .build();
    window.add_css_class("ipod");

    let refresh = Rc::new(glib::clone!(@strong track, @strong started, @weak area => move || {
        let last = track.borrow().bus.clone();
        let next = current_track(&last);
        let changed = {
            let old = track.borrow();
            old.title != next.title || old.artist != next.artist
        };
        if changed {
            started.set(Instant::now());
        }
        *track.borrow_mut() = next;
        area.queue_draw();
    }));

    let circle = Rc::new(Cell::new(None::<(f64, f64, f64, f64)>));
    let drag = gtk::GestureDrag::new();
    drag.connect_drag_begin(glib::clone!(@strong track, @strong refresh, @strong scale, @strong circle, @weak window => move |gesture, x, y| {
        let (ix, iy) = (x / scale.get() + CROP.0, y / scale.get() + CROP.1);
        circle.set(None);
        if on_menu(ix, iy) {
            circle.set(Some((x, y, angle(ix, iy), 0.0)));
        } else if let Some(method) = button_at(ix, iy) {
            let bus = track.borrow().bus.clone();
            if !bus.is_empty() {
                call(&bus, PATH, PLAYER, method, None);
                let refresh = refresh.clone();
                glib::timeout_add_local_once(Duration::from_millis(150), move || refresh());
            }
        } else if let (surface, Some(device)) = (window.surface(), gesture.current_event_device()) {
            if let Ok(toplevel) = surface.downcast::<gdk::Toplevel>() {
                toplevel.begin_move(&device, gesture.current_button() as i32, x, y, gesture.current_event_time());
                gesture.reset();
            }
        }
    }));
    drag.connect_drag_update(glib::clone!(@strong track, @strong scale, @strong circle, @strong volume, @weak area => move |_, dx, dy| {
        let Some((x, y, last, turned)) = circle.get() else { return };
        let now = angle((x + dx) / scale.get() + CROP.0, (y + dy) / scale.get() + CROP.1);
        let delta = (now - last + 540.0) % 360.0 - 180.0;
        let total = turned + delta / 3.6;
        let step = total.trunc() as i32;
        circle.set(Some((x, y, now, total - step as f64)));
        if step != 0 {
            let bus = track.borrow().bus.clone();
            if let Some(level) = change_volume(&bus, step) {
                volume.set(Some((level, Instant::now())));
                area.queue_draw();
            }
        }
    }));
    area.add_controller(drag);

    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    wheel.connect_scroll(glib::clone!(@strong scale, @weak area => @default-return glib::Propagation::Proceed, move |_, _, dy| {
        let new = (scale.get() * (1.0 - 0.08 * dy.clamp(-1.0, 1.0))).clamp(MIN_SCALE, MAX_SCALE);
        scale.set(new);
        set_size(&area, new);
        area.queue_draw();
        let _ = std::fs::write(scale_file(), new.to_string());
        glib::Propagation::Stop
    }));
    area.add_controller(wheel);

    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(glib::clone!(@weak window => @default-return glib::Propagation::Proceed, move |_, key, _, _| {
        if key == gdk::Key::Escape {
            window.close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    }));
    window.add_controller(keys);

    glib::timeout_add_local(Duration::from_millis(500), move || {
        refresh();
        glib::ControlFlow::Continue
    });
    window.present();
}

fn main() -> glib::ExitCode {
    let app = gtk::Application::builder().application_id("io.github.ipod").build();
    app.connect_activate(build);
    app.run()
}
