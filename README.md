<p align="center"><img src="docs/logo.svg" width="96" alt="Vibesert"></p>
<h1 align="center">Vibesert</h1>
<p align="center">A native IServ app for Windows.</p>
<p align="center"><a href="https://github.com/Henny263462/vibesert/releases/latest/download/Vibesert-Setup.exe">Download for Windows</a> · <a href="https://henny263462.github.io/vibesert/">Website</a> · <a href="https://henny263462.github.io/vibe/">All Vibe apps</a></p>

![The start page with tasks, e-mail, calendar and news](docs/shots/start-light.webp)

Vibesert signs in to the IServ server of your school and shows tasks, e-mail, calendar, files and news in a real Windows program.
It is written entirely in Rust, and [GPUI](https://www.gpui.rs) draws the interface on the graphics card. There is no browser inside.

The interface speaks English and German.

## Download

For Windows 10 and 11, 64-bit:

- [Vibesert-Setup.exe](https://github.com/Henny263462/vibesert/releases/latest/download/Vibesert-Setup.exe) installs it for your account, without administrator rights. You can remove it in the Windows settings.
- [Vibesert.exe](https://github.com/Henny263462/vibesert/releases/latest/download/Vibesert.exe) is the portable version: one file that runs from anywhere.

The files are not signed, so Windows may warn you on the first start. Choose "More info" and then "Run anyway" if you trust them, or [build it yourself](#build).

Vibesert is still young, and every school sets up IServ a little differently. If something does not work at yours, please [open an issue](https://github.com/Henny263462/vibesert/issues), without passwords or names.

### Updates

Vibesert updates itself, installed or portable. It looks for a new version at the start and every hour, loads it in the background, compares its SHA-256 with the one GitHub lists and uses it from the next start on. "Restart" at the top switches at once.
Under Settings, Updates you can turn this off or change the channel:

| Channel | What you get |
| --- | --- |
| Release | Finished versions |
| Dev | A new build after every change to the program. It may have bugs. Also under [Releases](https://github.com/Henny263462/vibesert/releases) |

If you go back from Dev to Release, you keep your build until a newer release is out.
The check asks GitHub for the list of versions and sends nothing about you or your school. A program you built yourself does not update.

## What it does

- Start page with open tasks, new e-mails, the next events and news
- Tasks: read them and load the attached files
- E-mail: read, write, reply, attach files, star, move between folders
- Calendar: month view with the events of each day
- Files: browse, upload, download, new folders
- News and notifications
- Sign in with a second factor
- Light, dark or like Windows, ten accent colours and six backgrounds

Everything else your school has switched on is in the sidebar too and opens in your browser. Handing in a task also opens the browser for now.

## Keys

| Key | What happens |
| --- | --- |
| `Ctrl 1` to `Ctrl 6` | Start, e-mail, tasks, calendar, files, news |
| `Ctrl N` | Write an e-mail |
| `Ctrl R` or `F5` | Refresh |
| `Ctrl B` | Show or hide the sidebar |
| `Ctrl ,` | Settings |
| `Alt Left` | Back |

## Your password

It goes only to the server of your school. If you choose "Stay signed in", Windows encrypts it for your account on this computer. Signing out deletes it.
Vibesert does not come from IServ GmbH. IServ has no public interface for apps, so an update of the server can break parts of it.

## Build

You need [Rust](https://rustup.rs) and the C++ build tools for Windows.

```
cargo build --release -p vibesert
cargo test --workspace
python tools/check.py
```

The tests run against a small copy of an IServ server inside the project (`crates/core/src/fake`).

## License

[AGPL-3.0](LICENSE). The font Inter (SIL Open Font License) and the Lucide icons (ISC) keep their own licences, see [licenses](licenses).
