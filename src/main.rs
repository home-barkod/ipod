use gtk::prelude::*;
use gtk::{cairo, gdk, gdk_pixbuf::Pixbuf, gio, glib, pango};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    process::Command,
    time::{Duration, Instant},
};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

const MIN_SCALE: f64 = 0.5;
const MAX_SCALE: f64 = 2.0;
const SEEK_THRESHOLD: f64 = 15.0;
const SEEK_INTERVAL: Duration = Duration::from_millis(150);
const SEEK_END_MARGIN: i64 = 1_000_000;
const VIEW: (f64, f64) = (286.0, 213.0);

struct Skin {
    name: &'static str,
    image: &'static [u8],
    crop: (f64, f64, f64, f64),
    zoom: f64,
    screen: (f64, f64, f64, f64),
    wheel: (f64, f64),
    outer: f64,
    inner: f64,
    ink: (f64, f64, f64),
    ring_press: (f64, f64),
    center_press: (f64, f64),
}

const LIGHT_INK: (f64, f64, f64) = (0.92, 0.94, 0.97);
const DARK_INK: (f64, f64, f64) = (0.08, 0.09, 0.11);

static SKINS: [Skin; 6] = [
    Skin { name: "clear", image: include_bytes!("ipod.png"), crop: (60.0, 67.0, 348.0, 578.0), zoom: 1.0, screen: (90.0, 105.0, 286.0, 213.0), wheel: (233.0, 478.0), outer: 114.0, inner: 38.0, ink: LIGHT_INK, ring_press: (1.0, 0.22), center_press: (1.0, 0.25) },
    Skin { name: "classic", image: include_bytes!("classic.png"), crop: (0.0, 0.0, 735.0, 1238.0), zoom: 0.467, screen: (60.0, 60.0, 615.0, 468.0), wheel: (366.0, 875.0), outer: 225.0, inner: 82.0, ink: LIGHT_INK, ring_press: (0.0, 0.14), center_press: (1.0, 0.35) },
    Skin { name: "wide", image: include_bytes!("wide.png"), crop: (0.0, 0.0, 735.0, 348.0), zoom: 0.75, screen: (39.0, 42.0, 358.0, 264.0), wheel: (563.0, 172.0), outer: 123.0, inner: 44.0, ink: LIGHT_INK, ring_press: (1.0, 0.22), center_press: (1.0, 0.25) },
    Skin { name: "white", image: include_bytes!("white.png"), crop: (0.0, 0.0, 660.0, 312.0), zoom: 0.9, screen: (43.0, 42.0, 303.0, 227.0), wheel: (504.0, 156.0), outer: 111.0, inner: 40.0, ink: DARK_INK, ring_press: (0.0, 0.12), center_press: (0.0, 0.12) },
    Skin { name: "slim", image: include_bytes!("slim.png"), crop: (0.0, 0.0, 736.0, 1597.0), zoom: 0.388, screen: (40.0, 99.0, 659.0, 551.0), wheel: (368.0, 1071.0), outer: 277.0, inner: 100.0, ink: DARK_INK, ring_press: (1.0, 0.2), center_press: (1.0, 0.25) },
    Skin { name: "bw", image: include_bytes!("bw.png"), crop: (15.0, 6.0, 541.0, 899.0), zoom: 0.643, screen: (62.0, 66.0, 448.0, 332.0), wheel: (285.0, 646.0), outer: 164.0, inner: 59.0, ink: LIGHT_INK, ring_press: (1.0, 0.22), center_press: (1.0, 0.25) },
];

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Menu,
    Previous,
    Next,
    Play,
    Center,
}

impl Skin {
    fn size(&self) -> (f64, f64) {
        (self.crop.2 * self.zoom, self.crop.3 * self.zoom)
    }

    fn point(&self, x: f64, y: f64, scale: f64) -> (f64, f64) {
        let k = scale * self.zoom;
        (x / k + self.crop.0, y / k + self.crop.1)
    }

    fn angle(&self, (x, y): (f64, f64)) -> f64 {
        (y - self.wheel.1).atan2(x - self.wheel.0).to_degrees()
    }

    fn part(&self, (x, y): (f64, f64)) -> Option<Part> {
        let (dx, dy) = (x - self.wheel.0, y - self.wheel.1);
        let r = dx.hypot(dy);
        if r <= self.inner {
            Some(Part::Center)
        } else if r > self.outer {
            None
        } else if dx.abs() > dy.abs() {
            Some(if dx < 0.0 { Part::Previous } else { Part::Next })
        } else if dy > 0.0 {
            Some(Part::Play)
        } else {
            Some(Part::Menu)
        }
    }

    fn highlight(&self, cr: &cairo::Context, part: Part) {
        use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};
        let (cx, cy) = self.wheel;
        let middle = match part {
            Part::Next => Some(0.0),
            Part::Play => Some(FRAC_PI_2),
            Part::Previous => Some(PI),
            Part::Menu => Some(-FRAC_PI_2),
            Part::Center => None,
        };
        cr.new_path();
        let (shade, alpha) = if let Some(a) = middle {
            cr.arc(cx, cy, self.outer, a - FRAC_PI_4, a + FRAC_PI_4);
            cr.arc_negative(cx, cy, self.inner, a + FRAC_PI_4, a - FRAC_PI_4);
            self.ring_press
        } else {
            cr.arc(cx, cy, self.inner, 0.0, TAU);
            self.center_press
        };
        cr.close_path();
        cr.set_source_rgba(shade, shade, shade, alpha);
        let _ = cr.fill();
    }
}

#[derive(Default, Clone)]
struct Track {
    bus: String,
    title: String,
    artist: String,
    playing: bool,
    position: i64,
    length: i64,
    id: String,
}

struct Seek {
    bus: String,
    id: String,
    length: i64,
    target: i64,
    turned: f64,
    active: bool,
    sent: Instant,
}

impl Seek {
    fn new(bus: &str) -> Option<Seek> {
        let now = read_player(bus)?;
        Some(Seek {
            bus: now.bus,
            id: now.id,
            length: now.length,
            target: now.position,
            turned: 0.0,
            active: false,
            sent: Instant::now(),
        })
    }

    fn turn(&mut self, degrees: f64) {
        self.turned += degrees;
        self.active |= self.turned.abs() >= SEEK_THRESHOLD;
        if self.length > 0 {
            let moved = (degrees / 360.0 * self.length as f64) as i64;
            let end = (self.length - SEEK_END_MARGIN).max(0);
            self.target = (self.target + moved).clamp(0, end);
        }
    }

    fn send(&mut self) {
        self.sent = Instant::now();
        if self.length <= 0 {
            return;
        }
        let Some(now) = read_player(&self.bus) else { return };
        if now.id != self.id {
            return;
        }
        match glib::variant::ObjectPath::try_from(self.id.clone()) {
            Ok(id) => call(&self.bus, PATH, PLAYER, "SetPosition", Some(&(id, self.target).to_variant())),
            Err(_) => call(&self.bus, PATH, PLAYER, "Seek", Some(&(self.target - now.position,).to_variant())),
        };
    }
}

enum Turn {
    Volume(f64),
    Seek(Option<Seek>),
    Tap(&'static str),
}

struct Circle {
    x: f64,
    y: f64,
    angle: f64,
    turn: Turn,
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
        id: meta.get("mpris:trackid").and_then(|v| v.str()).unwrap_or_default().to_string(),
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

fn line_of(cr: &cairo::Context, s: &str, size: f64, bold: bool) -> pango::Layout {
    let layout = pangocairo::functions::create_layout(cr);
    let mut options = cairo::FontOptions::new().expect("font options");
    options.set_hint_metrics(cairo::HintMetrics::Off);
    options.set_hint_style(cairo::HintStyle::None);
    pangocairo::functions::context_set_font_options(&layout.context(), Some(&options));
    layout.context_changed();
    let mut font = pango::FontDescription::from_string("Noto Sans");
    font.set_absolute_size(size * pango::SCALE as f64);
    if bold {
        font.set_weight(pango::Weight::Bold);
    }
    layout.set_font_description(Some(&font));
    layout.set_single_paragraph_mode(true);
    layout.set_text(s);
    layout
}

fn paint_line(cr: &cairo::Context, layout: &pango::Layout, x: f64, y: f64) {
    cr.new_path();
    cr.move_to(x, y);
    pangocairo::functions::layout_path(cr, layout);
    let _ = cr.fill();
}

fn text(cr: &cairo::Context, ink: (f64, f64, f64), s: &str, size: f64, bold: bool, alpha: f64, x: f64, y: f64, w: f64, align: pango::Alignment) {
    let layout = line_of(cr, s, size, bold);
    layout.set_width((w * pango::SCALE as f64) as i32);
    layout.set_ellipsize(pango::EllipsizeMode::End);
    layout.set_alignment(align);
    cr.set_source_rgba(ink.0, ink.1, ink.2, alpha);
    paint_line(cr, &layout, x, y);
}

fn marquee(cr: &cairo::Context, ink: (f64, f64, f64), s: &str, size: f64, bold: bool, alpha: f64, x: f64, y: f64, w: f64, secs: f64) -> bool {
    const SPEED: f64 = 35.0;
    const PAUSE: f64 = 1.5;
    const GAP: f64 = 45.0;

    let layout = line_of(cr, s, size, bold);
    let full = layout.size().0 as f64 / pango::SCALE as f64;
    cr.set_source_rgba(ink.0, ink.1, ink.2, alpha);

    if full <= w {
        paint_line(cr, &layout, x + (w - full) / 2.0, y);
        return false;
    }
    let distance = full + GAP;
    let offset = (secs % (PAUSE + distance / SPEED) - PAUSE).max(0.0) * SPEED;
    let _ = cr.save();
    cr.rectangle(x, y - 4.0, w, size * 2.0);
    cr.clip();
    for copy in [0.0, distance] {
        paint_line(cr, &layout, x - offset + copy, y);
    }
    let _ = cr.restore();
    true
}

fn draw(cr: &cairo::Context, skin: &Skin, image: &Pixbuf, t: &Track, secs: f64, volume: Option<f64>, pressed: Option<Part>) -> bool {
    cr.scale(skin.zoom, skin.zoom);
    cr.translate(-skin.crop.0, -skin.crop.1);
    cr.set_source_pixbuf(image, 0.0, 0.0);
    let _ = cr.paint();
    if let Some(part) = pressed {
        skin.highlight(cr, part);
    }

    let (left, top, width, height) = skin.screen;
    let k = (width / VIEW.0).min(height / VIEW.1);
    cr.translate(left + (width - VIEW.0 * k) / 2.0, top + (height - VIEW.1 * k) / 2.0);
    cr.scale(k, k);

    let ink = skin.ink;
    let (sy, sh) = (0.0, VIEW.1);
    let (x, w) = (18.0, VIEW.0 - 36.0);
    use pango::Alignment::{Center, Left, Right};

    let bar = sy + 147.0;
    let line = |done: f64| {
        cr.set_source_rgba(ink.0, ink.1, ink.2, 0.18);
        cr.rectangle(x, bar, w, 3.0);
        let _ = cr.fill();
        cr.set_source_rgba(ink.0, ink.1, ink.2, 1.0);
        cr.rectangle(x, bar, w * done.clamp(0.0, 1.0), 3.0);
        let _ = cr.fill();
    };
    let show_volume = |level: f64| {
        line(level);
        text(cr, ink, "Volume", 12.0, false, 0.6, x, bar + 11.0, w, Left);
        text(cr, ink, &format!("{:.0}%", level * 100.0), 12.0, false, 0.6, x, bar + 11.0, w, Right);
    };

    if t.bus.is_empty() {
        text(cr, ink, "Nothing playing", 17.0, false, 0.6, x, sy + sh / 2.0 - 12.0, w, Center);
        if let Some(level) = volume {
            show_volume(level);
        }
        return false;
    }
    let title = if t.title.is_empty() { "Unknown title" } else { &t.title };
    let title_moves = marquee(cr, ink, title, 21.0, true, 1.0, x, sy + 57.0, w, secs);
    let artist_moves = marquee(cr, ink, &t.artist, 15.0, false, 0.6, x, sy + 90.0, w, secs);

    if let Some(level) = volume {
        show_volume(level);
        return title_moves || artist_moves;
    }
    line(if t.length > 0 { t.position as f64 / t.length as f64 } else { 0.0 });

    text(cr, ink, &clock(t.position), 12.0, false, 0.6, x, bar + 11.0, w, Left);
    if t.length > 0 {
        text(cr, ink, &format!("-{}", clock(t.length - t.position)), 12.0, false, 0.6, x, bar + 11.0, w, Right);
    }
    title_moves || artist_moves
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

fn scale_file() -> std::path::PathBuf {
    glib::user_config_dir().join("ipod-scale")
}

fn set_size(area: &gtk::DrawingArea, skin: &Skin, scale: f64) {
    let (w, h) = skin.size();
    area.set_content_width((w * scale).round() as i32);
    area.set_content_height((h * scale).round() as i32);
}

fn build(app: &gtk::Application, skin: &'static Skin) {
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
    loader.write(skin.image).expect("bad image");
    loader.close().expect("bad image");
    let image = loader.pixbuf().expect("bad image");

    let track = Rc::new(RefCell::new(current_track("")));
    let area = gtk::DrawingArea::new();
    let saved = std::fs::read_to_string(scale_file()).ok().and_then(|v| v.trim().parse::<f64>().ok());
    let scale = Rc::new(Cell::new(saved.unwrap_or(1.0).clamp(MIN_SCALE, MAX_SCALE)));
    set_size(&area, skin, scale.get());
    let target = Rc::new(Cell::new(scale.get()));
    let pressed = Rc::new(Cell::new(None::<(Part, Instant, bool)>));
    let started = Rc::new(Cell::new(Instant::now()));
    let scrolling = Rc::new(Cell::new(false));
    let volume = Rc::new(Cell::new(None::<(f64, Instant)>));
    let circle = Rc::new(RefCell::new(None::<Circle>));
    area.set_draw_func(glib::clone!(@strong track, @strong started, @strong scrolling, @strong volume, @strong pressed, @strong circle => move |_, cr, width, height| {
        let (w, h) = skin.size();
        let fit = (width as f64 / w).min(height as f64 / h);
        cr.scale(fit, fit);
        let secs = started.get().elapsed().as_secs_f64();
        let level = volume
            .get()
            .filter(|(_, at)| at.elapsed() < Duration::from_millis(1500))
            .map(|(level, _)| level);
        let part = pressed
            .get()
            .filter(|(_, at, held)| *held || at.elapsed() < Duration::from_millis(150))
            .map(|(part, _, _)| part);
        let mut shown = track.borrow().clone();
        if let Some(Circle { turn: Turn::Seek(Some(seek)), .. }) = circle.borrow().as_ref() {
            if seek.active && seek.id == shown.id && seek.bus == shown.bus {
                shown.position = seek.target;
            }
        }
        scrolling.set(draw(cr, skin, &image, &shown, secs, level, part));
    }));

    let previous = Cell::new(None::<i64>);
    area.add_tick_callback(glib::clone!(@strong scale, @strong target => move |area, clock| {
        let now = clock.frame_time();
        let elapsed = previous.replace(Some(now)).map_or(0.016, |then| ((now - then) as f64 / 1e6).min(0.05));
        let gap = target.get() - scale.get();
        if gap != 0.0 {
            let next = if gap.abs() < 0.002 { target.get() } else { scale.get() + gap * (1.0 - (-elapsed * 12.0).exp()) };
            scale.set(next);
            set_size(area, skin, next);
            area.queue_draw();
        }
        glib::ControlFlow::Continue
    }));
    area.add_tick_callback(glib::clone!(@strong scrolling => move |area, _| {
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

    let press = Rc::new(glib::clone!(@strong track, @strong refresh => move |method: &str| {
        let bus = track.borrow().bus.clone();
        if !bus.is_empty() {
            call(&bus, PATH, PLAYER, method, None);
            let refresh = refresh.clone();
            glib::timeout_add_local_once(Duration::from_millis(150), move || refresh());
        }
    }));

    let drag = gtk::GestureDrag::new();
    drag.connect_drag_begin(glib::clone!(@strong track, @strong scale, @strong circle, @strong volume, @strong pressed, @weak window, @weak area => move |gesture, x, y| {
        let spot = skin.point(x, y, scale.get());
        circle.replace(None);
        if let Some(part) = skin.part(spot) {
            pressed.set(Some((part, Instant::now(), true)));
            area.queue_draw();
            let start = |turn| Circle { x, y, angle: skin.angle(spot), turn };
            match part {
                Part::Menu => {
                    circle.replace(Some(start(Turn::Volume(0.0))));
                }
                Part::Play => {
                    volume.set(None);
                    let bus = track.borrow().bus.clone();
                    circle.replace(Some(start(Turn::Seek(Seek::new(&bus)))));
                }
                Part::Previous => {
                    circle.replace(Some(start(Turn::Tap("Previous"))));
                }
                Part::Next => {
                    circle.replace(Some(start(Turn::Tap("Next"))));
                }
                Part::Center => {
                    circle.replace(Some(start(Turn::Tap("PlayPause"))));
                }
            }
        } else if let (surface, Some(device)) = (window.surface(), gesture.current_event_device()) {
            if let Ok(toplevel) = surface.downcast::<gdk::Toplevel>() {
                toplevel.begin_move(&device, gesture.current_button() as i32, x, y, gesture.current_event_time());
                gesture.reset();
            }
        }
    }));
    drag.connect_drag_end(glib::clone!(@strong track, @strong refresh, @strong press, @strong circle, @strong pressed, @weak area => move |_, _, _| {
        let finished = circle.take();
        match finished.map(|c| c.turn) {
            Some(Turn::Seek(Some(mut seek))) if seek.active => {
                seek.send();
                if seek.length > 0 && seek.id == track.borrow().id {
                    track.borrow_mut().position = seek.target;
                }
                let refresh = refresh.clone();
                glib::timeout_add_local_once(Duration::from_millis(150), move || refresh());
            }
            Some(Turn::Seek(_)) => press("PlayPause"),
            Some(Turn::Tap(method)) => press(method),
            _ => {}
        }
        if let Some((part, at, _)) = pressed.get() {
            pressed.set(Some((part, at, false)));
            area.queue_draw();
            glib::timeout_add_local_once(Duration::from_millis(160), move || area.queue_draw());
        }
    }));
    drag.connect_drag_update(glib::clone!(@strong track, @strong scale, @strong circle, @strong volume, @weak area => move |_, dx, dy| {
        let mut current = circle.borrow_mut();
        let Some(circle) = current.as_mut() else { return };
        let now = skin.angle(skin.point(circle.x + dx, circle.y + dy, scale.get()));
        let delta = (now - circle.angle + 540.0) % 360.0 - 180.0;
        circle.angle = now;
        match &mut circle.turn {
            Turn::Volume(rest) => {
                let total = *rest + delta / 3.6;
                let step = total.trunc() as i32;
                *rest = total - step as f64;
                if step != 0 {
                    let bus = track.borrow().bus.clone();
                    if let Some(level) = change_volume(&bus, step) {
                        volume.set(Some((level, Instant::now())));
                        area.queue_draw();
                    }
                }
            }
            Turn::Seek(Some(seek)) => {
                seek.turn(delta);
                if seek.active {
                    if seek.sent.elapsed() >= SEEK_INTERVAL {
                        seek.send();
                    }
                    area.queue_draw();
                }
            }
            Turn::Seek(None) | Turn::Tap(_) => {}
        }
    }));
    area.add_controller(drag);

    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    wheel.connect_scroll(glib::clone!(@strong target => @default-return glib::Propagation::Proceed, move |_, _, dy| {
        let new = (target.get() * 1.08_f64.powf(-dy.clamp(-3.0, 3.0))).clamp(MIN_SCALE, MAX_SCALE);
        target.set(new);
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

fn chosen_skin(args: &[String]) -> Option<&'static Skin> {
    let mut name = "clear";
    let mut rest = args.iter().filter(|a| *a != "--check" && *a != "-n");
    while let Some(arg) = rest.next() {
        if arg != "-m" {
            return None;
        }
        name = rest.next()?;
    }
    SKINS.iter().find(|s| s.name == name)
}

fn main() -> glib::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(skin) = chosen_skin(&args) else {
        let names: Vec<&str> = SKINS.iter().map(|s| s.name).collect();
        eprintln!("usage: ipod [-n] [-m {}]", names.join("|"));
        return glib::ExitCode::FAILURE;
    };
    if args.iter().any(|a| a == "--check") {
        return glib::ExitCode::SUCCESS;
    }
    let app = gtk::Application::builder()
        .application_id("io.github.ipod")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.connect_activate(move |app| build(app, skin));
    app.run_with_args::<&str>(&[])
}
