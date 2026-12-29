"""Makes emulator/src/font.bin, the 256 letters of 8 x 16 dots of code page 437, from the font Spleen (BSD-2-Clause):
python tools/make_font.py spleen-8x16.bdf     https://github.com/fcambus/spleen"""
import pathlib, re, sys

LOW = "\0☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼"
# Three that Spleen does not have, drawn for this project
OWN = {"►": "00000080C0E0F0F8F0E0C08000000000", "◄": "00000002060E1E3E1E0E060200000000", "∟": "000000000000C0C0C0C0C0FE00000000"}

glyphs = {}
for part in pathlib.Path(sys.argv[1]).read_text().split("STARTCHAR")[1:]:
    code = int(re.search(r"ENCODING (-?\d+)", part)[1])
    glyphs[code] = bytes.fromhex("".join(re.search(r"BITMAP\n(.*?)ENDCHAR", part, re.S)[1].split()))
out = bytearray(4096)
for i in range(1, 256):
    char = LOW[i] if i < 32 else "\u2302" if i == 127 else bytes([i]).decode("cp437")
    data = bytes.fromhex(OWN[char]) if char in OWN else glyphs[ord(char)]
    assert len(data) == 16, char
    out[i * 16:i * 16 + 16] = data
(pathlib.Path(__file__).parent.parent / "emulator/src/font.bin").write_bytes(out)
