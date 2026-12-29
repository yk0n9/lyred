mod view;

use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use cpui::{FileDialog, FileDialogOutcome, Ui, Waker};
use rand::seq::SliceRandom;

use crate::{
    config::{config_path, Config, Mode, PlayMode},
    convert::{self, Notation},
    input::{ShortcutInput, VKey},
    maps::uses_key,
    midi::{is_midi, scan_directory, Midi, Timeline},
    playback::{Command, Playback},
};

const MODES: [(Mode, &str); 3] = [
    (Mode::GenShin, "原神"),
    (Mode::VRChat, "VRChat 中文吧"),
    (Mode::DeltaForce, "三角洲行动"),
];
const PLAY_MODES: [(PlayMode, &str); 4] = [
    (PlayMode::Once, "单次播放"),
    (PlayMode::OneLoop, "单曲循环"),
    (PlayMode::Loop, "列表循环"),
    (PlayMode::Random, "列表随机"),
];
const START_DELAY: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Playback,
    Library,
    Tracks,
    Settings,
}

type Task<T> = Receiver<Result<T, String>>;

struct SongLoad {
    worker: Task<Midi>,
    autoplay: bool,
    delayed: bool,
}

pub struct Player {
    config: Config,
    config_path: PathBuf,
    dirty: bool,
    page: Page,
    midi: Option<Midi>,
    timeline: Timeline,
    tracks_dirty: bool,
    offset: i32,
    library: Vec<PathBuf>,
    search: String,
    loading: Option<SongLoad>,
    scanning: Option<Task<(PathBuf, Vec<PathBuf>)>>,
    queue: VecDeque<PathBuf>,
    playback: Option<Playback>,
    paused: bool,
    position: Duration,
    countdown: Option<Instant>,
    shortcut_input: Option<ShortcutInput>,
    window_focused: bool,
    timer: Option<UpdateTimer>,
    held: [bool; 7],
    dialog: Option<&'static str>,
    feedback: Option<String>,
}

impl Player {
    pub fn new(initial_path: Option<PathBuf>) -> Self {
        let path = config_path();
        let (config, feedback) = match Config::load(&path) {
            Ok(config) => (config, None),
            Err(error) => (Config::default(), Some(error)),
        };
        let shortcut_input = config.global_shortcuts.then(ShortcutInput::open).flatten();
        let mut player = Self {
            config,
            config_path: path,
            dirty: false,
            page: Page::Playback,
            midi: None,
            timeline: Timeline::default(),
            tracks_dirty: false,
            offset: 0,
            library: Vec::new(),
            search: String::new(),
            loading: None,
            scanning: None,
            queue: VecDeque::new(),
            playback: None,
            paused: false,
            position: Duration::ZERO,
            countdown: None,
            shortcut_input,
            window_focused: true,
            timer: None,
            held: [true; 7],
            dialog: None,
            feedback,
        };
        if !player.config.midi_dir.as_os_str().is_empty() {
            player.scan(player.config.midi_dir.clone());
        }
        if let Some(path) = initial_path {
            player.open_path(path);
        }
        player
    }

    fn open_path(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.stop();
            self.page = Page::Library;
            self.scan(path);
        } else if is_midi(&path) {
            self.stop();
            self.load(path, false, false);
        } else {
            self.feedback = Some(format!("请选择 MIDI 文件或目录：{}", path.display()));
        }
    }

    fn editing_locked(&self) -> bool {
        self.playback.is_some() || self.countdown.is_some() || self.loading.is_some()
    }

    fn rebuild(&mut self) {
        self.timeline = self.midi.as_ref().map_or_else(Timeline::default, |midi| {
            midi.timeline(self.offset, self.config.mode)
        });
        self.position = self.position.min(self.timeline.duration);
        self.tracks_dirty = false;
    }

    fn scan(&mut self, path: PathBuf) {
        self.scanning = Some(background(move || {
            let files = scan_directory(&path)
                .map_err(|error| format!("无法扫描目录 {}：{error}", path.display()))?;
            Ok((path, files))
        }));
    }

    fn load(&mut self, path: PathBuf, autoplay: bool, delayed: bool) {
        self.loading = Some(SongLoad {
            worker: background(move || Midi::load(path)),
            autoplay,
            delayed,
        });
    }

    fn stop(&mut self) {
        self.countdown = None;
        self.playback = None;
        self.queue.clear();
        if let Some(pending) = &mut self.loading {
            pending.autoplay = false;
        }
        self.paused = false;
        self.position = Duration::ZERO;
    }

    fn pause(&mut self) {
        if let Some(playback) = &self.playback {
            self.countdown = None;
            self.paused = true;
            playback.command(Command::Pause);
        }
    }

    fn start(&mut self, delayed: bool) {
        if self.countdown.is_some()
            || self.loading.is_some()
            || (self.playback.is_some() && !self.paused)
        {
            return;
        }
        self.feedback = None;
        if self.playback.is_none() {
            if self.config.play_mode.uses_library() && self.library.is_empty() {
                self.feedback = Some("列表播放需要先打开包含 MIDI 的目录。".into());
                return;
            }
            if self.timeline.playable_notes() == 0 {
                if self.midi.is_none() && self.config.play_mode.uses_library() {
                    self.prepare_queue();
                    if let Some(path) = self.queue.pop_front() {
                        self.load(path, true, delayed);
                    }
                } else {
                    self.feedback =
                        Some("请载入含有可演奏音符的 MIDI，或调整映射、音轨和移调。".into());
                }
                return;
            }
        }
        if delayed {
            self.countdown = Some(Instant::now() + START_DELAY);
        } else {
            self.start_now();
        }
    }

    fn start_now(&mut self) {
        self.countdown = None;
        if let Some(playback) = &self.playback {
            self.paused = false;
            playback.command(Command::Resume);
            return;
        }
        if !self.timeline.duration.is_zero() && self.position >= self.timeline.duration {
            self.position = Duration::ZERO;
        }
        match Playback::start(
            self.timeline.clone(),
            self.config.mode,
            self.config.map,
            self.config.speed,
            self.position,
        ) {
            Ok(playback) => self.playback = Some(playback),
            Err(error) => self.feedback = Some(format!("无法启动播放线程：{error}")),
        }
    }

    fn seek(&mut self, position: Duration) {
        self.position = position.min(self.timeline.duration);
        if let Some(playback) = &self.playback {
            playback.command(Command::Seek(self.position));
        }
    }

    fn speed(&mut self, speed: f64) {
        let speed = (speed * 10.0).round().clamp(1.0, 50.0) / 10.0;
        if self.config.speed != speed {
            self.config.speed = speed;
            self.dirty = true;
            if let Some(playback) = &self.playback {
                playback.command(Command::Speed(speed));
            }
        }
    }

    fn prepare_queue(&mut self) {
        let current = self
            .midi
            .as_ref()
            .and_then(|midi| self.library.iter().position(|path| *path == midi.path));
        let mut paths = self.library.clone();
        if self.config.play_mode == PlayMode::Random {
            if let Some(index) = current {
                let last = paths.remove(index);
                paths.shuffle(&mut rand::rng());
                paths.push(last);
            } else {
                paths.shuffle(&mut rand::rng());
            }
        } else if let Some(index) = current {
            let count = paths.len();
            paths.rotate_left((index + 1) % count);
        }
        self.queue = paths.into();
    }

    fn advance(&mut self) {
        if let Some(path) = self.queue.pop_front() {
            self.load(path, true, false);
        } else {
            self.feedback = Some("列表中没有可播放的 MIDI。".into());
        }
    }

    fn poll_tasks(&mut self, focused: bool) {
        if let Some(result) = self.scanning.as_ref().and_then(task_result) {
            self.scanning = None;
            match result {
                Ok((path, files)) => {
                    self.library = files;
                    self.search.clear();
                    if self.config.midi_dir != path {
                        self.config.midi_dir = path;
                        self.dirty = true;
                    }
                }
                Err(error) => self.feedback = Some(error),
            }
        }
        if let Some(result) = self
            .loading
            .as_ref()
            .and_then(|load| task_result(&load.worker))
        {
            let load = self.loading.take().unwrap();
            match result {
                Ok(midi) => {
                    self.offset = 0;
                    self.timeline = midi.timeline(0, self.config.mode);
                    self.midi = Some(midi);
                    self.position = Duration::ZERO;
                    if load.autoplay && self.timeline.playable_notes() > 0 {
                        if load.delayed {
                            self.start(true);
                        } else if focused {
                            self.feedback = Some("切换到游戏窗口后可继续演奏。".into());
                        } else {
                            self.start(false);
                        }
                    } else if load.autoplay && !self.queue.is_empty() {
                        self.advance();
                    } else if load.autoplay {
                        self.feedback = Some("这个文件没有可演奏的音符。".into());
                    }
                }
                Err(error) => {
                    self.feedback = Some(error);
                    if load.autoplay && !self.queue.is_empty() {
                        self.advance();
                    }
                }
            }
        }
    }

    fn tick(&mut self, focused: bool) {
        self.poll_tasks(focused);
        if let Some(result) = self.playback.as_mut().and_then(Playback::finish) {
            self.playback = None;
            self.paused = false;
            self.countdown = None;
            self.position = Duration::ZERO;
            match result {
                Err(error) => self.feedback = Some(error),
                Ok(()) if !focused && self.config.play_mode == PlayMode::OneLoop => {
                    self.start_now()
                }
                Ok(()) if !focused && self.config.play_mode.uses_library() => {
                    self.prepare_queue();
                    self.advance();
                }
                Ok(()) => {}
            }
        }
        if self
            .countdown
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            if focused {
                self.countdown = None;
                self.feedback = Some("请切换到游戏窗口后使用播放快捷键，或再次点击播放。".into());
            } else {
                self.start_now();
            }
        }
        if focused && !self.paused && self.playback.is_some() {
            self.pause();
        }
        self.poll_shortcuts(!focused && self.dialog.is_none());
    }

    fn sync_timer(&mut self) {
        let active = self.shortcut_input.is_some()
            || self.countdown.is_some()
            || self.loading.is_some()
            || self.scanning.is_some()
            || self.playback.is_some();
        if let Some(timer) = &mut self.timer {
            timer.set_active(active);
        }
    }

    fn poll_shortcuts(&mut self, enabled: bool) {
        let Some(input) = self.shortcut_input.as_ref() else {
            return;
        };
        let keys = self.config.function_key;
        let bindings = [
            keys.play,
            keys.pause,
            keys.stop,
            VKey::Minus,
            VKey::NpSubtract,
            VKey::Equal,
            VKey::NpAdd,
        ];
        let pressed = input.read(bindings);
        let fired: [bool; 7] = std::array::from_fn(|i| {
            pressed[i]
                && !self.held[i]
                && !uses_key(self.config.mode, &self.config.map, bindings[i])
                && (i < 3
                    || ![keys.play, keys.pause, keys.stop]
                        .iter()
                        .any(|key| key.shares_shortcut(bindings[i])))
        });
        self.held = pressed;
        if !enabled {
            return;
        }
        if fired[2] {
            self.stop();
        } else if fired[1] {
            self.pause();
        } else if fired[0] {
            self.start(false);
        }
        if fired[3] || fired[4] {
            self.speed(self.config.speed - 0.1);
        }
        if fired[5] || fired[6] {
            self.speed(self.config.speed + 0.1);
        }
    }

    fn dialog(&mut self, ui: &mut Ui<'_>, id: &'static str, dialog: FileDialog) {
        if matches!(id, "open" | "folder") {
            self.pause();
            self.countdown = None;
        }
        self.dialog = Some(id);
        self.held = [true; 7];
        ui.show_file_dialog(id, dialog);
    }

    fn poll_dialog(&mut self, ui: &Ui<'_>) {
        let Some(id) = self.dialog else { return };
        let Some(outcome) = ui.file_dialog_outcome(id) else {
            return;
        };
        self.dialog = None;
        match outcome {
            FileDialogOutcome::Chosen([path]) => match id {
                "open" | "folder" => self.open_path(path.clone()),
                "keyboard" | "numeric" => {
                    if let Some(midi) = &self.midi {
                        let timeline = midi.timeline(self.offset, Mode::GenShin);
                        let notation = if id == "keyboard" {
                            Notation::Keyboard
                        } else {
                            Notation::Numeric
                        };
                        self.feedback = Some(match convert::export(&timeline, path, notation) {
                            Ok(()) => format!("已导出到 {}", path.display()),
                            Err(error) => format!("导出失败：{error}"),
                        });
                    }
                }
                _ => {}
            },
            FileDialogOutcome::Unavailable => {
                self.feedback = Some(
                    "当前桌面无法打开系统文件对话框。也可在启动 Lyred 时传入 MIDI 文件或目录。"
                        .into(),
                );
            }
            _ => {}
        }
    }

    fn save_settings(&mut self) {
        if std::mem::take(&mut self.dirty) {
            if let Err(error) = self.config.save(&self.config_path) {
                self.feedback = Some(format!("无法保存设置：{error}"));
            }
        }
    }
}

fn background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Task<T> {
    let (sender, receiver) = mpsc::channel();
    let error_sender = sender.clone();
    if let Err(error) = thread::Builder::new()
        .name("lyred-files".into())
        .spawn(move || {
            let _ = sender.send(job());
        })
    {
        let _ = error_sender.send(Err(format!("无法启动文件任务：{error}")));
    }
    receiver
}

fn task_result<T>(task: &Task<T>) -> Option<Result<T, String>> {
    match task.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("文件任务意外终止。".into())),
    }
}

struct UpdateTimer {
    active: bool,
    commands: Sender<bool>,
}

impl UpdateTimer {
    fn new(waker: Waker) -> std::io::Result<Self> {
        let (commands, receiver) = mpsc::channel();
        thread::Builder::new()
            .name("lyred-desktop-events".into())
            .spawn(move || {
                let mut active = false;
                loop {
                    let message = if active {
                        receiver.recv_timeout(Duration::from_millis(33))
                    } else {
                        receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
                    };
                    match message {
                        Ok(value) => active = value,
                        Err(RecvTimeoutError::Timeout) => waker.wake(),
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })?;
        Ok(Self {
            active: false,
            commands,
        })
    }

    fn set_active(&mut self, active: bool) {
        if self.active != active {
            self.active = active;
            let _ = self.commands.send(active);
        }
    }
}
