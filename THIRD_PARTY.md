# What comes from others

No lawyer has seen this. This product uses DOS/32 Advanced DOS Extender technology.

## On the disk (`web/disk.img.gz`)

`tools/make_disk.py` puts it together from three packages and checks their SHA-256 sums. The files are not changed. The boot sector is the one of the MS-DOS floppy with the numbers of this disk. `MOUSE.COM`, `KEYS.COM`, `CONFIG.SYS` and the batch files were written for this project.

| What | From | License |
|---|---|---|
| MS-DOS 4.00: `IO.SYS`, `MSDOS.SYS`, `COMMAND.COM`, boot sector | [tgies/MS-DOS](https://github.com/tgies/MS-DOS), release 4.0-c860389, built from the source that [Microsoft](https://github.com/microsoft/MS-DOS) published. It is **not** an official binary of Microsoft: the makers of that build corrected damaged characters and paths in the source | MIT, Copyright (c) Microsoft Corporation: [licenses/MS-DOS-MIT.txt](licenses/MS-DOS-MIT.txt) |
| [FastDoom](https://github.com/viti95/FastDoom) 1.3.0 by Victor Nieto (viti95) and contributors, from the DOOM source released by id Software: `FDOOM13H.EXE`, `FREEDM1.TCF`, `FONTH.WAD`, `DATA`, `TEXT`, `LEVELS` | release 1.3.0 | GPL-2.0: [licenses/FASTDOOM-GPL-2.0.txt](licenses/FASTDOOM-GPL-2.0.txt). The source of this version is in [source/FastDoom-1.3.0.tar.gz](source) |
| DOS/32 Advanced DOS Extender by Narech K., a part of `FDOOM13H.EXE` | the same release | [licenses/DOS32A-LICENSE.txt](licenses/DOS32A-LICENSE.txt) |
| [Freedoom](https://freedoom.github.io/) Phase 1 0.13.0 by the contributors to the Freedoom project: `freedoom1.wad`, here called `FREEDM1.WAD` | release 0.13.0 | BSD-3-Clause: [licenses/FREEDOOM-COPYING.txt](licenses/FREEDOOM-COPYING.txt), names: [licenses/FREEDOOM-CREDITS.txt](licenses/FREEDOOM-CREDITS.txt) |

## Elsewhere

| What | Where | License |
|---|---|---|
| Letters of the text screen (`emulator/src/font.bin`, a part of `web/emu.wasm`): [Spleen](https://github.com/fcambus/spleen) by Frederic Cambus. Three letters that it does not have were drawn for this project | in the repository | BSD-2-Clause: [licenses/SPLEEN-LICENSE.txt](licenses/SPLEEN-LICENSE.txt) |
| [Pyxel](https://github.com/kitao/pyxel) 3.0.8 by Takashi Kitao, with [Pyodide](https://github.com/pyodide/pyodide) | loaded by the page from kitao.dev | MIT, MPL-2.0 |

## Used for tests only, not included

| What | License |
|---|---|
| [SingleStepTests/80386](https://github.com/SingleStepTests/80386) by Daniel Balsom, recorded from a real 386 | MIT, the data public domain |
| [ymfm](https://github.com/aaronsgiles/ymfm) by Aaron Giles | BSD-3-Clause |
| Freedoom 0.12.1, as "a WAD of one's own" | BSD-3-Clause |
| The shareware `DOOM1.WAD` 1.9 of id Software, from the Ubuntu package `doom-wad-shareware`, which holds the words of John Carmack that it is freely distributable | its own license |
| Other versions of FastDoom 1.3.0 (GPL-2.0), small games by Oscar Toledo G., and the demo of Little Game Engine by mills32: [CHECKED.md](CHECKED.md) | as their authors say |
| DOSBox, to see that FastDoom runs with Freedoom. No code of it is in here | GPL-2.0 |

## Names

MS-DOS is a trademark of Microsoft. DOOM is a trademark of id Software. AdLib and Sound Blaster are names of products of Ad Lib and Creative Technology. They are only used here to say what this program does.
