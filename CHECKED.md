# What was checked, and what was not

Checked on 2026-12-29 on Linux: with programs of the emulator itself, in Node.js, and in Chrome, where pictures are drawn without a graphics chip and two slow processor cores do everything.

## Checked

| What | How | Result |
|---|---|---|
| The page | Chrome for Linux: start by a click, `DOOM` typed with real key presses, the title, the demos of the game, a WAD chosen on the page | works. The 386 does 10 to 22 million instructions in a second there, and the counter of the game shows 14 to 21 pictures in a second. The first version of the page stopped with an error when the game changed the screen, and again at the first sound; both are corrected |
| DOS | starts from the disk to `C:\>`; `DIR`; back to DOS with *Quit Game* | works |
| The game | new game by the menu, walking, turning, shooting, switches of weapons in the demos | works |
| Keys (2026-12-30) | Chrome for Linux: W A S D, F, E and a click in the first level, W and S in the menu, W while F is held, a cheat word typed, `doom -warp 1 1` typed at the DOS prompt | each did its work; at the DOS prompt the letters stay letters |
| Mouse (2026-12-30) | in Node.js: 2048 steps to the right, four times (`emu_mouse`). In Chrome for Linux: a click takes the mouse, moves to the right and to the left, giving it back | four times is one full turn and the first picture again; in Chrome the view follows, and the menu opens once when the mouse is given back |
| A WAD of your own (2026-12-30) | Freedoom 0.13.0 Phase 2, the form of DOOM II, in Node.js and by the button of the page in Chrome; Phase 1 with levels left out, so that it has the form of the shareware and of the registered DOOM, in Node.js; the shareware `DOOM1.WAD` 1.9 of the original DOOM (not included here), in Node.js at 20, 40 and 60 million instructions in a second and in Chrome, also put in while another game was running | all of them start and show their first level. Before that day the form of DOOM II did not start, because the game goes by the name of the file; the page now gives the name that fits |
| Texts of the game (2026-12-30) | `TEXT` and `LEVELS` of FastDoom were missing on the disk and are there now | the questions of the game are to be read |
| ZIP and drive D: (2026-12-30) | `node tests/drive_test.mjs`: a ZIP with two programs, a folder and long names; and in Chrome a ZIP with the EGA version of FastDoom, put on the page while the PC was running | the list of the files, starting, writing a file and the graphics work |
| Other programs, each from drive D: in Node.js (2026-12-30). **None of them is included here** | FastDoom 1.3.0 in versions for other screens, with the shareware `DOOM1.WAD`: `FDOOM` `FDOOMX` `FDOOMH` (256 colours in planes), `FDOOMEGA`, `FDOOMCGA` `FDOOM400` `FDOOMPCP` (4 colours), `FDOOMBWC` `FDOOMCVB` (2 colours), `FDOOMT1` `FDOOMT12` `FDOOMT25` `FDOOMT43` `FDOOMT50` (letters) | these 14 show the first level |
| | the same: `FDOOMC16`, `FDOOMCAH` | the picture fills only the upper half. They are made for a real CGA, whose registers a VGA does not have |
| | the same: `FDOOMCDA`, `FDOOMVBR`, `FDOOM512` | no picture: they want a second screen, VESA, or one of two models of the CGA |
| | [invaders, fbird, pillman, bricks](https://github.com/nanochess) and [bootRogue](https://github.com/nanochess/bootRogue) by Oscar Toledo G. | they start; one screen of each was looked at |
| | [Little Game Engine](https://github.com/mills32/Little-Game-Engine-for-VGA) by mills32, its demo with 256 and with 16 colours, AdLib; in Chrome as a ZIP, too | the title, the menu and the first level with its scrolling map |
| Instructions of the 386 | [SingleStepTests/80386](https://github.com/SingleStepTests/80386), recorded from a real 386 in real mode, with 16-bit and 32-bit operands and addresses (`emulator/src/bin/sst.rs`) | 913,441 tests, 822 with a difference. 313 of them are IN and INS, which read the devices of this PC, 493 only have 0 instead of 10000h as the next address behind the end of a segment, and 16 are rare cases of IDIV, AAM 0, REP MOVS, REP STOS and CALL. The tests found mistakes in DAA, DAS, AAA, AAS, BT, BTS, BTR, BTC, SHLD, SHRD, POP, ENTER, LEAVE and IRET, which are corrected |
| Protected mode, paging | `emulator/tests/cpu_tests.rs`, and the game itself, which runs in protected mode | 11 tests passed |
| Making the emulator faster | 500 million instructions before and after: all of the memory and the registers compared every 25 million (`emulator/src/bin/bench.rs`) | the same; about 2.5 times as fast |
| Speed of time (2026-12-30) | the timer interrupts counted for a second, the time the title stays, and the notes of the first level of the shareware DOOM against the times in its music file | until that day the timer gave half of the interrupts, and the game and its music ran at half speed. Now 100 of 100 interrupts come, the title stays for 5.15 s (170 of 35 ticks in a second are 4.9 s, the rest is loading), and the music has the speed of the file |
| Loading | clusters of 8 KB on the disk instead of 2 KB, as MS-DOS walks along the clusters of a file | from typing DOOM to the title: about 110 million instructions instead of 420 million |
| AdLib | 37 notes against [ymfm](https://github.com/aaronsgiles/ymfm) (`tests/opl.py`) | the loudness in time differs by 0.43 dB at most, on average over a note |
| Sound Blaster | the sound of the pistol of Freedoom searched for in what comes out | found |
| What is on the disk | the disk of the first version made again from the three packages, with their SHA-256 sums | the same in every byte. After that the size of the clusters and the settings for the sound and the mouse were changed, and `MOUSE.COM` (13 bytes, written for this) was added |
| The emulator of the page | `node tests/wasm_test.mjs` | DOS, the game, a picture and sound |

## Not checked

- A ZIP on an ordinary computer. On one of them DOOM was played by hand, also in the version with drive D:, and it ran; nothing was measured
- Other browsers, phones, a gamepad
- A real PC. Nothing here was compared with one, except by the recorded tests
- The data of the original DOOM other than the shareware version, DOOM II among them
- 845,259 of the recorded tests were left out: exceptions by segment limits and LOCK prefixes, which this emulator does not look at, and places in memory that are not plain memory in a PC
- Saved games, playing for a long time, playing over a network
- Any commercial game or program for DOS
