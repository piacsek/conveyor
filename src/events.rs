use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime};

use ratatui::crossterm::event::{self, Event};

use crate::app::Input;
use crate::crash;

const TICK: Duration = Duration::from_millis(250);

type Inputs = Sender<io::Result<Input>>;

struct Running {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
    tx: Inputs,
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

static PINNED: OnceLock<SystemTime> = OnceLock::new();

pub fn pin_clock(at: SystemTime) {
    let _ = PINNED.set(at);
}

pub fn now() -> SystemTime {
    PINNED.get().copied().unwrap_or_else(SystemTime::now)
}

fn running() -> MutexGuard<'static, Option<Running>> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn start(tx: Inputs) {
    let stop = Arc::new(AtomicBool::new(false));
    let thread = thread::Builder::new()
        .name("terminal events".to_string())
        .spawn({
            let (stop, tx) = (stop.clone(), tx.clone());
            move || forward(&mut Crossterm, &SystemClock, &tx, &stop)
        })
        .expect("the terminal events thread starts");
    *running() = Some(Running { stop, thread, tx });
}

pub struct Suspended(Option<Inputs>);

pub fn suspend() -> Suspended {
    let Some(events) = running().take() else {
        return Suspended(None);
    };
    events.stop.store(true, Ordering::SeqCst);
    let _ = events.thread.join();
    drain();
    Suspended(Some(events.tx))
}

fn drain() {
    while event::poll(Duration::ZERO).unwrap_or(false) {
        if event::read().is_err() {
            break;
        }
    }
}

impl Drop for Suspended {
    fn drop(&mut self) {
        if let Some(tx) = self.0.take() {
            drain();
            let _ = tx.send(Ok(Input::Resumed));
            start(tx);
        }
    }
}

pub trait EventSource {
    fn poll(&mut self, timeout: Duration) -> io::Result<bool>;
    fn read(&mut self) -> io::Result<Event>;
}

pub trait Clock {
    fn instant(&self) -> Instant;
    fn system(&self) -> SystemTime;
}

pub struct Crossterm;

impl EventSource for Crossterm {
    fn poll(&mut self, timeout: Duration) -> io::Result<bool> {
        event::poll(timeout)
    }

    fn read(&mut self) -> io::Result<Event> {
        event::read()
    }
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn instant(&self) -> Instant {
        Instant::now()
    }

    fn system(&self) -> SystemTime {
        now()
    }
}

pub fn forward(source: &mut impl EventSource, clock: &impl Clock, tx: &Inputs, stop: &AtomicBool) {
    if let Err(failure) = crash::catch(|| forward_until_stopped(source, clock, tx, stop)) {
        let _ = tx.send(Err(io::Error::other(format!(
            "terminal events stopped: {failure}"
        ))));
    }
}

fn forward_until_stopped(
    source: &mut impl EventSource,
    clock: &impl Clock,
    tx: &Inputs,
    stop: &AtomicBool,
) {
    let mut deadline = clock.instant() + TICK;
    loop {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        let now = clock.instant();
        let input = if now >= deadline {
            deadline = now + TICK;
            Input::Tick(clock.system())
        } else {
            match source.poll(deadline - now).and_then(|ready| {
                if ready {
                    source.read().map(Some)
                } else {
                    Ok(None)
                }
            }) {
                Ok(Some(Event::Key(key))) if key.is_press() => Input::Key(key),
                Ok(Some(Event::Resize(..))) => Input::Resize,
                Ok(_) => continue,
                Err(err) => {
                    let _ = tx.send(Err(err));
                    return;
                }
            }
        };
        if tx.send(Ok(input)).is_err() {
            return;
        }
    }
}
