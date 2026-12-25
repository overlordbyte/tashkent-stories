//! Keeps the game inside the memory of the graphics card. Shapes and pictures lie there in small blocks; before it is full the game
//! sees less far, and takes the picture smaller. See `trouble.rs` for what happens when it did not help.

use bevy::prelude::*;
use bevy::render::error_handler::{ErrorType, RenderError, RenderErrorHandler};
use bevy::render::mesh::allocator::{MeshAllocator, MeshAllocatorSettings};
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};
use bevy::render::slab_allocator::SlabAllocatorSettings;
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::render::settings::MemoryHints;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed};

const MB: u64 = 1 << 20;
/// How much is given up to save memory: 0 nothing, `MOST` as much as there is
pub const MOST: u8 = 3;
static THRIFT: AtomicU8 = AtomicU8::new(0);
/// Bytes on the card: all that is reserved, the part that is in use, shapes
static HELD: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];

pub fn thrift() -> u8 { THRIFT.load(Relaxed) }
pub fn set(n: u8) { THRIFT.store(n.min(MOST), Relaxed); }
fn file() -> Option<std::path::PathBuf> { crate::trouble::file("xotira.txt") }
/// The next starts of this version begin with it. A newer version may need less, so it finds out by itself
pub fn keep(n: u8) { if let Some(f) = file() { let _ = std::fs::write(f, format!("{} {}", n.min(MOST), env!("CARGO_PKG_VERSION"))); } }
pub fn begin() { if let Some(n) = file().and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| read(&t)) { set(n); } }
fn read(t: &str) -> Option<u8> { t.trim().split_once(' ').filter(|w| w.1 == env!("CARGO_PKG_VERSION")).and_then(|w| w.0.parse().ok()) }
/// The player has chosen the quality: what was given up is tried again
pub fn forget() { set(0); if let Some(f) = file() { let _ = std::fs::remove_file(f); } }
/// Share of the distance that is still seen
pub fn sight() -> f32 { [1.0, 0.8, 0.62, 0.5][thrift() as usize] }
/// Streets behind the player stay this far beyond the sight, metres
pub fn behind() -> f32 { [800.0, 300.0, 150.0, 100.0][thrift() as usize] }
/// The largest picture, as a share of the window
pub fn picture() -> f32 { [1.0, 1.0, 0.85, 0.7][thrift() as usize] }

/// Blocks that a card is asked for. The usual ones are 128 to 256 MB, half of them empty
pub fn hints() -> MemoryHints { MemoryHints::Manual { suballocated_device_memory_block_size: 16 * MB..64 * MB } }

/// A block of shapes that is full is copied into a larger one, and for a moment both are there. The usual ones grow up to 512 MB:
/// on a card with 2 GB that moment was the end of the game (0.1.6, 25 December 2026). Small ones never need much at once,
/// and go away again when their streets do.
fn blocks() -> MeshAllocatorSettings {
    MeshAllocatorSettings { slab_allocator_settings: SlabAllocatorSettings { min_slab_size: MB, max_slab_size: 16 * MB, large_threshold: 8 * MB, growth_factor: 2.0 }, ..default() }
}

fn count(device: Res<RenderDevice>, shapes: Res<MeshAllocator>, mut wait: Local<u32>) {
    *wait += 1;
    if *wait % 20 != 1 { return; }
    if let Some(r) = device.wgpu_device().generate_allocator_report() { HELD[0].store(r.total_reserved_bytes, Relaxed); HELD[1].store(r.total_allocated_bytes, Relaxed); }
    HELD[2].store(shapes.slabs_size(), Relaxed);
}

/// What this program may use of the card's memory now, and what it does use, in bytes. The system counts other programs in
#[cfg(windows)]
fn room(vendor: u32, device: u32) -> Option<(u64, u64)> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3, IDXGIFactory1};
    use windows::core::Interface;
    // SAFETY: plain questions to the system; everything it hands out is given back when dropped
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        (0..).map_while(|i| f.EnumAdapters1(i).ok()).find_map(|a| {
            let d = a.GetDesc1().ok()?;
            if (d.VendorId, d.DeviceId) != (vendor, device) { return None; }
            let mut m = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            a.cast::<IDXGIAdapter3>().ok()?.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut m).ok()?;
            (m.Budget > 0).then_some((m.Budget, m.CurrentUsage))
        })
    }
}
#[cfg(not(windows))]
fn room(_: u32, _: u32) -> Option<(u64, u64)> { None }

/// `--memory MB` for trying it out: as if the card had only so much
#[derive(Resource, Default)]
pub struct Pretend(pub Option<u64>);
/// The start before this one ended because the card was full: the player is told why
#[derive(Resource)]
pub struct Lighter;

/// The next step: tighter when less than an eighth of the room is left. It is never given back while the game runs: the streets would come and go
fn step(now: u8, budget: u64, used: u64) -> u8 { if used > budget / 8 * 7 { (now + 1).min(MOST) } else { now } }

fn watch(time: Res<Time<Real>>, info: Option<Res<RenderAdapterInfo>>, pretend: Res<Pretend>, lighter: Option<Res<Lighter>>, mut save: ResMut<crate::missions::save::Save>, mut quality: ResMut<crate::look::Quality>, mut commands: Commands, mut at: Local<(f32, f32, f32)>) {
    let dt = time.delta_secs();
    at.0 -= dt; at.1 -= dt; at.2 -= dt;
    if at.0 > 0.0 { return; }
    at.0 = 1.0;
    if lighter.is_some() && save.note.is_none() { save.note = Some("Videokarta xotirasi to‘lib qoldi. O‘yin yengilroq ko‘rinishda qayta ochildi"); commands.remove_resource::<Lighter>(); }
    if thrift() == MOST && quality.0 != crate::look::Level::Low { quality.0 = crate::look::Level::Low; }
    let [held, used, shapes] = [0, 1, 2].map(|i| HELD[i].load(Relaxed));
    if held == 0 { return; }
    let room = pretend.0.map(|m| (m * MB, held)).or_else(|| info.and_then(|i| room(i.vendor, i.device)));
    if at.1 <= 0.0 {
        at.1 = 30.0;
        info!("the card's memory: {} MB held, {} MB in use, shapes {} MB; room {:?} MB, saving {}", held / MB, used / MB, shapes / MB, room.map(|(b, u)| (b / MB, u / MB)), thrift());
    }
    let Some((budget, used)) = room else { return };
    // what was given up needs a few seconds to leave
    if at.2 > 0.0 { return; }
    let (was, now) = (thrift(), step(thrift(), budget, used));
    if now != was { set(now); at.2 = 6.0; at.1 = 0.0; info!("the card is nearly full ({} of {} MB): saving {now}", used / MB, budget / MB); }
}

/// `--full S`: after so many seconds the card says that it is full
#[derive(Resource)]
pub struct Full(pub f32);
fn full(main: &mut World) {
    let dt = main.resource::<Time<Real>>().delta_secs();
    let mut f = main.resource_mut::<Full>();
    f.0 -= dt;
    if f.0 > 0.0 { return; }
    main.remove_resource::<Full>();
    let answer = main.resource::<RenderErrorHandler>().0;
    answer(&RenderError { ty: ErrorType::OutOfMemory, description: "tried out".into(), source: None }, main, &mut World::new());
}

pub struct MemoryPlugin;
impl Plugin for MemoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pretend>().add_systems(Update, (watch, full.run_if(resource_exists::<Full>)));
        if let Some(r) = app.get_sub_app_mut(RenderApp) { r.insert_resource(blocks()).add_systems(Render, count.in_set(RenderSystems::Cleanup)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_remembers_for_this_version_only() {
        assert_eq!(read(concat!("2 ", env!("CARGO_PKG_VERSION"))), Some(2));
        assert_eq!((read("2 0.0.1"), read(""), read("x")), (None, None, None));
    }
    #[test]
    fn it_saves_before_the_card_is_full() {
        assert_eq!(step(0, 1600 * MB, 1300 * MB), 0);
        assert_eq!(step(0, 1600 * MB, 1450 * MB), 1);
        assert_eq!(step(MOST, 1600 * MB, 1590 * MB), MOST);
    }
    /// A block that grows needs its old and its new size at once
    #[test]
    fn no_block_is_large() { let b = blocks().slab_allocator_settings; assert!(b.max_slab_size <= 16 * MB && b.large_threshold <= b.max_slab_size); }
}
