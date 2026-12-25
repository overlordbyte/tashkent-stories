//! Where the sound goes. A thread keeps the default sound device open and goes over to the new one when headphones are put in or pulled out;
//! the engine's own audio opens a device once and stays silent after that.

use bevy::prelude::*;
use rodio::cpal::{DeviceId, StreamError, default_host, traits::{DeviceTrait, HostTrait}};
use rodio::{DeviceSinkBuilder, DeviceSinkError, MixerDeviceSink, Source, mixer::Mixer};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc::{Receiver, RecvTimeoutError, Sender, channel}};
use std::time::{Duration, Instant};

type Make = Box<dyn Fn(&Mixer) + Send>;
enum Order { /// sounds all the time, and is made again for a new device
    Always(Make), Once(Box<dyn FnOnce(&Mixer) + Send>) }

#[derive(Resource)]
pub struct Speaker(Sender<Order>);
impl Default for Speaker {
    fn default() -> Self {
        let (tx, rx) = channel();
        if let Err(e) = std::thread::Builder::new().name("speaker".into()).spawn(move || run(rx)) { warn!("no sound: {e}"); }
        Speaker(tx)
    }
}
impl Speaker {
    pub fn always<S: Source + Send + 'static>(&self, make: impl Fn() -> S + Send + 'static) { let _ = self.0.send(Order::Always(Box::new(move |m| m.add(make())))); }
    pub fn once(&self, s: impl Source + Send + 'static) { let _ = self.0.send(Order::Once(Box::new(move |m| m.add(s)))); }
}

fn open(lost: &Arc<AtomicBool>) -> Result<MixerDeviceSink, DeviceSinkError> {
    let lost = lost.clone();
    let mut s = DeviceSinkBuilder::from_default_device()?.with_error_callback(move |e| if !matches!(e, StreamError::BufferUnderrun) { lost.store(true, Ordering::Relaxed); }).open_sink_or_fallback()?;
    s.log_on_drop(false);
    Ok(s)
}

fn run(orders: Receiver<Order>) {
    let lost = Arc::new(AtomicBool::new(false));
    let mut always: Vec<Make> = Vec::new();
    let mut out: Option<MixerDeviceSink> = None;
    let mut on: Option<DeviceId> = None;
    let mut next = Instant::now();
    loop {
        match orders.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(Order::Always(f)) => { if let Some(o) = &out { f(o.mixer()); } always.push(f); }
            Ok(Order::Once(f)) => if let Some(o) = &out { f(o.mixer()); },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if Instant::now() < next { continue; }
        next = Instant::now() + Duration::from_millis(1500);
        let now = default_host().default_output_device().and_then(|d| d.id().ok());
        if !lost.swap(false, Ordering::Relaxed) && now == on && (out.is_some() || now.is_none()) { continue; }
        drop(out.take()); // the old one is closed first
        out = open(&lost).inspect_err(|e| if now != on { warn!("no sound: {e}"); }).ok();
        on = now;
        if let Some(o) = &out { info!("sound goes to {on:?}"); for f in &always { f(o.mixer()); } }
    }
}
