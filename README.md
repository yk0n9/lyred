# Lyred

Lyred 把 MIDI 文件映射为前台游戏的键盘和鼠标输入。支持原神、VRChat 中文吧和三角洲行动的演奏映射。桌面界面使用 [CPUI](https://cpui.io/)。

## 安装与运行

可下载 [Release](https://github.com/yk0n9/lyred/releases/latest)，也可以使用当前稳定版 Rust 从源码构建。

```sh
cargo build --release --locked
cargo run --release --locked
cargo run --release --locked -- "/path/to/song.mid"
```

也可以在启动时传入目录。支持 `.mid` 和 `.midi`，扩展名不区分大小写。

| 平台 | 游戏输入与桌面集成 |
| --- | --- |
| Windows | 支持游戏按键与全局快捷键。若游戏以管理员身份运行，Lyred 也需要相同权限。 |
| macOS | 在「系统设置 → 隐私与安全性 → 辅助功能」中授权 Lyred 或启动它的终端。授权后可在设置页重新连接全局输入。演奏映射和快捷键按 ANSI 物理键位识别。 |
| Linux | 支持 X11 下的游戏输入和全局快捷键。Wayland 下可打开界面、管理曲库和导出，游戏输入仅可用于接受 XWayland 输入的窗口。全局快捷键建议在 X11 会话使用。 |

在 Debian 或 Ubuntu 上，先安装以下构建依赖。

```sh
sudo apt install pkg-config libx11-dev libxkbcommon-dev libwayland-dev libfontconfig1-dev
```

Linux 桌面可安装 `fonts-noto-cjk` 来补充中文字体。系统文件对话框需要可用的桌面文件选择器，如 XDG Desktop Portal、Zenity 或 KDialog。

## 演奏

1. 打开 MIDI 文件或目录，也可以把文件或目录拖入窗口。在「演奏」页选择游戏映射，并按需调整速度与全曲移调。
2. 点击「播放」后，在三秒内将焦点切换到游戏窗口。回到 Lyred 时，演奏会暂停。在游戏窗口里按全局播放键可立即开始或继续。
3. 在「音轨」页选择要演奏的音轨，也可以独立移调。进度条支持跳转，曲库支持搜索、单曲循环、列表循环和列表随机。
4. 默认全局快捷键为 Space 播放或继续、Backspace 暂停、Control 停止。可在「映射与快捷键」页重新绑定。原神谱可以导出为键盘谱或数字谱，导出会采用当前音轨和移调设置。

Lyred 将曲库目录、游戏映射、速度、播放模式与快捷键保存在系统的应用配置目录。首次启动时可读取当前目录中的旧版 `config.ron`。

## Android

[LyredForAndroid](https://github.com/yk0n9/lyred-android)
