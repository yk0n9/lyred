use device_query::{DeviceQuery, DeviceState, Keycode};
use enigo::Enigo;
use serde::{Deserialize, Serialize};
use strum::{AsRefStr, EnumIter};

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "windows.rs"]
mod platform;

pub use platform::{input_hint, send_key};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumIter, AsRefStr, Serialize, Deserialize)]
pub enum VKey {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Num0,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    Semicolon,
    Equal,
    Comma,
    Minus,
    Period,
    Slash,
    Backquote,
    BracketLeft,
    Backslash,
    BracketRight,
    Quote,

    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,

    BackSpace,
    Tab,
    Enter,
    Shift,
    Control,
    Alt,
    CapsLock,
    Esc,
    Space,

    Left,
    Up,
    Right,
    Down,

    Np0,
    Np1,
    Np2,
    Np3,
    Np4,
    Np5,
    Np6,
    Np7,
    Np8,
    Np9,
    NpMultiply,
    NpAdd,
    NpEnter,
    NpSubtract,
    NpDecimal,
    NpDivide,
}

impl VKey {
    pub fn shares_shortcut(self, other: Self) -> bool {
        self.shortcut_codes()
            .iter()
            .any(|code| other.shortcut_codes().contains(code))
    }

    fn shortcut_codes(self) -> &'static [Keycode] {
        use Keycode::*;
        match self {
            Self::A => &[A],
            Self::B => &[B],
            Self::C => &[C],
            Self::D => &[D],
            Self::E => &[E],
            Self::F => &[F],
            Self::G => &[G],
            Self::H => &[H],
            Self::I => &[I],
            Self::J => &[J],
            Self::K => &[K],
            Self::L => &[L],
            Self::M => &[M],
            Self::N => &[N],
            Self::O => &[O],
            Self::P => &[P],
            Self::Q => &[Q],
            Self::R => &[R],
            Self::S => &[S],
            Self::T => &[T],
            Self::U => &[U],
            Self::V => &[V],
            Self::W => &[W],
            Self::X => &[X],
            Self::Y => &[Y],
            Self::Z => &[Z],
            Self::Num0 => &[Key0],
            Self::Num1 => &[Key1],
            Self::Num2 => &[Key2],
            Self::Num3 => &[Key3],
            Self::Num4 => &[Key4],
            Self::Num5 => &[Key5],
            Self::Num6 => &[Key6],
            Self::Num7 => &[Key7],
            Self::Num8 => &[Key8],
            Self::Num9 => &[Key9],
            Self::Semicolon => &[Semicolon],
            Self::Equal => &[Equal],
            Self::Comma => &[Comma],
            Self::Minus => &[Minus],
            Self::Period => &[Dot],
            Self::Slash => &[Slash],
            Self::Backquote => &[Grave],
            Self::BracketLeft => &[LeftBracket],
            Self::Backslash => &[BackSlash],
            Self::BracketRight => &[RightBracket],
            Self::Quote => &[Apostrophe],
            Self::F1 => &[F1],
            Self::F2 => &[F2],
            Self::F3 => &[F3],
            Self::F4 => &[F4],
            Self::F5 => &[F5],
            Self::F6 => &[F6],
            Self::F7 => &[F7],
            Self::F8 => &[F8],
            Self::F9 => &[F9],
            Self::F10 => &[F10],
            Self::F11 => &[F11],
            Self::F12 => &[F12],
            Self::BackSpace => &[Backspace],
            Self::Tab => &[Tab],
            Self::Enter => &[Enter],
            Self::Shift => &[LShift, RShift],
            Self::Control => &[LControl, RControl],
            Self::Alt => platform::ALT_SHORTCUTS,
            Self::CapsLock => &[CapsLock],
            Self::Esc => &[Escape],
            Self::Space => &[Space],
            Self::Left => &[Left],
            Self::Up => &[Up],
            Self::Right => &[Right],
            Self::Down => &[Down],
            Self::Np0 => &[Numpad0],
            Self::Np1 => &[Numpad1],
            Self::Np2 => &[Numpad2],
            Self::Np3 => &[Numpad3],
            Self::Np4 => &[Numpad4],
            Self::Np5 => &[Numpad5],
            Self::Np6 => &[Numpad6],
            Self::Np7 => &[Numpad7],
            Self::Np8 => &[Numpad8],
            Self::Np9 => &[Numpad9],
            Self::NpMultiply => &[NumpadMultiply],
            Self::NpAdd => &[NumpadAdd],
            Self::NpEnter => &[platform::NUMPAD_ENTER_SHORTCUT],
            Self::NpSubtract => &[NumpadSubtract],
            Self::NpDecimal => &[NumpadDecimal],
            Self::NpDivide => &[NumpadDivide],
        }
    }
}

pub struct ShortcutInput(DeviceState);

impl ShortcutInput {
    pub fn open() -> Option<Self> {
        DeviceState::checked_new().map(Self)
    }

    pub fn read<const N: usize>(&self, bindings: [VKey; N]) -> [bool; N] {
        let pressed = self.0.get_keys();
        bindings.map(|key| {
            key.shortcut_codes()
                .iter()
                .any(|code| pressed.contains(code))
        })
    }
}

pub fn open_output() -> Result<Enigo, String> {
    Enigo::new(&platform::settings())
        .map_err(|error| format!("无法初始化游戏输入：{error}。{}", input_hint()))
}
