use device_query::Keycode;
use enigo::{Direction, Enigo, InputResult, Key, Keyboard, Settings};

use super::VKey;

// DeviceQuery reports both Enter keys as Enter on Windows.
pub(super) const NUMPAD_ENTER_SHORTCUT: Keycode = Keycode::Enter;
pub(super) const ALT_SHORTCUTS: &[Keycode] = &[Keycode::LAlt, Keycode::RAlt];

pub fn input_hint() -> &'static str {
    "请确认 Lyred 与目标游戏在同一桌面会话中，且权限级别一致。"
}

pub(super) fn settings() -> Settings {
    Settings::default()
}

pub fn send_key(output: &mut Enigo, key: VKey, direction: Direction) -> InputResult<()> {
    use VKey::*;

    // Enigo translates virtual keys into scan codes. Keypad Enter has its own extended scan code.
    let virtual_key = match key {
        NpEnter => return output.raw(0xe01c, direction),
        A => 65,
        B => 66,
        C => 67,
        D => 68,
        E => 69,
        F => 70,
        G => 71,
        H => 72,
        I => 73,
        J => 74,
        K => 75,
        L => 76,
        M => 77,
        N => 78,
        O => 79,
        P => 80,
        Q => 81,
        R => 82,
        S => 83,
        T => 84,
        U => 85,
        V => 86,
        W => 87,
        X => 88,
        Y => 89,
        Z => 90,
        Num0 => 48,
        Num1 => 49,
        Num2 => 50,
        Num3 => 51,
        Num4 => 52,
        Num5 => 53,
        Num6 => 54,
        Num7 => 55,
        Num8 => 56,
        Num9 => 57,
        Semicolon => 186,
        Equal => 187,
        Comma => 188,
        Minus => 189,
        Period => 190,
        Slash => 191,
        Backquote => 192,
        BracketLeft => 219,
        Backslash => 220,
        BracketRight => 221,
        Quote => 222,
        F1 => 112,
        F2 => 113,
        F3 => 114,
        F4 => 115,
        F5 => 116,
        F6 => 117,
        F7 => 118,
        F8 => 119,
        F9 => 120,
        F10 => 121,
        F11 => 122,
        F12 => 123,
        BackSpace => 8,
        Tab => 9,
        Enter => 13,
        Shift => 16,
        Control => 17,
        Alt => 18,
        CapsLock => 20,
        Esc => 27,
        Space => 32,
        Left => 37,
        Up => 38,
        Right => 39,
        Down => 40,
        Np0 => 96,
        Np1 => 97,
        Np2 => 98,
        Np3 => 99,
        Np4 => 100,
        Np5 => 101,
        Np6 => 102,
        Np7 => 103,
        Np8 => 104,
        Np9 => 105,
        NpMultiply => 106,
        NpAdd => 107,
        NpSubtract => 109,
        NpDecimal => 110,
        NpDivide => 111,
    };
    output.key(Key::Other(virtual_key), direction)
}
