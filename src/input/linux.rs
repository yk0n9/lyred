use device_query::Keycode;
use enigo::{Direction, Enigo, InputResult, Key, Keyboard, Settings};

use super::VKey;

pub(super) const NUMPAD_ENTER_SHORTCUT: Keycode = Keycode::NumpadEnter;
pub(super) const ALT_SHORTCUTS: &[Keycode] = &[Keycode::LAlt, Keycode::RAlt];

pub fn input_hint() -> &'static str {
    "游戏输入和全局快捷键需要 X11；Wayland 会话下仅可向接受 XWayland 输入的应用发送按键。"
}

pub(super) fn settings() -> Settings {
    Settings {
        linux_delay: 0,
        ..Settings::default()
    }
}

pub fn send_key(output: &mut Enigo, key: VKey, direction: Direction) -> InputResult<()> {
    use VKey::*;

    let output_key = match key {
        NpEnter => Key::Other(0xff8d),
        A => Key::Unicode('a'),
        B => Key::Unicode('b'),
        C => Key::Unicode('c'),
        D => Key::Unicode('d'),
        E => Key::Unicode('e'),
        F => Key::Unicode('f'),
        G => Key::Unicode('g'),
        H => Key::Unicode('h'),
        I => Key::Unicode('i'),
        J => Key::Unicode('j'),
        K => Key::Unicode('k'),
        L => Key::Unicode('l'),
        M => Key::Unicode('m'),
        N => Key::Unicode('n'),
        O => Key::Unicode('o'),
        P => Key::Unicode('p'),
        Q => Key::Unicode('q'),
        R => Key::Unicode('r'),
        S => Key::Unicode('s'),
        T => Key::Unicode('t'),
        U => Key::Unicode('u'),
        V => Key::Unicode('v'),
        W => Key::Unicode('w'),
        X => Key::Unicode('x'),
        Y => Key::Unicode('y'),
        Z => Key::Unicode('z'),
        Num0 => Key::Unicode('0'),
        Num1 => Key::Unicode('1'),
        Num2 => Key::Unicode('2'),
        Num3 => Key::Unicode('3'),
        Num4 => Key::Unicode('4'),
        Num5 => Key::Unicode('5'),
        Num6 => Key::Unicode('6'),
        Num7 => Key::Unicode('7'),
        Num8 => Key::Unicode('8'),
        Num9 => Key::Unicode('9'),
        Semicolon => Key::Unicode(';'),
        Equal => Key::Unicode('='),
        Comma => Key::Unicode(','),
        Minus => Key::Unicode('-'),
        Period => Key::Unicode('.'),
        Slash => Key::Unicode('/'),
        Backquote => Key::Unicode('`'),
        BracketLeft => Key::Unicode('['),
        Backslash => Key::Unicode('\\'),
        BracketRight => Key::Unicode(']'),
        Quote => Key::Unicode('\''),
        F1 => Key::F1,
        F2 => Key::F2,
        F3 => Key::F3,
        F4 => Key::F4,
        F5 => Key::F5,
        F6 => Key::F6,
        F7 => Key::F7,
        F8 => Key::F8,
        F9 => Key::F9,
        F10 => Key::F10,
        F11 => Key::F11,
        F12 => Key::F12,
        BackSpace => Key::Backspace,
        Tab => Key::Tab,
        Enter => Key::Return,
        Shift => Key::Shift,
        Control => Key::Control,
        Alt => Key::Alt,
        CapsLock => Key::CapsLock,
        Esc => Key::Escape,
        Space => Key::Space,
        Left => Key::LeftArrow,
        Up => Key::UpArrow,
        Right => Key::RightArrow,
        Down => Key::DownArrow,
        Np0 => Key::Numpad0,
        Np1 => Key::Numpad1,
        Np2 => Key::Numpad2,
        Np3 => Key::Numpad3,
        Np4 => Key::Numpad4,
        Np5 => Key::Numpad5,
        Np6 => Key::Numpad6,
        Np7 => Key::Numpad7,
        Np8 => Key::Numpad8,
        Np9 => Key::Numpad9,
        NpMultiply => Key::Multiply,
        NpAdd => Key::Add,
        NpSubtract => Key::Subtract,
        NpDecimal => Key::Decimal,
        NpDivide => Key::Divide,
    };
    output.key(output_key, direction)
}
