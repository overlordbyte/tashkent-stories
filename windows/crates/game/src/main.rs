//! Tashkent Stories for Windows and macOS: one program, no installer, no other files.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(clippy::type_complexity, clippy::too_many_arguments)] // the usual shape of Bevy systems

mod arms;
mod bank;
mod badge;
mod balls;
mod atlas;
mod bc;
mod boot;
mod car;
mod city;
mod crumple;
mod damage;
mod feats;
mod foley;
mod games;
mod day;
#[cfg(windows)]
mod install;
mod lamps;
mod garage;
mod tracks;
mod traffic;
mod lan;
mod look;
mod medics;
mod memory;
mod metro;
mod minds;
mod missions;
mod pak;
mod people;
mod phone;
mod rain;
mod places;
mod plate;
mod police;
mod radio;
mod shade;
mod posts;
mod sound;
mod speaker;
mod voice;
mod street;
mod synth;
mod trouble;
mod tuning;
mod ui;
mod update;
mod view;
mod way;
mod warm;
mod water;
mod craft;

use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::{RenderPlugin, settings::RenderCreation};
use bevy::window::{PresentMode, WindowMode, WindowResolution};
use shared::physics::Controls;
use std::num::NonZero;

/// Choices for trying the game out, all optional: --alone, --host, --join ADDRESS, --name NAME, --colour N, --car NAME (from cars.json; tried out, not owned), --garage 0..7 (begins inside that garage), --door 0..7 (in the car before its door), --window 1280x720, --quality 0..3, --scale PERCENT,
/// --stats, --look 1.5,0.2 (side and height to look from), --eye X,Y,Z,X,Y,Z (stand there, look there), --at X,Z (where to start), --bench (measures the speed, writes tezlik.txt and quits), --auto "0:1,0,0 5:0,1,0.5" (from second: throttle, brake, steer),
/// --fight "2:arm,9 3:aim 4:fire 5:rest" (weapon by number, aim on and off, trigger; also load, punch, face, car, look,YAW,PITCH, kerb,M and street,M to go to a vehicle),
/// --tour STATION,STOPS,SIT (rides the metro by itself: number of the station, how many stops, 1 to sit down; 0 stops only stands on the platform),
/// --hour 21.5 (the clock stands still there), --rain 0..1,
/// --radio 8,20 (turns the car radio on to the next station at these seconds),
/// --map X,Z,ZOOM (begins with the big map open; ZOOM is points for a metre, 0.14 .. 6), --mark X,Z (with a mark there),
/// --mission NAME (begins with it: issiq-non, nahorgi-osh, ...), --play (missions play themselves),
/// --place 0..22 (at the door of this place with plenty of money that is not saved; 0,buy buys by itself, 7,rob robs, 0,stand waits outside),
/// --bank rob, look, leave, die, caught or stand (before the bank; robs it by itself, only talks, goes without a bag, is shot, waits for the police with the bag),
/// --feat cup,N or ramp,N or show (beside this golden piyola; before this ramp in a car; a prize is shown),
/// --match 0,3,1 (a match with friends: number of the mode, then the places of the choices; whoever is asked says yes, and it plays itself as far as it can),
/// --job taxi or courier (works by itself; also with what goes wrong half way with each order: taxi,cancel,leave,end  courier,die  courier,foot), --phone "2:t 3:down 4:enter 9:note,uy" (keys from second .. on, see phone::Trial),
/// --balls penalty,2,win,5000,again (at this ring of the ball games, 1..3, with money that is not saved: card, play, win or lose, a stake, and after two balls leave, walk, police, fall or die; armed: with a weapon in the hands),
/// --folk box, ram, hunt, tail or gun (picks quarrels with people by itself, minds/trial.rs),
/// --velo (gets on a bicycle and rides it by itself),
/// --walk "0:0,1,1 3:use 9:jump" (from second: right, ahead, pace 0..2; or a key), --character N, --stars 5,2 (after so many seconds so many stars), --heli auto, land, jump, crash, boat or an own plan like 0/"4:1,0,0,0 20:use" (gets in and flies by itself, see craft::Trial; the number says which one), --plane fly, land, jump, crash, stall, tour or an own plan (1/fly: the one at Tuzel), --swim (into the nearest water and across it by itself), --medics 5 (after so many seconds people nearby fall down hurt and dead, and the ambulance comes; 5,steal 5,shoot 5,ambush: the player takes the van, shoots the doctor, or the driver on the way), --cruise 70 (the car drives round the city by itself, up to so many km/h)
fn main() {
    #[cfg(all(windows, not(debug_assertions)))]
    if install::begin() { return; }
    let tries = std::env::args().skip_while(|a| a != "--tries").nth(1).and_then(|n| n.parse().ok()).unwrap_or(0);
    trouble::begin(tries);
    memory::begin();
    let mut settings = ui::Settings::read();
    let (mut card, mut lighter, mut full) = (None, false, None);
    let (mut start, mut size, mut auto, mut bench, mut stats, mut side, mut post, mut at, mut fleet, mut plan, mut drill, mut tour, mut stars, mut cruise, mut help) = (None, None, None, false, false, None, Vec::new(), None, None, people::hero::Plan::default(), arms::Drill::default(), metro::Tour::default(), None, None, None);
    let (mut hour, mut trial, mut shop) = ((None, None), missions::Trial::default(), tuning::Trial::default());
    let mut trick = medics::Trick::None;
    let mut dial = radio::Tuner::default();
    let mut chart = atlas::Trial::default();
    let mut ring = phone::Trial::default();
    let mut party = games::Trial::default();
    let mut tone = false;
    let mut place = (None, places::Drill::None);
    let (mut swim, mut air) = (false, craft::Trial::default());
    let mut feat = feats::Trial::default();
    let mut yard = balls::Trial::default();
    let mut folk = String::new();
    let mut rob = bank::Trial::None;
    let mut args = std::env::args().skip(1);
    let mut hurt = damage::Trouble::default();
    while let Some(a) = args.next() {
        let mut value = || args.next().unwrap_or_default();
        match a.as_str() {
            "--alone" => start = Some(ui::Start::Alone),
            "--host" => start = Some(ui::Start::Host),
            "--join" => start = shared::net::parse_address(&value()).map(ui::Start::Join),
            "--name" => settings.name = shared::net::clean_name(&value()),
            "--colour" => settings.colour = value().parse().unwrap_or(0),
            "--car" => { let v = value(); shop.car = car::KINDS.iter().position(|k| k.entry.id == v).or(v.parse().ok()).map(|k| k as u8); }
            "--garage" | "--door" => { shop.seated = a == "--door"; let n = value().parse().unwrap_or(1).min(tuning::places::ALL.len() - 1); shop.garage = Some(n); let [x, z, _] = tuning::places::ALL[n].pad(); at = Some([x, z]); }
            "--quality" => settings.quality = value().parse().ok().and_then(|i: usize| look::Level::ALL.get(i).copied()).unwrap_or_default(),
            "--scale" => settings.scale = value().parse().unwrap_or(0),
            "--window" => { size = value().split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))); settings.full_screen = false; }
            "--look" => side = value().split_once(',').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])),
            "--eye" => post = value().split(';').filter_map(|e| <[f32; 6]>::try_from(e.split(',').filter_map(|v| v.parse().ok()).collect::<Vec<f32>>()).ok()).collect(),
            "--fleet" => fleet = value().split_once(',').and_then(|(a, b)| Some(car::Fleet([a.parse().ok()?, b.parse().ok()?]))),
            "--at" => at = value().split_once(',').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])),
            "--walk" => plan = people::hero::Plan::read(&value()),
            "--fight" => drill = arms::Drill::read(&value()),
            "--folk" => folk = value(),
            "--tour" => tour.plan = <[i32; 3]>::try_from(value().split(',').filter_map(|v| v.parse().ok()).collect::<Vec<i32>>()).ok(),
            "--character" => settings.look = value().parse().unwrap_or(0),
            "--hurt" => hurt = damage::Trouble::read(&value()),
            "--hour" => hour.0 = value().parse().ok(),
            "--rain" => hour.1 = value().parse().ok(),
            "--mission" => trial.id = Some(value()),
            "--play" => trial.play = true,
            "--radio" => dial.0 = value().split(',').filter_map(|t| t.parse().ok()).collect(),
            "--map" => chart.view = <[f32; 3]>::try_from(value().split(',').filter_map(|v| v.parse().ok()).collect::<Vec<f32>>()).ok(),
            "--mark" => chart.mark = value().split_once(',').and_then(|(a, b)| Some([a.parse().ok()?, b.parse().ok()?])),
            "--place" => { let v = value(); let mut v = v.split(','); let n = v.next().and_then(|n| n.parse().ok()).unwrap_or(0).min(places::spots::ALL.len() - 1); place = (Some(n), match v.next() { Some("buy") => places::Drill::Buy, Some("rob") => places::Drill::Rob, Some("stand") => places::Drill::None, _ => places::Drill::Open }); at = Some(places::spots::ALL[n].pad()); if place.1 == places::Drill::Rob { drill = arms::Drill::read(&format!("4:arm,3 5:look,{:.3},0.03 6:aim 13:aim", places::spots::ALL[n].heading + std::f64::consts::PI)); } }
            "--bank" => { rob = bank::Trial::read(&value()); at = Some(bank::spot::AT.point(0.0, 9.0)); }
            "--feat" => { let v = value(); let (a, b) = v.split_once(',').unwrap_or((&v, "0")); feat = feats::Trial::read(a, b.parse().unwrap_or(0)); at = feat.start(); }
            "--tone" => tone = true,
            "--match" => party = games::Trial::read(&value()),
            "--balls" => { yard = balls::Trial::read(&value()); at = yard.start(); }
            "--job" => ring.job = Some(value()),
            "--phone" => ring.script(&value()),
            "--tries" => { value(); }
            "--lighter" => lighter = true,
            "--full" => full = value().parse().ok(),
            "--saving" => memory::set(value().parse().unwrap_or(0)),
            "--memory" => card = value().parse().ok(),
            "--stars" => stars = value().split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))),
            "--medics" => { let v = value(); let (t, what) = v.split_once(',').unwrap_or((&v, "")); help = t.parse().ok(); trick = match what { "steal" => medics::Trick::Steal, "shoot" => medics::Trick::Shoot, "ambush" => medics::Trick::Ambush, _ => medics::Trick::None }; }
            "--cruise" => cruise = value().parse().ok(),
            "--swim" => swim = true,
            "--heli" | "--boat" => air = craft::Trial::read(&value()),
            "--plane" => air = craft::Trial::plane(&value()),
            "--stats" => stats = true,
            // gets on a bicycle and rides: calmly, a turn each way, a sprint until tired, brakes, a bell is H
            "--velo" => {
                shop.car = Some(car::kind("chigirtka"));
                plan = people::hero::Plan::read("2:own 60:use");
                auto = Some([(0.0, 0.0, 0.0, 0.0), (5.0, 0.6, 0.0, 0.0), (11.0, 0.6, 0.0, 0.5), (12.5, 0.6, 0.0, -0.5), (14.0, 1.0, 0.0, 0.0), (40.0, 0.0, 0.0, 0.0), (44.0, 0.0, 1.0, 0.0), (52.0, 0.0, 0.0, 0.0)].map(|(t, throttle, brake, steer)| (t, Controls { throttle, brake, steer, handbrake: 0.0 })).to_vec());
            }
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
        title: "Tashkent Stories".into(), name: Some("toshkent".into()), resolution: WindowResolution::new(w, h).with_scale_factor_override(1.0),
        mode: if settings.full_screen { WindowMode::BorderlessFullscreen(MonitorSelection::Primary) } else { WindowMode::Windowed },
        present_mode: PresentMode::AutoNoVsync, desired_maximum_frame_latency: NonZero::new(1), ..default()
    };
    let mut app = App::new();
    // something that is gone already is worth a line in the log, not the end of the game
    app.set_error_handler(bevy::ecs::error::warn);
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }).set(LogPlugin { filter: "warn,toshkent=info,toshkent::police=debug,toshkent::medics=debug,toshkent::water=debug,bevy_render::renderer=info,wgpu=error,naga=warn,symphonia_bundle_mp3=error".into(), custom_layer: trouble::journal, ..default() })
        .set(RenderPlugin { render_creation: RenderCreation::Automatic(Box::new(trouble::drawing())), ..default() }))
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(look::Quality(settings.quality))
        .insert_resource(car::Auto(auto, 0.0))
        .insert_resource(settings)
        .add_plugins(((memory::MemoryPlugin, warm::WarmPlugin), (day::DayPlugin, lamps::LampsPlugin, rain::RainPlugin), look::LookPlugin, city::CityPlugin, (car::CarPlugin, damage::DamagePlugin, tracks::TracksPlugin, posts::PostsPlugin), lan::LanPlugin, people::PeoplePlugin, (arms::ArmsPlugin, bank::BankPlugin), metro::MetroPlugin, (police::PolicePlugin, medics::MedicsPlugin), view::ViewPlugin, ui::UiPlugin, (sound::SoundPlugin, foley::FoleyPlugin, radio::RadioPlugin, street::plugin, water::WaterPlugin, craft::CraftPlugin), missions::MissionsPlugin, (tuning::TuningPlugin, badge::BadgePlugin, atlas::AtlasPlugin, phone::PhonePlugin, places::PlacesPlugin, feats::FeatsPlugin)));
    // a long picture slows the game down for a moment instead of making it jump
    app.world_mut().resource_mut::<Time<Virtual>>().set_max_delta(std::time::Duration::from_millis(100));
    app.insert_resource(trouble::drawing_errors());
    app.insert_resource(memory::Pretend(card));
    if let Some(s) = full { app.insert_resource(memory::Full(s)); }
    if lighter { app.insert_resource(memory::Lighter); }
    if let Some(s) = start { app.insert_resource(s); }
    app.insert_resource(ui::Stats(stats));
    if let Some(f) = fleet { app.insert_resource(f); }
    app.insert_resource(ui::At(at));
    { let mut t = app.world_mut().resource_mut::<places::Trial>(); (t.place, t.what) = place; }
    app.world_mut().resource_mut::<day::Day>().fixed = hour;
    app.insert_resource(water::Trial(swim));
    app.insert_resource(air);
    app.insert_resource(plan);
    app.insert_resource(hurt);
    app.insert_resource(drill);
    app.insert_resource(minds::trial::Trial(folk));
    app.insert_resource(tour);
    app.insert_resource(trial);
    app.insert_resource(ring);
    app.insert_resource(feat);
    app.insert_resource(yard);
    app.insert_resource(rob);
    app.insert_resource(shop);
    app.world_mut().resource_mut::<police::Police>().trial = stars;
    { let mut m = app.world_mut().resource_mut::<medics::Medics>(); (m.trial, m.trick, m.film) = (help, trick, help.is_some()); }
    if let Some(kmh) = cruise { app.insert_resource(police::Tour::new(kmh)); }
    app.insert_resource(dial);
    app.insert_resource(chart);
    app.add_systems(Update, plate::put_on);
    boot::begin(&mut app);
    // the keys are let go by themselves when the window loses the keyboard, the mouse buttons are not
    app.add_systems(PreUpdate, (|mut lost: MessageReader<bevy::input::keyboard::KeyboardFocusLost>, mut mouse: ResMut<ButtonInput<MouseButton>>| if lost.read().count() > 0 { mouse.release_all(); }).after(bevy::input::InputSystems));
    app.add_plugins(balls::BallsPlugin);
    traffic::plugin(&mut app);
    shade::plugin(&mut app);
    minds::plugin(&mut app);
    games::plugin(&mut app);
    voice::plugin(&mut app);
    app.world_mut().resource_mut::<voice::Voice>().tone = tone;
    app.insert_resource(party);
    app.insert_resource(if bench { update::Update::default() } else { update::Update::start() });
    { let mut c = app.world_mut().resource_mut::<view::Chase>(); (c.fixed, c.post) = (side, post); }
    if bench { let mut b = app.world_mut().resource_mut::<view::Bench>(); b.quit = true; b.begin(); }
    if app.run().is_success() { trouble::closed(); }
}
