#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use cpui::{Bitmap, Options};
use lyred::ui::Player;

fn main() -> Result<(), cpui::Error> {
    let mut options = Options::new("Lyred · MIDI 游戏演奏")
        .app_id("com.yk0n9.lyred")
        .size(840, 650)
        .min_size(510, 440)
        .centered();
    if let Ok(icon) = Bitmap::from_png(include_bytes!("../resources/lyre.png")) {
        options = options.icon(icon);
    }
    cpui::run(
        options,
        Player::new(std::env::args_os().nth(1).map(Into::into)),
    )
}
