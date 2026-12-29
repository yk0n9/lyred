use std::{
    collections::{HashMap, VecDeque},
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use midly::{Format, MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};

use crate::{config::Mode, maps::accepts_note};

#[derive(Debug)]
pub struct Midi {
    pub path: PathBuf,
    pub tracks: Vec<Track>,
    clock: Clock,
    sequential: bool,
}

#[derive(Debug)]
pub struct Track {
    pub name: String,
    pub enabled: bool,
    pub transposition: i32,
    pub signatures: Vec<KeySignature>,
    events: Vec<RawEvent>,
    end_tick: u64,
}

#[derive(Debug)]
pub struct KeySignature {
    tick: u64,
    pub accidentals: i8,
    pub transposition: i32,
}

#[derive(Debug, Clone, Copy)]
enum Clock {
    Metrical(u16),
    Timecode(f64),
}

impl Clock {
    fn seconds(self, ticks: u64, tempo: u32) -> f64 {
        match self {
            Self::Metrical(division) => ticks as f64 * f64::from(tempo) / f64::from(division) / 1e6,
            Self::Timecode(ticks_per_second) => ticks as f64 / ticks_per_second,
        }
    }
}

#[derive(Debug)]
struct RawEvent {
    tick: u64,
    kind: EventKind,
}

#[derive(Debug, Clone, Copy)]
enum EventKind {
    Tempo(u32),
    Note { channel: u8, pitch: u8, on: bool },
}

#[derive(Debug, Clone, Copy)]
pub struct Note {
    pub at: Duration,
    pub pitch: i32,
    pub on: bool,
    pub id: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Timeline {
    pub notes: Arc<[Note]>,
    pub duration: Duration,
    pub total_notes: usize,
    pub mapped_notes: usize,
}

impl Timeline {
    pub fn playable_notes(&self) -> usize {
        self.mapped_notes
    }

    pub fn at_or_after(&self, position: Duration) -> usize {
        self.notes.partition_point(|note| note.at < position)
    }
}

impl Midi {
    pub fn load(path: PathBuf) -> Result<Self, String> {
        let name = display_name(&path);
        let data = fs::read(&path).map_err(|error| format!("无法读取 {name}：{error}"))?;
        let smf = Smf::parse(&data).map_err(|error| format!("无法解析 {name}：{error}"))?;
        let clock = match smf.header.timing {
            Timing::Metrical(ticks) if ticks.as_int() > 0 => Clock::Metrical(ticks.as_int()),
            Timing::Timecode(fps, ticks) if ticks > 0 => {
                Clock::Timecode(f64::from(fps.as_f32()) * f64::from(ticks))
            }
            _ => return Err(format!("{name} 的 MIDI 时间分辨率为零")),
        };
        let tracks = smf
            .tracks
            .into_iter()
            .enumerate()
            .map(|(index, raw)| {
                let mut track = Track {
                    name: format!("音轨 {}", index + 1),
                    enabled: true,
                    transposition: 0,
                    signatures: Vec::new(),
                    events: Vec::new(),
                    end_tick: 0,
                };
                for event in raw {
                    track.end_tick += u64::from(event.delta.as_int());
                    let kind = match event.kind {
                        TrackEventKind::Meta(MetaMessage::TrackName(name)) if !name.is_empty() => {
                            track.name = String::from_utf8_lossy(name).into_owned();
                            continue;
                        }
                        TrackEventKind::Meta(MetaMessage::Tempo(tempo)) if tempo.as_int() > 0 => {
                            EventKind::Tempo(tempo.as_int())
                        }
                        TrackEventKind::Meta(MetaMessage::KeySignature(accidentals, _)) => {
                            track.signatures.push(KeySignature {
                                tick: track.end_tick,
                                accidentals,
                                transposition: 0,
                            });
                            continue;
                        }
                        TrackEventKind::Midi { channel, message } => match message {
                            MidiMessage::NoteOn { key, vel } => EventKind::Note {
                                channel: channel.as_int(),
                                pitch: key.as_int(),
                                on: vel.as_int() > 0,
                            },
                            MidiMessage::NoteOff { key, .. } => EventKind::Note {
                                channel: channel.as_int(),
                                pitch: key.as_int(),
                                on: false,
                            },
                            _ => continue,
                        },
                        _ => continue,
                    };
                    track.events.push(RawEvent {
                        tick: track.end_tick,
                        kind,
                    });
                }
                track
            })
            .collect();
        Ok(Self {
            path,
            tracks,
            clock,
            sequential: smf.header.format == Format::Sequential,
        })
    }

    pub fn timeline(&self, offset: i32, mode: Mode) -> Timeline {
        let mut notes = Vec::new();
        let mut base = 0.0;
        if self.sequential {
            for track in self.tracks.iter().filter(|track| track.enabled) {
                base += self.add_tracks(std::slice::from_ref(track), base, offset, &mut notes);
            }
        } else {
            base = self.add_tracks(&self.tracks, base, offset, &mut notes);
        }
        let total_notes = notes.iter().filter(|note| note.on).count();
        let duration = if total_notes == 0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(base)
        };
        notes.retain(|note| accepts_note(mode, note.pitch));
        let mapped_notes = notes.iter().filter(|note| note.on).count();
        if mode == Mode::DeltaForce {
            keep_highest_notes(&mut notes);
        }
        Timeline {
            notes: notes.into(),
            duration,
            total_notes,
            mapped_notes,
        }
    }

    fn add_tracks(&self, tracks: &[Track], base: f64, offset: i32, notes: &mut Vec<Note>) -> f64 {
        // Tempo events from muted tracks still control simultaneous MIDI tracks.
        let mut events: Vec<_> = tracks
            .iter()
            .enumerate()
            .flat_map(|(index, track)| {
                track
                    .events
                    .iter()
                    .filter(move |event| track.enabled || matches!(event.kind, EventKind::Tempo(_)))
                    .map(move |event| (event.tick, index, event.kind))
            })
            .collect();
        events.sort_by_key(|&(tick, _, _)| tick);
        let mut active = HashMap::<_, VecDeque<_>>::new();
        let mut last_tick = 0;
        let mut seconds = 0.0;
        let mut tempo = 500_000;
        for (tick, index, kind) in events {
            seconds += self.clock.seconds(tick - last_tick, tempo);
            last_tick = tick;
            match kind {
                EventKind::Tempo(value) => tempo = value,
                EventKind::Note { channel, pitch, on } => {
                    let voice = (index, channel, pitch);
                    let (pitch, id) = if on {
                        let track = &tracks[index];
                        let signature = track.signatures.partition_point(|key| key.tick <= tick);
                        let shift = signature
                            .checked_sub(1)
                            .map_or(0, |i| track.signatures[i].transposition);
                        let note = (
                            i32::from(pitch) + offset + track.transposition + shift,
                            notes.len(),
                        );
                        active.entry(voice).or_default().push_back(note);
                        note
                    } else {
                        let Some(note) = active.get_mut(&voice).and_then(VecDeque::pop_front)
                        else {
                            continue;
                        };
                        note
                    };
                    notes.push(Note {
                        at: Duration::from_secs_f64(base + seconds),
                        pitch,
                        on,
                        id,
                    });
                }
            }
        }
        let end_tick = tracks
            .iter()
            .map(|track| track.end_tick)
            .max()
            .unwrap_or(last_tick);
        seconds + self.clock.seconds(end_tick - last_tick, tempo)
    }
}

fn keep_highest_notes(notes: &mut Vec<Note>) {
    let mut read = 0;
    let mut write = 0;
    let mut active = None;
    while read < notes.len() {
        let end = read + notes[read..].partition_point(|note| note.at == notes[read].at);
        let highest = notes[read..end]
            .iter()
            .filter(|note| note.on)
            .max_by_key(|note| note.pitch)
            .map(|note| note.id);
        for index in read..end {
            let note = notes[index];
            if note.on && Some(note.id) == highest {
                active = Some(note.id);
            } else if !note.on && active == Some(note.id) {
                active = None;
            } else {
                continue;
            }
            notes[write] = note;
            write += 1;
        }
        read = end;
    }
    notes.truncate(write);
}

pub fn is_midi(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("mid") || extension.eq_ignore_ascii_case("midi")
        })
}

pub fn scan_directory(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if is_midi(&path) && path.is_file() {
            files.push(path);
        }
    }
    files.sort_by_cached_key(|path| display_name(path).to_lowercase());
    Ok(files)
}

pub fn display_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
