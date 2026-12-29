use core_graphics::event::{CGKeyCode, KeyCode};
use device_query::Keycode;
use enigo::{Direction, Enigo, InputResult, Keyboard, Settings};

use super::VKey;

pub(super) const NUMPAD_ENTER_SHORTCUT: Keycode = Keycode::NumpadEnter;
pub(super) const ALT_SHORTCUTS: &[Keycode] = &[Keycode::LOption, Keycode::ROption];

pub fn input_hint() -> &'static str {
    "请在「系统设置 → 隐私与安全性 → 辅助功能」中授权 Lyred 或启动它的终端。"
}

pub(super) fn settings() -> Settings {
    Settings::default()
}

pub fn send_key(output: &mut Enigo, key: VKey, direction: Direction) -> InputResult<()> {
    // Unicode key translation queries HIToolbox, which must run on the main thread.
    // Playback uses physical positions, matching the macOS shortcut reader.
    output.raw(physical_keycode(key), direction)
}

fn physical_keycode(key: VKey) -> CGKeyCode {
    use VKey::*;

    match key {
        A => KeyCode::ANSI_A,
        B => KeyCode::ANSI_B,
        C => KeyCode::ANSI_C,
        D => KeyCode::ANSI_D,
        E => KeyCode::ANSI_E,
        F => KeyCode::ANSI_F,
        G => KeyCode::ANSI_G,
        H => KeyCode::ANSI_H,
        I => KeyCode::ANSI_I,
        J => KeyCode::ANSI_J,
        K => KeyCode::ANSI_K,
        L => KeyCode::ANSI_L,
        M => KeyCode::ANSI_M,
        N => KeyCode::ANSI_N,
        O => KeyCode::ANSI_O,
        P => KeyCode::ANSI_P,
        Q => KeyCode::ANSI_Q,
        R => KeyCode::ANSI_R,
        S => KeyCode::ANSI_S,
        T => KeyCode::ANSI_T,
        U => KeyCode::ANSI_U,
        V => KeyCode::ANSI_V,
        W => KeyCode::ANSI_W,
        X => KeyCode::ANSI_X,
        Y => KeyCode::ANSI_Y,
        Z => KeyCode::ANSI_Z,
        Num0 => KeyCode::ANSI_0,
        Num1 => KeyCode::ANSI_1,
        Num2 => KeyCode::ANSI_2,
        Num3 => KeyCode::ANSI_3,
        Num4 => KeyCode::ANSI_4,
        Num5 => KeyCode::ANSI_5,
        Num6 => KeyCode::ANSI_6,
        Num7 => KeyCode::ANSI_7,
        Num8 => KeyCode::ANSI_8,
        Num9 => KeyCode::ANSI_9,
        Semicolon => KeyCode::ANSI_SEMICOLON,
        Equal => KeyCode::ANSI_EQUAL,
        Comma => KeyCode::ANSI_COMMA,
        Minus => KeyCode::ANSI_MINUS,
        Period => KeyCode::ANSI_PERIOD,
        Slash => KeyCode::ANSI_SLASH,
        Backquote => KeyCode::ANSI_GRAVE,
        BracketLeft => KeyCode::ANSI_LEFT_BRACKET,
        Backslash => KeyCode::ANSI_BACKSLASH,
        BracketRight => KeyCode::ANSI_RIGHT_BRACKET,
        Quote => KeyCode::ANSI_QUOTE,
        F1 => KeyCode::F1,
        F2 => KeyCode::F2,
        F3 => KeyCode::F3,
        F4 => KeyCode::F4,
        F5 => KeyCode::F5,
        F6 => KeyCode::F6,
        F7 => KeyCode::F7,
        F8 => KeyCode::F8,
        F9 => KeyCode::F9,
        F10 => KeyCode::F10,
        F11 => KeyCode::F11,
        F12 => KeyCode::F12,
        BackSpace => KeyCode::DELETE,
        Tab => KeyCode::TAB,
        Enter => KeyCode::RETURN,
        Shift => KeyCode::SHIFT,
        Control => KeyCode::CONTROL,
        Alt => KeyCode::OPTION,
        CapsLock => KeyCode::CAPS_LOCK,
        Esc => KeyCode::ESCAPE,
        Space => KeyCode::SPACE,
        Left => KeyCode::LEFT_ARROW,
        Up => KeyCode::UP_ARROW,
        Right => KeyCode::RIGHT_ARROW,
        Down => KeyCode::DOWN_ARROW,
        Np0 => KeyCode::ANSI_KEYPAD_0,
        Np1 => KeyCode::ANSI_KEYPAD_1,
        Np2 => KeyCode::ANSI_KEYPAD_2,
        Np3 => KeyCode::ANSI_KEYPAD_3,
        Np4 => KeyCode::ANSI_KEYPAD_4,
        Np5 => KeyCode::ANSI_KEYPAD_5,
        Np6 => KeyCode::ANSI_KEYPAD_6,
        Np7 => KeyCode::ANSI_KEYPAD_7,
        Np8 => KeyCode::ANSI_KEYPAD_8,
        Np9 => KeyCode::ANSI_KEYPAD_9,
        NpMultiply => KeyCode::ANSI_KEYPAD_MULTIPLY,
        NpAdd => KeyCode::ANSI_KEYPAD_PLUS,
        NpEnter => KeyCode::ANSI_KEYPAD_ENTER,
        NpSubtract => KeyCode::ANSI_KEYPAD_MINUS,
        NpDecimal => KeyCode::ANSI_KEYPAD_DECIMAL,
        NpDivide => KeyCode::ANSI_KEYPAD_DIVIDE,
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, thread};

    use core_graphics::{
        event::{CGEvent, CGEventType, EventField},
        event_source::{CGEventSource, CGEventSourceStateID},
    };
    use strum::IntoEnumIterator;

    use super::*;

    #[test]
    fn physical_keycodes_are_distinct() {
        assert_eq!(physical_keycode(VKey::Q), KeyCode::ANSI_Q);
        assert_eq!(physical_keycode(VKey::NpEnter), KeyCode::ANSI_KEYPAD_ENTER);
        let mut keycodes = HashSet::new();
        for key in VKey::iter() {
            assert!(
                keycodes.insert(physical_keycode(key)),
                "{key:?} shares a physical keycode"
            );
        }
    }

    #[test]
    #[ignore = "requires access to the macOS WindowServer"]
    fn physical_keys_create_events_on_a_playback_thread() {
        thread::spawn(|| {
            let source = CGEventSource::new(CGEventSourceStateID::Private).unwrap();
            for key in VKey::iter() {
                let code = physical_keycode(key);
                for (down, kind) in [(true, CGEventType::KeyDown), (false, CGEventType::KeyUp)] {
                    let event = CGEvent::new_keyboard_event(source.clone(), code, down).unwrap();
                    let kind = if matches!(
                        key,
                        VKey::Shift | VKey::Alt | VKey::Control | VKey::CapsLock
                    ) {
                        CGEventType::FlagsChanged
                    } else {
                        kind
                    };
                    assert_eq!(event.get_type() as u32, kind as u32, "{key:?}");
                    assert_eq!(
                        event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE),
                        i64::from(code)
                    );
                }
            }
        })
        .join()
        .unwrap();
    }
}
