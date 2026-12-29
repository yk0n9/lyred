use std::{io, path::Path};

use crate::{
    maps::{genshin_slot, DEFAULT_MAP},
    midi::Timeline,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notation {
    Keyboard,
    Numeric,
}

pub fn export(timeline: &Timeline, path: &Path, notation: Notation) -> io::Result<()> {
    let mut groups = Vec::new();
    let mut last = None;
    for note in timeline.notes.iter().filter(|note| note.on) {
        let Some(slot) = genshin_slot(note.pitch) else {
            continue;
        };
        if last != Some(note.at) {
            groups.push(Vec::new());
            last = Some(note.at);
        }
        let token = match notation {
            Notation::Keyboard => DEFAULT_MAP[slot].as_ref().to_owned(),
            Notation::Numeric => format!("{}{}", ["+", "", "-"][slot / 7], slot % 7 + 1),
        };
        if let Some(group) = groups.last_mut() {
            group.push(token);
        }
    }
    if groups.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "没有可导出的原神音符",
        ));
    }
    let output = groups
        .into_iter()
        .map(|group| {
            let notes = group.join(" ");
            if group.len() > 1 {
                format!("[{notes}]")
            } else {
                notes
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    std::fs::write(path, format!("{output}\n"))
}
