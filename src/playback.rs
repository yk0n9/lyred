use std::{
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use enigo::{Button, Direction, Enigo, InputResult, Mouse};

use crate::{
    config::Mode,
    input::{input_hint, open_output, send_key, VKey},
    maps::{delta_force_key, genshin_slot, vrchat_key},
    midi::{Note, Timeline},
};

#[derive(Clone, Copy)]
pub enum Command {
    Pause,
    Resume,
    Seek(Duration),
    Speed(f64),
    Stop,
}

#[derive(Clone, Copy)]
struct Clock {
    position: Duration,
    started: Option<Instant>,
    speed: f64,
}

impl Clock {
    fn position(self) -> Duration {
        self.position
            + self
                .started
                .map_or(Duration::ZERO, |start| start.elapsed().mul_f64(self.speed))
    }

    fn rebase(&mut self) {
        self.position = self.position();
        self.started = self.started.map(|_| Instant::now());
    }
}

pub struct Playback {
    commands: Sender<Command>,
    clock: Arc<Mutex<Clock>>,
    worker: Option<JoinHandle<Result<(), String>>>,
}

impl Playback {
    pub fn start(
        timeline: Timeline,
        mode: Mode,
        map: [VKey; 21],
        speed: f64,
        position: Duration,
    ) -> std::io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        let clock = Arc::new(Mutex::new(Clock {
            position,
            started: None,
            speed,
        }));
        let worker_clock = Arc::clone(&clock);
        let worker = thread::Builder::new()
            .name("lyred-playback".into())
            .spawn(move || {
                let mut output = Output {
                    device: open_output()?,
                    key: None,
                    buttons: Vec::new(),
                };
                run(&timeline, mode, &map, &mut output, &receiver, &worker_clock)
                    .map_err(|error| format!("游戏输入发送失败：{error}。{}", input_hint()))
            })?;
        Ok(Self {
            commands,
            clock,
            worker: Some(worker),
        })
    }

    pub fn position(&self) -> Duration {
        self.clock.lock().unwrap().position()
    }

    pub fn command(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn finish(&mut self) -> Option<Result<(), String>> {
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            let completed = self.worker.take().unwrap().join();
            Some(completed.unwrap_or_else(|_| Err("播放线程意外终止".into())))
        } else {
            None
        }
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            self.command(Command::Stop);
            let _ = worker.join();
        }
    }
}

fn run(
    timeline: &Timeline,
    mode: Mode,
    map: &[VKey; 21],
    output: &mut Output,
    commands: &Receiver<Command>,
    shared_clock: &Mutex<Clock>,
) -> InputResult<()> {
    let mut clock = *shared_clock.lock().unwrap();
    let mut next = timeline.at_or_after(clock.position);
    output.restore_held(timeline, next, mode, map)?;
    clock.started = Some(Instant::now());
    loop {
        *shared_clock.lock().unwrap() = clock;
        let target = timeline
            .notes
            .get(next)
            .map_or(timeline.duration, |note| note.at);
        let command = if clock.started.is_some() {
            let wait = target.saturating_sub(clock.position()).div_f64(clock.speed);
            commands.recv_timeout(wait)
        } else {
            commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match command {
            Ok(Command::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(Command::Pause) => {
                clock.rebase();
                clock.started = None;
                output.release()?;
            }
            Ok(Command::Resume) => {
                if clock.started.is_none() {
                    output.restore_held(timeline, next, mode, map)?;
                    clock.started = Some(Instant::now());
                }
            }
            Ok(Command::Seek(position)) => {
                output.release()?;
                clock.position = position.min(timeline.duration);
                clock.started = clock.started.map(|_| Instant::now());
                next = timeline.at_or_after(clock.position);
                if clock.started.is_some() && clock.position < timeline.duration {
                    output.restore_held(timeline, next, mode, map)?;
                }
            }
            Ok(Command::Speed(speed)) => {
                clock.rebase();
                clock.speed = speed.clamp(0.1, 5.0);
            }
            Err(RecvTimeoutError::Timeout) => {
                let Some(note) = timeline.notes.get(next) else {
                    break;
                };
                output.note(*note, mode, map)?;
                next += 1;
            }
        }
    }
    output.release()
}

struct Output {
    device: Enigo,
    key: Option<(usize, VKey)>,
    buttons: Vec<Button>,
}

impl Output {
    fn restore_held(
        &mut self,
        timeline: &Timeline,
        next: usize,
        mode: Mode,
        map: &[VKey; 21],
    ) -> InputResult<()> {
        if mode == Mode::DeltaForce {
            if let Some(note) = timeline.notes[..next].last().filter(|note| note.on) {
                self.note(*note, mode, map)?;
            }
        }
        Ok(())
    }

    fn note(&mut self, note: Note, mode: Mode, map: &[VKey; 21]) -> InputResult<()> {
        if mode == Mode::DeltaForce {
            if note.on {
                if let Some((key, buttons)) = delta_force_key(note.pitch) {
                    self.release()?;
                    for &button in buttons {
                        self.device.button(button, Direction::Press)?;
                        self.buttons.push(button);
                    }
                    self.key = Some((note.id, key));
                    send_key(&mut self.device, key, Direction::Press)?;
                }
            } else if self.key.is_some_and(|(id, _)| id == note.id) {
                self.release()?;
            }
        } else if note.on {
            let key = match mode {
                Mode::GenShin => genshin_slot(note.pitch).map(|slot| map[slot]),
                Mode::VRChat => vrchat_key(note.pitch),
                Mode::DeltaForce => unreachable!(),
            };
            if let Some(key) = key {
                // Track the key until its release succeeds so shutdown can retry it.
                self.key = Some((note.id, key));
                send_key(&mut self.device, key, Direction::Press)?;
                self.release()?;
            }
        }
        Ok(())
    }

    fn release(&mut self) -> InputResult<()> {
        if let Some((_, key)) = self.key {
            send_key(&mut self.device, key, Direction::Release)?;
            self.key = None;
        }
        while let Some(&button) = self.buttons.last() {
            self.device.button(button, Direction::Release)?;
            self.buttons.pop();
        }
        Ok(())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // Try each release even if the connection reports an error for another one.
        if let Some((_, key)) = self.key {
            let _ = send_key(&mut self.device, key, Direction::Release);
        }
        for &button in self.buttons.iter().rev() {
            let _ = self.device.button(button, Direction::Release);
        }
    }
}
