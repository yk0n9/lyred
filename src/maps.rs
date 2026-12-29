use enigo::Button;

use crate::{config::Mode, input::VKey};

pub const DEFAULT_MAP: [VKey; 21] = [
    VKey::Q,
    VKey::W,
    VKey::E,
    VKey::R,
    VKey::T,
    VKey::Y,
    VKey::U,
    VKey::A,
    VKey::S,
    VKey::D,
    VKey::F,
    VKey::G,
    VKey::H,
    VKey::J,
    VKey::Z,
    VKey::X,
    VKey::C,
    VKey::V,
    VKey::B,
    VKey::N,
    VKey::M,
];

pub fn genshin_slot(note: i32) -> Option<usize> {
    if !(24..=95).contains(&note) {
        return None;
    }
    let degree = [0, 2, 4, 5, 7, 9, 11]
        .iter()
        .position(|&pitch| pitch == note % 12)?;
    let row = match note {
        24..=59 => 14,
        60..=71 => 7,
        _ => 0,
    };
    Some(row + degree)
}

pub fn vrchat_key(note: i32) -> Option<VKey> {
    const KEYS: [VKey; 60] = [
        VKey::Z,
        VKey::Comma,
        VKey::X,
        VKey::Period,
        VKey::C,
        VKey::V,
        VKey::Slash,
        VKey::B,
        VKey::Np0,
        VKey::N,
        VKey::NpDecimal,
        VKey::M,
        VKey::A,
        VKey::K,
        VKey::S,
        VKey::L,
        VKey::D,
        VKey::F,
        VKey::Semicolon,
        VKey::G,
        VKey::Np2,
        VKey::H,
        VKey::Np3,
        VKey::J,
        VKey::Q,
        VKey::I,
        VKey::W,
        VKey::O,
        VKey::E,
        VKey::R,
        VKey::P,
        VKey::T,
        VKey::Np5,
        VKey::Y,
        VKey::Np6,
        VKey::U,
        VKey::Num1,
        VKey::Num8,
        VKey::Num2,
        VKey::Num9,
        VKey::Num3,
        VKey::Num4,
        VKey::Num0,
        VKey::Num5,
        VKey::Np8,
        VKey::Num6,
        VKey::Np9,
        VKey::Num7,
        VKey::F1,
        VKey::F8,
        VKey::F2,
        VKey::F9,
        VKey::F3,
        VKey::F4,
        VKey::F10,
        VKey::F5,
        VKey::NpDivide,
        VKey::F6,
        VKey::NpMultiply,
        VKey::F7,
    ];
    KEYS.get(usize::try_from(note.checked_sub(36)?).ok()?)
        .copied()
}

pub fn accepts_note(mode: Mode, note: i32) -> bool {
    match mode {
        Mode::GenShin => genshin_slot(note).is_some(),
        Mode::VRChat => vrchat_key(note).is_some(),
        Mode::DeltaForce => delta_force_key(note).is_some(),
    }
}

pub fn uses_key(mode: Mode, map: &[VKey; 21], key: VKey) -> bool {
    match mode {
        Mode::GenShin => map.iter().any(|mapped| mapped.shares_shortcut(key)),
        Mode::VRChat => {
            (36..=95).any(|note| vrchat_key(note).is_some_and(|mapped| mapped.shares_shortcut(key)))
        }
        Mode::DeltaForce => (48..=85).any(|note| {
            delta_force_key(note).is_some_and(|(mapped, _)| mapped.shares_shortcut(key))
        }),
    }
}

/// 将 MIDI 音符值解析为对应的键盘按键与鼠标变调组合
pub fn delta_force_key(val: i32) -> Option<(VKey, &'static [Button])> {
    const M_LEFT: &[Button] = &[Button::Left];
    const M_LEFT_MID: &[Button] = &[Button::Left, Button::Middle];
    const M_NONE: &[Button] = &[];
    const M_MID: &[Button] = &[Button::Middle];
    const M_RIGHT: &[Button] = &[Button::Right];
    const M_RIGHT_MID: &[Button] = &[Button::Right, Button::Middle];

    let res = match val {
        // 低音区 (48~59 / C3~B3) -> Left 键变调
        48 => (VKey::Z, M_LEFT),
        49 => (VKey::Z, M_LEFT_MID),
        50 => (VKey::X, M_LEFT),
        51 => (VKey::X, M_LEFT_MID),
        52 => (VKey::C, M_LEFT),
        53 => (VKey::V, M_LEFT),
        54 => (VKey::V, M_LEFT_MID),
        55 => (VKey::B, M_LEFT),
        56 => (VKey::B, M_LEFT_MID),
        57 => (VKey::N, M_LEFT),
        58 => (VKey::N, M_LEFT_MID),
        59 => (VKey::M, M_LEFT),

        // 中音区 (60~71 / C4~B4) -> 无 Octave 变调 (必要时仅保留 Middle 升半音)
        60 => (VKey::Z, M_NONE),
        61 => (VKey::Z, M_MID),
        62 => (VKey::X, M_NONE),
        63 => (VKey::X, M_MID),
        64 => (VKey::C, M_NONE),
        65 => (VKey::V, M_NONE),
        66 => (VKey::V, M_MID),
        67 => (VKey::B, M_NONE),
        68 => (VKey::B, M_MID),
        69 => (VKey::N, M_NONE),
        70 => (VKey::N, M_MID),
        71 => (VKey::M, M_NONE),

        // 高音区 (72~83 / C5~B5) -> Right 键变调
        72 => (VKey::Z, M_RIGHT),
        73 => (VKey::Z, M_RIGHT_MID),
        74 => (VKey::X, M_RIGHT),
        75 => (VKey::X, M_RIGHT_MID),
        76 => (VKey::C, M_RIGHT),
        77 => (VKey::V, M_RIGHT),
        78 => (VKey::V, M_RIGHT_MID),
        79 => (VKey::B, M_RIGHT),
        80 => (VKey::B, M_RIGHT_MID),
        81 => (VKey::N, M_RIGHT),
        82 => (VKey::N, M_RIGHT_MID),
        83 => (VKey::M, M_RIGHT),

        // 倍高音区 (84~85 / C6~C#6)
        84 => (VKey::Comma, M_RIGHT),
        85 => (VKey::Comma, M_RIGHT_MID),

        _ => return None,
    };

    Some(res)
}
