use cpui::{App, AppControl, FileDialog, Ui, Window};
use strum::IntoEnumIterator;

use super::{Page, Player, UpdateTimer, MODES, PLAY_MODES};
use crate::{
    config::FunctionKeys,
    convert::Notation,
    input::{input_hint, ShortcutInput, VKey},
    maps::{uses_key, DEFAULT_MAP},
    midi::display_name,
    playback::Playback,
};
use std::time::{Duration, Instant};

impl App for Player {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.poll_dialog(ui);
        if self.dialog.is_none() {
            if let Some(path) = ui.dropped_files().first() {
                self.open_path(path.clone());
            }
        }
        self.window_focused = ui.window_focused();
        if self.window_focused && !self.paused && self.playback.is_some() {
            self.pause();
        }
        if self.timer.is_none() {
            self.tick(self.window_focused);
            if self.editing_locked() || self.scanning.is_some() {
                ui.request_repaint_after(Duration::from_millis(50));
            }
        }

        ui.column().fill().p(20).gap(14).children(|ui| {
            ui.row()
                .w_fill()
                .items_center()
                .justify_between()
                .gap(12)
                .children(|ui| {
                    ui.text("Lyred").text_size(29).font_bold();
                    ui.row().gap(8).children(|ui| {
                        let disabled = self.dialog.is_some();
                        if ui.button("打开 MIDI…").disabled(disabled).clicked() {
                            self.dialog(
                                ui,
                                "open",
                                FileDialog::open_file().filter("MIDI", &["mid", "midi"]),
                            );
                        }
                        if ui.button("打开目录…").disabled(disabled).clicked() {
                            self.dialog(ui, "folder", FileDialog::open_folder());
                        }
                    });
                });
            self.transport(ui);
            ui.tabs(
                &mut self.page,
                &[
                    (Page::Playback, "演奏"),
                    (Page::Library, "曲库"),
                    (Page::Tracks, "音轨"),
                    (Page::Settings, "映射与快捷键"),
                ],
            );
            if let Some(message) = self.feedback.clone() {
                ui.row()
                    .w_fill()
                    .p(8)
                    .gap(8)
                    .items_center()
                    .bg_muted()
                    .rounded_md()
                    .children(|ui| {
                        ui.text(message).w_fill();
                        if ui.button("关闭").small().clicked() {
                            self.feedback = None;
                        }
                    });
            }
            ui.key(self.page as u8, |ui| match self.page {
                Page::Library => self.library_panel(ui),
                _ => {
                    ui.scroll()
                        .w_fill()
                        .h_fill()
                        .children(|ui| match self.page {
                            Page::Playback => self.playback_panel(ui),
                            Page::Tracks => self.tracks_panel(ui),
                            Page::Settings => self.settings_panel(ui),
                            Page::Library => unreachable!(),
                        });
                }
            });
        });
        if self.tracks_dirty {
            self.rebuild();
        }
        self.save_settings();
        self.sync_timer();
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        if app.windows().is_empty() {
            app.quit();
            return;
        }
        if self.timer.is_none() {
            match UpdateTimer::new(app.waker()) {
                Ok(timer) => self.timer = Some(timer),
                Err(error) => self.feedback = Some(format!("无法启动桌面事件线程：{error}")),
            }
        }
        let focused = self.window_focused && !app.is_window_minimized(Window::MAIN);
        self.tick(focused);
        self.sync_timer();
    }

    fn close_requested(&mut self, _window: cpui::Window) -> bool {
        self.stop();
        self.save_settings();
        true
    }
}

impl Player {
    fn transport(&mut self, ui: &mut Ui<'_>) {
        let title = self
            .midi
            .as_ref()
            .map_or_else(|| "尚未载入 MIDI".into(), |midi| display_name(&midi.path));
        let now = self
            .playback
            .as_ref()
            .map_or(self.position, Playback::position)
            .min(self.timeline.duration);
        let status = if let Some(deadline) = self.countdown {
            format!(
                "{} 秒后播放，请切换到游戏窗口",
                deadline
                    .saturating_duration_since(Instant::now())
                    .as_secs_f64()
                    .ceil()
            )
        } else if self.loading.is_some() {
            "正在读取 MIDI…".into()
        } else if self.paused {
            "已暂停".into()
        } else if self.playback.is_some() {
            "演奏中".into()
        } else {
            "已停止".into()
        };
        ui.card().w_fill().p(14).gap(10).children(|ui| {
            ui.text(title)
                .w_fill()
                .truncate()
                .text_size(19)
                .font_semibold();
            let duration = self.timeline.duration.as_secs_f64();
            let mut position = now.as_secs_f64();
            if ui
                .slider(&mut position, 0.0..=duration.max(0.001))
                .w_fill()
                .step(0.001)
                .disabled(duration == 0.0)
                .changed()
            {
                self.seek(Duration::from_secs_f64(position));
            }
            ui.row()
                .w_fill()
                .justify_between()
                .items_center()
                .gap(8)
                .children(|ui| {
                    ui.text(status).muted().w_fill().truncate();
                    ui.text(format!(
                        "{} / {}",
                        timestamp(now),
                        timestamp(self.timeline.duration)
                    ))
                    .tabular_nums(true);
                });
            ui.row().gap(8).children(|ui| {
                let can_start = self.timeline.playable_notes() > 0
                    || self.midi.is_none()
                        && self.config.play_mode.uses_library()
                        && !self.library.is_empty();
                if ui
                    .button(if self.paused {
                        "继续播放"
                    } else {
                        "播放"
                    })
                    .primary()
                    .w(104)
                    .tooltip("点击后留出三秒切换到游戏窗口；全局播放快捷键立即开始。")
                    .disabled(
                        !can_start
                            || self.loading.is_some()
                            || self.countdown.is_some()
                            || (self.playback.is_some() && !self.paused),
                    )
                    .clicked()
                {
                    self.start(true);
                }
                if ui
                    .button("暂停")
                    .w(68)
                    .disabled(self.playback.is_none() || self.paused)
                    .clicked()
                {
                    self.pause();
                }
                if ui
                    .button("停止")
                    .w(68)
                    .disabled(!self.editing_locked() && self.position.is_zero())
                    .clicked()
                {
                    self.stop();
                }
            });
        });
    }

    fn playback_panel(&mut self, ui: &mut Ui<'_>) {
        let locked = self.editing_locked();
        let no_song = self.midi.is_none();
        ui.column().w_fill().gap(16).children(|ui| {
            ui.flow().w_fill().gap(12).children(|ui| {
                ui.column().gap(4).children(|ui| {
                    ui.text("游戏映射").muted();
                    if ui
                        .select(&mut self.config.mode, &MODES)
                        .w(165)
                        .disabled(locked)
                        .changed()
                    {
                        self.tracks_dirty = true;
                        self.dirty = true;
                    }
                });
                ui.column().gap(4).children(|ui| {
                    ui.text("播放模式").muted();
                    if ui
                        .select(&mut self.config.play_mode, &PLAY_MODES)
                        .w(165)
                        .disabled(locked)
                        .changed()
                    {
                        self.dirty = true;
                    }
                });
            });
            ui.separator();
            ui.column().w_fill().gap(6).children(|ui| {
                ui.text(format!("播放速度   {:.1}×", self.config.speed))
                    .font_semibold();
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    let mut speed = self.config.speed;
                    if ui.button("−").tooltip("减速 0.1×").clicked() {
                        self.speed(speed - 0.1);
                    }
                    if ui
                        .slider(&mut speed, 0.1..=5.0)
                        .step(0.1)
                        .w_fill()
                        .changed()
                    {
                        self.speed(speed);
                    }
                    if ui.button("+").tooltip("加速 0.1×").clicked() {
                        self.speed(self.config.speed + 0.1);
                    }
                    if ui.button("1.0×").tooltip("还原播放速度").clicked() {
                        self.speed(1.0);
                    }
                });
            });
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text(format!("全曲移调   {:+} 半音", self.offset))
                    .font_semibold();
                ui.spacer();
                if ui
                    .button("−1")
                    .disabled(locked || no_song || self.offset == -127)
                    .clicked()
                {
                    self.offset -= 1;
                    self.tracks_dirty = true;
                }
                if ui
                    .button("+1")
                    .disabled(locked || no_song || self.offset == 127)
                    .clicked()
                {
                    self.offset += 1;
                    self.tracks_dirty = true;
                }
                if ui
                    .button("还原")
                    .disabled(locked || self.offset == 0)
                    .clicked()
                {
                    self.offset = 0;
                    self.tracks_dirty = true;
                }
            });
            if self.timeline.total_notes > 0 {
                ui.text(format!(
                    "可映射音符　{}/{}（{:.1}%）",
                    self.timeline.mapped_notes,
                    self.timeline.total_notes,
                    100.0 * self.timeline.mapped_notes as f64 / self.timeline.total_notes as f64
                ))
                .muted();
            }
            ui.separator();
            ui.text("导出原神谱").font_semibold();
            ui.row().gap(8).children(|ui| {
                self.export_button(ui, Notation::Keyboard);
                self.export_button(ui, Notation::Numeric);
            });
        });
    }

    fn export_button(&mut self, ui: &mut Ui<'_>, notation: Notation) {
        let (id, label, suffix) = match notation {
            Notation::Keyboard => ("keyboard", "键盘谱…", "keys"),
            Notation::Numeric => ("numeric", "数字谱…", "numeric"),
        };
        if ui
            .button(label)
            .disabled(self.midi.is_none() || self.editing_locked() || self.dialog.is_some())
            .clicked()
        {
            let stem = self
                .midi
                .as_ref()
                .and_then(|song| song.path.file_stem())
                .unwrap_or_default()
                .to_string_lossy();
            self.dialog(
                ui,
                id,
                FileDialog::save_file()
                    .file_name(format!("{stem}-{suffix}.txt"))
                    .filter("文本", &["txt"]),
            );
        }
    }

    fn library_panel(&mut self, ui: &mut Ui<'_>) {
        ui.column().fill().gap(8).children(|ui| {
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                let label = if self.config.midi_dir.as_os_str().is_empty() {
                    "打开目录以建立曲库".into()
                } else {
                    self.config.midi_dir.display().to_string()
                };
                ui.text(label).w_fill().truncate().muted();
                if ui
                    .button("刷新")
                    .disabled(
                        self.editing_locked()
                            || self.scanning.is_some()
                            || self.config.midi_dir.as_os_str().is_empty(),
                    )
                    .clicked()
                {
                    self.scan(self.config.midi_dir.clone());
                }
            });
            ui.text_input(&mut self.search)
                .placeholder("搜索 MIDI 文件")
                .w_fill();
            let search = self.search.to_lowercase();
            let visible: Vec<_> = self
                .library
                .iter()
                .filter(|path| display_name(path).to_lowercase().contains(&search))
                .collect();
            if self.scanning.is_some() {
                ui.text("正在扫描目录…").muted();
            }
            if visible.is_empty() {
                ui.text(if self.library.is_empty() {
                    "曲库中没有 MIDI 文件。"
                } else {
                    "未找到匹配的文件。"
                })
                .muted();
                return;
            }
            ui.text(format!("{} / {} 首", visible.len(), self.library.len()))
                .muted();
            let mut selected = None;
            ui.list(visible.len())
                .row_height(36)
                .fill()
                .bordered()
                .rounded_md()
                .show(|ui, index| {
                    let path = visible[index];
                    let active = self.midi.as_ref().is_some_and(|midi| midi.path == *path);
                    ui.row()
                        .w_fill()
                        .px(8)
                        .items_center()
                        .gap(8)
                        .children(|ui| {
                            let label = if active {
                                format!("♪  {}", display_name(path))
                            } else {
                                display_name(path)
                            };
                            if ui
                                .button(label)
                                .w_fill()
                                .disabled(self.loading.is_some())
                                .clicked()
                            {
                                selected = Some((path.clone(), false));
                            }
                            if ui
                                .button("播放")
                                .small()
                                .disabled(self.loading.is_some())
                                .clicked()
                            {
                                selected = Some((path.clone(), true));
                            }
                        });
                });
            if let Some((path, autoplay)) = selected {
                self.stop();
                if self.midi.as_ref().is_some_and(|midi| midi.path == path) {
                    if autoplay {
                        self.start(true);
                    }
                } else {
                    self.load(path, autoplay, true);
                }
            }
        });
    }

    fn tracks_panel(&mut self, ui: &mut Ui<'_>) {
        let locked = self.editing_locked();
        let Some(midi) = self.midi.as_mut() else {
            ui.text("打开 MIDI 后可以选择音轨和独立移调。").muted();
            return;
        };
        ui.column().w_fill().gap(8).children(|ui| {
            ui.flow().gap(8).children(|ui| {
                if ui.button("全选音轨").disabled(locked).clicked() {
                    midi.tracks
                        .iter_mut()
                        .for_each(|track| track.enabled = true);
                    self.tracks_dirty = true;
                }
                if ui.button("取消全选").disabled(locked).clicked() {
                    midi.tracks
                        .iter_mut()
                        .for_each(|track| track.enabled = false);
                    self.tracks_dirty = true;
                }
                if ui.button("还原音轨移调").disabled(locked).clicked() {
                    for track in &mut midi.tracks {
                        track.transposition = 0;
                        track
                            .signatures
                            .iter_mut()
                            .for_each(|signature| signature.transposition = 0);
                    }
                    self.tracks_dirty = true;
                }
            });
            for (i, track) in midi.tracks.iter_mut().enumerate() {
                ui.key(i, |ui| {
                    ui.card().p(10).w_fill().gap(6).children(|ui| {
                        ui.row().w_fill().gap(6).items_center().children(|ui| {
                            self.tracks_dirty |= ui
                                .checkbox(&mut track.enabled, "")
                                .disabled(locked)
                                .changed();
                            ui.text(format!("{} · {}", i + 1, track.name))
                                .w_fill()
                                .truncate();
                            self.tracks_dirty |= transpose(ui, &mut track.transposition, locked);
                        });
                        if !track.signatures.is_empty() {
                            ui.column().gap(4).children(|ui| {
                                for (index, signature) in track.signatures.iter_mut().enumerate() {
                                    ui.key(index, |ui| {
                                        ui.row().w_fill().items_center().gap(6).children(|ui| {
                                            ui.text(format!(
                                                "调号 {}（{:+}）",
                                                index + 1,
                                                signature.accidentals
                                            ))
                                            .muted()
                                            .w_fill();
                                            self.tracks_dirty |=
                                                transpose(ui, &mut signature.transposition, locked);
                                        });
                                    });
                                }
                            });
                        }
                    });
                });
            }
        });
    }

    fn settings_panel(&mut self, ui: &mut Ui<'_>) {
        let locked = self.editing_locked();
        let options: Vec<_> = VKey::iter()
            .map(|key| (key, key.as_ref().to_owned()))
            .collect();
        ui.column().w_fill().gap(12).children(|ui| {
            ui.text("全局快捷键").font_semibold();
            if ui
                .checkbox(&mut self.config.global_shortcuts, "启用全局快捷键")
                .changed()
            {
                self.shortcut_input = self
                    .config
                    .global_shortcuts
                    .then(ShortcutInput::open)
                    .flatten();
                self.held = [true; 7];
                self.dirty = true;
            }
            if self.config.global_shortcuts && self.shortcut_input.is_none() {
                ui.text(input_hint()).muted();
                if ui.button("重新连接全局输入").small().clicked() {
                    self.shortcut_input = ShortcutInput::open();
                    self.held = [true; 7];
                }
            }
            ui.flow().w_fill().gap(12).children(|ui| {
                let keys = self.config.function_key;
                let output = |key| uses_key(self.config.mode, &self.config.map, key);
                let mut play = keys.play;
                let mut pause = keys.pause;
                let mut stop = keys.stop;
                for (label, key, first, second) in [
                    ("播放 / 继续", &mut play, keys.pause, keys.stop),
                    ("暂停", &mut pause, keys.play, keys.stop),
                    ("停止", &mut stop, keys.play, keys.pause),
                ] {
                    let disabled: Vec<_> = VKey::iter()
                        .filter(|&candidate| {
                            candidate.shares_shortcut(first)
                                || candidate.shares_shortcut(second)
                                || output(candidate)
                        })
                        .collect();
                    ui.column().gap(4).children(|ui| {
                        ui.text(label);
                        ui.select(key, &options).w(120).disabled_options(&disabled);
                    });
                }
                if [play, pause, stop] != [keys.play, keys.pause, keys.stop] {
                    self.config.function_key = FunctionKeys { play, pause, stop };
                    self.held = [true; 7];
                    self.dirty = true;
                }
                if [play, pause, stop].into_iter().any(output) {
                    ui.text("与当前游戏映射冲突的快捷键已停用。").muted();
                }
            });
            ui.text("速度快捷键：− 减速，= 加速（也可使用小键盘）。")
                .muted();
            ui.separator();
            ui.row()
                .w_fill()
                .gap(8)
                .justify_between()
                .items_center()
                .children(|ui| {
                    ui.text("原神按键映射").font_semibold();
                    if ui.button("恢复默认映射").disabled(locked).clicked() {
                        self.config.map = DEFAULT_MAP;
                        self.dirty = true;
                    }
                });
            let keys = self.config.function_key;
            let disabled: Vec<_> = VKey::iter()
                .filter(|&candidate| {
                    [keys.play, keys.pause, keys.stop]
                        .iter()
                        .any(|key| key.shares_shortcut(candidate))
                })
                .collect();
            for (index, row) in self.config.map.chunks_mut(7).enumerate() {
                ui.text(["高音", "中音", "低音"][index]).muted();
                ui.flow().w_fill().gap(6).children(|ui| {
                    for (column, key) in row.iter_mut().enumerate() {
                        ui.key((index, column), |ui| {
                            ui.column().gap(3).children(|ui| {
                                ui.text(column + 1).muted();
                                self.dirty |= ui
                                    .select(key, &options)
                                    .w(78)
                                    .disabled_options(&disabled)
                                    .disabled(locked)
                                    .changed();
                            });
                        });
                    }
                });
            }
        });
    }
}

fn transpose(ui: &mut Ui<'_>, shift: &mut i32, locked: bool) -> bool {
    let previous = *shift;
    ui.text(format!("{shift:+}")).w(42).tabular_nums(true);
    if ui
        .button("−")
        .small()
        .disabled(locked || *shift == -127)
        .clicked()
    {
        *shift -= 1;
    }
    if ui
        .button("+")
        .small()
        .disabled(locked || *shift == 127)
        .clicked()
    {
        *shift += 1;
    }
    *shift != previous
}

fn timestamp(time: Duration) -> String {
    let seconds = time.as_secs();
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
