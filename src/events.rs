use std::io;
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use ratatui::crossterm::event::{self, Event};

use crate::app::Input;
use crate::crash;

const TICK: Duration = Duration::from_millis(250);

pub static TERMINAL: Gate = Gate::new();

#[derive(Default)]
struct GateState {
    paused: bool,
    reading: bool,
}

pub struct Gate {
    state: Mutex<GateState>,
    changed: Condvar,
}

pub struct Paused<'a>(&'a Gate);

struct Reading<'a>(&'a Gate);

impl Gate {
    pub const fn new() -> Self {
        Self {
            state: Mutex::new(GateState {
                paused: false,
                reading: false,
            }),
            changed: Condvar::new(),
        }
    }

    pub fn pause(&self) -> Paused<'_> {
        let mut state = self.wait_while(|state| state.paused);
        state.paused = true;
        drop(self.wait_on(state, |state| state.reading));
        Paused(self)
    }

    fn reading(&self) -> Reading<'_> {
        self.wait_while(|state| state.paused).reading = true;
        Reading(self)
    }

    fn wait_while(&self, busy: impl Fn(&GateState) -> bool) -> MutexGuard<'_, GateState> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        self.wait_on(state, busy)
    }

    fn wait_on<'a>(
        &self,
        state: MutexGuard<'a, GateState>,
        busy: impl Fn(&GateState) -> bool,
    ) -> MutexGuard<'a, GateState> {
        self.changed
            .wait_while(state, |state| busy(state))
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut GateState)) {
        change(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
        self.changed.notify_all();
    }
}

impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Paused<'_> {
    fn drop(&mut self) {
        self.0.update(|state| state.paused = false);
    }
}

impl Drop for Reading<'_> {
    fn drop(&mut self) {
        self.0.update(|state| state.reading = false);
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

pub struct Gated<S> {
    source: S,
    gate: &'static Gate,
    ready: Option<Event>,
}

impl<S: EventSource> Gated<S> {
    pub fn new(source: S, gate: &'static Gate) -> Self {
        Self {
            source,
            gate,
            ready: None,
        }
    }
}

impl<S: EventSource> EventSource for Gated<S> {
    fn poll(&mut self, timeout: Duration) -> io::Result<bool> {
        if self.ready.is_some() {
            return Ok(true);
        }
        let _reading = self.gate.reading();
        if self.source.poll(timeout)? {
            self.ready = Some(self.source.read()?);
        }
        Ok(self.ready.is_some())
    }

    fn read(&mut self) -> io::Result<Event> {
        match self.ready.take() {
            Some(event) => Ok(event),
            None => self.source.read(),
        }
    }
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn instant(&self) -> Instant {
        Instant::now()
    }

    fn system(&self) -> SystemTime {
        SystemTime::now()
    }
}

pub fn forward(source: &mut impl EventSource, clock: &impl Clock, tx: &Sender<io::Result<Input>>) {
    if let Err(failure) = crash::catch(|| forward_until_stopped(source, clock, tx)) {
        let _ = tx.send(Err(io::Error::other(format!(
            "terminal events stopped: {failure}"
        ))));
    }
}

fn forward_until_stopped(
    source: &mut impl EventSource,
    clock: &impl Clock,
    tx: &Sender<io::Result<Input>>,
) {
    let mut deadline = clock.instant() + TICK;
    loop {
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
