//! GTA in Taşkent for Windows: one program, no installer, no other files.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(clippy::type_complexity, clippy::too_many_arguments)] // the usual shape of Bevy systems

mod car;
mod city;
mod look;
mod pak;
mod plate;
mod sound;
mod ui;
mod update;
mod view;
mod warm;

use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::window::{PresentMode, WindowMode, WindowResolution};
use shared::physics::Controls;
use std::num::NonZero;

/// Choices for trying the game out, all optional: --alone, --host, --join ADDRESS, --name NAME, --colour N, --window 1280x720, --quality 0..3, --scale PERCENT,
/// --stats, --look 1.5,0.2 (side and height to look from), --at X,Z (where to start), --bench (measures the speed, writes tezlik.txt and quits), --auto "0:1,0,0 5:0,1,0.5" (from second: throttle, brake, steer)
fn main() {
    remember_failures();
    let mut settings = ui::Settings::read();
    let (mut start, mut size, mut auto, mut bench, mut stats, mut side, mut at) = (None, None, None, false, false, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match a.as_str() {
            "--alone" => start = Some(ui::Start::Alone),
            "--host" => start = Some(ui::Start::Host),
            "--join" => start = shared::net::parse_address(&value()).map(ui::Start::Join),
            "--name" => settings.name = shared::net::clean_name(&value()),
            "--colour" => settings.colour = value().parse().unwrap_or(0),
            "--quality" => settings.quality = value().parse().ok().and_then(|i: usize| look::Level::ALL.get(i).copied()).unwrap_or_default(),
            "--scale" => settings.scale = value().parse().unwrap_or(0),
            "--window" => { size = value().split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))); settings.full_screen = false; }
            "--look" => side = value().split_once(',').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])),
            "--at" => at = value().split_once(',').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])),
            "--stats" => stats = true,
            "--bench" => bench = true,
            "--auto" => auto = Some(value().split_whitespace().filter_map(|p| {
                let (t, c) = p.split_once(':')?;
                let c: Vec<f64> = c.split(',').filter_map(|v| v.parse().ok()).collect();
                Some((t.parse().ok()?, Controls { throttle: *c.first()?, brake: *c.get(1)?, steer: *c.get(2)?, handbrake: c.get(3).copied().unwrap_or(0.0) }))
            }).collect()),
            _ => eprintln!("unknown choice: {a}"),
        }
    }
    let (w, h) = size.unwrap_or((1600, 900));
    let window = Window {
        title: "GTA in Taşkent".into(), name: Some("toshkent".into()), resolution: WindowResolution::new(w, h).with_scale_factor_override(1.0),
        mode: if settings.full_screen { WindowMode::BorderlessFullscreen(MonitorSelection::Primary) } else { WindowMode::Windowed },
        present_mode: PresentMode::AutoNoVsync, desired_maximum_frame_latency: NonZero::new(1), ..default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }).set(LogPlugin { filter: "warn,toshkent=info,wgpu=error,naga=warn".into(), ..default() }))
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(look::Quality(settings.quality))
        .insert_resource(car::Auto(auto, 0.0))
        .insert_resource(settings)
        .add_plugins((warm::WarmPlugin, look::LookPlugin, city::CityPlugin, car::CarPlugin, view::ViewPlugin, ui::UiPlugin, sound::SoundPlugin));
    if let Some(s) = start { app.insert_resource(s); }
    app.insert_resource(ui::Stats(stats));
    app.insert_resource(ui::At(at));
    app.add_systems(Update, plate::put_on);
    app.insert_resource(if bench { update::Update::default() } else { update::Update::start() });
    app.world_mut().resource_mut::<view::Chase>().fixed = side;
    if bench { let mut b = app.world_mut().resource_mut::<view::Bench>(); b.quit = true; b.begin(); }
    app.run();
}

/// The program has no console: what went wrong is written to xato.txt in the player's folder
fn remember_failures() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |p| {
        if let Some(d) = ui::folder() { let _ = std::fs::write(d.join("xato.txt"), format!("GTA in Taşkent {}\n{p}\n{}", env!("CARGO_PKG_VERSION"), std::backtrace::Backtrace::capture())); }
        usual(p);
        if std::thread::current().name() == Some("main") { tell("O‘yin to‘xtab qoldi. Videokarta drayverini yangilab ko‘ring. Sababi shu papkadagi xato.txt da:\n%APPDATA%\\GTA in Tashkent"); }
    }));
}

/// A plain window of the system, for when the game itself can draw nothing
#[cfg(all(windows, not(debug_assertions)))]
fn tell(text: &str) {
    #[link(name = "user32")]
    unsafe extern "system" { fn MessageBoxW(owner: *const u8, text: *const u16, title: *const u16, kind: u32) -> i32; }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("GTA in Taşkent"));
    // SAFETY: both strings end with a zero and live until the window is closed
    unsafe { MessageBoxW(std::ptr::null(), text.as_ptr(), title.as_ptr(), 0x10); }
}
#[cfg(not(all(windows, not(debug_assertions))))]
fn tell(text: &str) { eprintln!("{text}"); }
