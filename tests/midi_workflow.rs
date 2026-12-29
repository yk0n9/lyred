use std::{fs, path::PathBuf, time::Duration};

use lyred::{
    config::{Config, Mode},
    convert::{export, Notation},
    input::VKey,
    midi::{scan_directory, Midi},
};
use midly::{
    num::{u15, u24, u28},
    Format, Fps, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind,
};

fn event(delta: u32, kind: TrackEventKind<'static>) -> TrackEvent<'static> {
    TrackEvent {
        delta: u28::new(delta),
        kind,
    }
}

fn meta(delta: u32, message: MetaMessage<'static>) -> TrackEvent<'static> {
    event(delta, TrackEventKind::Meta(message))
}

fn note(delta: u32, pitch: u8, velocity: u8) -> TrackEvent<'static> {
    event(
        delta,
        TrackEventKind::Midi {
            channel: 0.into(),
            message: MidiMessage::NoteOn {
                key: pitch.into(),
                vel: velocity.into(),
            },
        },
    )
}

fn fixture(
    format: Format,
    timing: Timing,
    tracks: Vec<Vec<TrackEvent<'static>>>,
) -> (tempfile::TempDir, PathBuf) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Example.MIDI");
    let smf = Smf {
        header: Header::new(format, timing),
        tracks,
    };
    smf.save(&path).unwrap();
    (directory, path)
}

#[test]
fn tempo_events_in_muted_tracks_preserve_elapsed_time() {
    let (_directory, path) = fixture(
        Format::Parallel,
        Timing::Metrical(u15::new(480)),
        vec![
            vec![
                meta(480, MetaMessage::Tempo(u24::new(250_000))),
                meta(0, MetaMessage::EndOfTrack),
            ],
            vec![
                note(960, 60, 100),
                note(480, 60, 0),
                meta(0, MetaMessage::EndOfTrack),
            ],
        ],
    );
    let mut midi = Midi::load(path).unwrap();
    midi.tracks[0].enabled = false;
    let timeline = midi.timeline(0, Mode::GenShin);
    assert_eq!(timeline.notes[0].at, Duration::from_millis(750));
    assert_eq!(timeline.notes[1].at, Duration::from_secs(1));
}

#[test]
fn smpte_uses_frames_instead_of_tempo() {
    let (_directory, path) = fixture(
        Format::SingleTrack,
        Timing::Timecode(Fps::Fps25, 40),
        vec![vec![
            meta(0, MetaMessage::Tempo(u24::new(200_000))),
            note(250, 60, 100),
            note(500, 60, 0),
            meta(0, MetaMessage::EndOfTrack),
        ]],
    );
    let timeline = Midi::load(path).unwrap().timeline(0, Mode::GenShin);
    assert_eq!(timeline.notes[0].at, Duration::from_millis(250));
    assert_eq!(timeline.duration, Duration::from_millis(750));
}

#[test]
fn note_off_keeps_the_original_transposition() {
    let (_directory, path) = fixture(
        Format::SingleTrack,
        Timing::Metrical(u15::new(480)),
        vec![vec![
            meta(0, MetaMessage::KeySignature(0, false)),
            note(0, 60, 100),
            meta(120, MetaMessage::KeySignature(1, false)),
            note(120, 60, 0),
            note(0, 60, 100),
            note(120, 60, 0),
            meta(0, MetaMessage::EndOfTrack),
        ]],
    );
    let mut midi = Midi::load(path).unwrap();
    midi.tracks[0].signatures[1].transposition = 2;
    let timeline = midi.timeline(0, Mode::GenShin);
    let pitches: Vec<_> = timeline
        .notes
        .iter()
        .map(|note| (note.pitch, note.on))
        .collect();
    assert_eq!(pitches, [(60, true), (60, false), (62, true), (62, false)]);
}

#[test]
fn export_contains_the_final_chord_and_ignores_note_releases() {
    let (directory, path) = fixture(
        Format::SingleTrack,
        Timing::Metrical(u15::new(480)),
        vec![vec![
            note(0, 60, 100),
            note(0, 64, 100),
            note(120, 60, 0),
            note(0, 64, 0),
            meta(0, MetaMessage::EndOfTrack),
        ]],
    );
    let midi = Midi::load(path.clone()).unwrap();
    let output = directory.path().join("numeric.txt");
    export(&midi.timeline(0, Mode::GenShin), &output, Notation::Numeric).unwrap();
    assert_eq!(fs::read_to_string(output).unwrap(), "[1 3]\n");
    assert_eq!(scan_directory(directory.path()).unwrap(), [path]);
}

#[test]
fn legacy_config_without_mode_is_round_tripped() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("config.ron");
    fs::write(&path, r#"(midi_dir:"C:\\songs",function_key:(play:Enter,pause:BackSpace,stop:Control),map:(Q,W,E,R,T,Y,U,A,S,D,F,G,H,J,Z,X,C,V,B,N,M))"#).unwrap();
    let config = Config::load(&path).unwrap();
    assert_eq!(config.function_key.play, VKey::Enter);
    assert_eq!(config.mode, Mode::GenShin);
    assert_eq!(config.midi_dir, PathBuf::from(r"C:\songs"));
    config.save(&path).unwrap();
    let saved = Config::load(&path).unwrap();
    assert_eq!(saved.midi_dir, config.midi_dir);
    assert_eq!(saved.function_key, config.function_key);
}

#[test]
fn sequential_tracks_keep_their_own_tempo_and_end_time() {
    let (_directory, path) = fixture(
        Format::Sequential,
        Timing::Metrical(u15::new(480)),
        vec![
            vec![
                meta(0, MetaMessage::Tempo(u24::new(250_000))),
                note(0, 60, 100),
                note(480, 60, 0),
                meta(480, MetaMessage::EndOfTrack),
            ],
            vec![
                note(0, 64, 100),
                note(480, 64, 0),
                meta(0, MetaMessage::EndOfTrack),
            ],
        ],
    );
    let timeline = Midi::load(path).unwrap().timeline(0, Mode::GenShin);
    assert_eq!(timeline.notes[2].at, Duration::from_millis(500));
    assert_eq!(timeline.duration, Duration::from_secs(1));
}

#[test]
fn delta_force_uses_the_highest_playable_note_of_a_chord() {
    let (_directory, path) = fixture(
        Format::SingleTrack,
        Timing::Metrical(u15::new(480)),
        vec![vec![
            note(0, 60, 100),
            note(0, 64, 100),
            note(0, 100, 100),
            note(240, 60, 0),
            note(240, 64, 0),
            note(0, 100, 0),
            meta(0, MetaMessage::EndOfTrack),
        ]],
    );
    let timeline = Midi::load(path).unwrap().timeline(0, Mode::DeltaForce);
    assert_eq!(timeline.mapped_notes, 2);
    assert_eq!(timeline.total_notes, 3);
    assert_eq!(timeline.notes.len(), 2);
    assert_eq!(timeline.notes[0].pitch, 64);
    assert_eq!(timeline.notes[0].id, timeline.notes[1].id);
    assert!(!timeline.notes[1].on);
}
