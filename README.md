<p align="center"><img src="assets/icon_1024.png" width="96" alt="NetSight icon"></p>

<h1 align="center">NetSight</h1>

<p align="center">A light Windows tray app that shows what is using your internet, on your PC and on the phone you tether through, and lets Claude see it too.</p>

## What it does

- **Live view**: download, upload, ping, packet loss, and which apps are using the network right now.
- **Phone tethering**: with an Android phone on USB debugging, it splits the phone's mobile data into what it forwards to the PC and what its own apps use, and shows 4G and 5G signal quality.
- **History**: data used per day, week, or phone data cycle, per app on the PC and the phone, and every slow period with what was busy at the time.
- **Game mode**: while a game runs (or when you switch it on), it pauses download apps, caps uploads of chosen apps, and blocks background data of the phone's own apps. Everything is undone when the game closes, when you quit, or after a crash.
- **MCP server**: Claude (or any MCP client) can ask about live status, usage, top apps, history, slow periods, and turn game mode on or off.
- **Light**: the background collector uses about 12 MB of RAM. The window only runs while it is open.

## Requirements

- Windows 10 or 11.
- Optional: an Android phone with USB debugging, and `adb` (Android SDK platform-tools) in `PATH` or `%LOCALAPPDATA%\Android\Sdk\platform-tools`.
- To build: Rust (stable).

## Build and run

```
cargo build --release
target\release\netsight.exe --collect
target\release\netsight.exe
```

`--collect` starts the collector and the tray icon. Running with no arguments opens the window, and starts the collector if it is not running. Right-click the tray icon for game mode, start with Windows, and quit. The **Settings** page in the window has the rest: Claude, start with Windows, admin features, ping target, data cycle day, and game mode options.

### Admin features

Live speeds per app (the kernel network trace Resource Monitor uses) and upload caps (Windows QoS) need admin. In **Settings** or the tray menu choose **Enable admin features**: one UAC prompt registers a logon task that starts the collector elevated, with no prompt after that.

### Claude / MCP

NetSight connects itself to Claude. When the collector starts it registers the `netsight` MCP server (user scope) in every Claude Code config it finds, and in Claude Desktop if it is installed, and adds a short block to each global `CLAUDE.md` that tells Claude when to use it. The block sits between `<!-- netsight:start -->` and `<!-- netsight:end -->` and is the only part it touches.

Config folders it looks in: `~/.claude`, `CLAUDE_CONFIG_DIR`, any folder listed in `claude_config_dirs` in `settings.json`, and the config folder of any Claude session that has started the MCP server. Connect, remove, or turn this off in **Settings → Claude**. To do it by hand:

```
claude mcp add netsight --scope user -- "C:\path\to\netsight.exe" mcp
```

Tools: `live_status`, `usage`, `top_apps`, `history`, `slow_periods`, `game_mode`.

## Settings

Files live in `%LOCALAPPDATA%\NetSight`:

- `settings.json`: `ping_target` (default `1.1.1.1`), `data_cycle_day` (`null` reads it from the phone), and `claude_config_dirs` (extra Claude config folders). Changes apply within 30 s.
- `gamemode.json`: `games` that turn game mode on, `pause_apps`, `upload_caps_kbps` per app, `phone_block_background_data`. Open it from the tray with **Game mode → Edit games and apps**. Changes apply within 30 s.
- `netsight.db`: the history (SQLite). Samples are kept 62 days.

## Privacy

Everything stays on your machine. NetSight makes no network requests other than its ping. The only files it writes outside its data folder are the Claude configs and `CLAUDE.md` blocks described above.
