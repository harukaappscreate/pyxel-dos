# pyxel-dos (unofficial)

**MS-DOS 4.00 starts inside a [Pyxel](https://github.com/kitao/pyxel) app in the browser. Type DOOM and press Enter: [FastDoom](https://github.com/viti95/FastDoom) begins with the free levels of [Freedoom](https://freedoom.github.io/), with music and sound effects.** ([日本語](README.ja.md))

### ▶ [Open it in the browser](https://harukaappscreate.github.io/pyxel-dos/)

[![MS-DOS in a Pyxel app: DOOM is typed at the prompt, and Freedoom begins](images/demo.gif)](https://harukaappscreate.github.io/pyxel-dos/)

Nothing is prepared in advance, not even a snapshot: a PC with a 386, written from scratch, loads the boot sector, IO.SYS, MSDOS.SYS and COMMAND.COM from its disk every time.

> An **unofficial hobby project** by one person, not connected with, endorsed or sponsored by Microsoft, id Software, or the makers of FastDoom, Freedoom, DOS/32A or Pyxel. No warranty.
> There is **nothing of the original DOOM data** in it. This product uses DOS/32 Advanced DOS Extender technology.

## Play

1. Start it with a click. After a moment you see `C:\>`.
2. Type `DOOM` and press Enter, or use the button *DOOM ⏎* below the screen. Loading takes some seconds. The title stands still for about ten seconds, then the game plays by itself; press Enter for the menu.
3. Play. `Esc` opens the menu, *Quit Game* leads back to DOS. `DIR`, `TYPE`, `VER` and the like work there, too.

| Key | In the game |
|---|---|
| W A S D | move: forward, left, back, right |
| Mouse, after a click on the picture | turn; the button fires. `Esc` gives the mouse back and opens the menu |
| ← → | turn |
| ↑ ↓ | forward, back |
| D-pad of a gamepad | move and turn |
| F, the mouse button, Ctrl, or button A | fire |
| E, Space, or button B | open doors, press switches |
| Shift | run |
| 1 to 7 | choose a weapon |

Use F or a click to fire while you move: on a Mac, Ctrl with an arrow key may switch desktops, and on Windows and Linux Ctrl with W closes the tab.
The second meaning of W A S D, E and F is there only while a game is on the screen. For two seconds after a letter of the right half of the keyboard they are plain letters, so that the cheat words can be typed.

`DOOM -warp 1 1` starts in the first level at once.

**Your own WAD:** drop it on the page, or use *Your WAD*. It takes the place of the levels of Freedoom until you close the page. It has to be an IWAD of up to 29 MB: of the form of DOOM, with levels like E1M1, or of DOOM II, with levels like MAP01. The PC starts again; type `DOOM`. If the game does not know the size of your WAD, it asks whether to go on: press `Y`. Add-ons (PWAD) do not work. It stays in your browser; the page has no part that sends it anywhere.
What a program writes to the disk, saved games too, is forgotten when you close the page.

## How it works

| Part | What it does |
|---|---|
| `emulator/` | The PC, in Rust, made into WebAssembly: a 386 (real, protected and virtual 8086 mode, paging), 16 MB of memory, VGA text and 320 x 200 in 256 colours, disk, timer, keyboard, BIOS. No floating point |
| `emulator/src/sound.rs` | A sound card: the AdLib chip YM3812 for the music, a Sound Blaster 2.0 for the effects, and the PC speaker |
| `web/emu.js` | Gives the PC its time, puts its picture together, and books its sound with the browser |
| `web/main.py` | The Pyxel app: copies the picture to the screen of Pyxel in 256 colours, and sends the keys and the gamepad of Pyxel to the PC |
| `web/disk.img.gz` | The hard disk: MS-DOS 4.00, FastDoom 1.3.0 and Freedoom Phase 1 0.13.0, put together by `tools/make_disk.py` |
| `web/font.bin` | Letters for the text screen, from the public-domain Shinonome font |

The clock of the PC follows the clock on the wall, whatever the speed of your computer is. A slower computer shows fewer pictures in a second. The number of MIPS below the screen says how many million instructions the 386 does in a second.

## What does not work

- Floating point, other VGA modes than the two above (the 16-colour ones are only a sketch), CD-ROM, joystick, the wheel and the up and down of the mouse
- The rhythm mode of the AdLib chip, recording with the Sound Blaster
- Segment limits and LOCK prefixes are not checked as a real 386 does it
- Other DOS programs were not tried
- It is not a program for phones: there is a button that types DOOM and a gamepad on the screen, but it was not tried there

[CHECKED.md](CHECKED.md) says what was checked, and how.

## Run it on your computer

`python -m http.server` in this folder, then open http://localhost:8000/ . The page loads Pyxel 3.0.8 from kitao.dev.

To build it again: `cargo build --release --lib --target wasm32-unknown-unknown` in `emulator/` makes `web/emu.wasm`; `python tools/make_disk.py disk.img` names the three packages it needs, checks them and makes the disk (then `gzip -9n`).

## How AI was used

haruka_apps had the idea and decides what it should be. AIs wrote the program and did the measuring: one wrote the first version of the PC, and Claude found and corrected mistakes in it, made it faster, and wrote the sound card and the page.

## License

What was written for this project is under the [MIT license](LICENSE). The disk image also holds the work of others under their own licenses: MS-DOS 4.00 (MIT), FastDoom (GPL-2.0, its source is in [source/](source)), DOS/32A and Freedoom.
[THIRD_PARTY.md](THIRD_PARTY.md) names everything.
