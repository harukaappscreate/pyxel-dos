"""pyxel-dos: the Pyxel app. Its screen shows the PC that emu.js and emu.wasm run, and its keys go to that PC.

Copyright (c) 2026 haruka_apps. MIT License.
"""
import pyxel
from js import window

PC = window.pyxelDos
# Keys of Pyxel -> scan codes of the PC keyboard (set 1). Those of the second list are sent with E0 in front
KEYS = {}
for first, row in ((0x01, "ESCAPE 1 2 3 4 5 6 7 8 9 0 MINUS EQUALS BACKSPACE TAB Q W E R T Y U I O P LEFTBRACKET RIGHTBRACKET RETURN LCTRL A S D F G H J K L "
                          "SEMICOLON QUOTE BACKQUOTE LSHIFT BACKSLASH Z X C V B N M COMMA PERIOD SLASH RSHIFT KP_MULTIPLY LALT SPACE CAPSLOCK "
                          "F1 F2 F3 F4 F5 F6 F7 F8 F9 F10"), (0x47, "KP_7 KP_8 KP_9 KP_MINUS KP_4 KP_5 KP_6 KP_PLUS KP_1 KP_2 KP_3 KP_0 KP_PERIOD"), (0x57, "F11 F12")):
    for code, name in enumerate(row.split(), first): KEYS[getattr(pyxel, "KEY_" + name)] = (code,)
for name, code in dict(HOME=0x47, UP=0x48, PAGEUP=0x49, LEFT=0x4B, RIGHT=0x4D, END=0x4F, DOWN=0x50, PAGEDOWN=0x51, INSERT=0x52, DELETE=0x53, RCTRL=0x1D, RALT=0x38, KP_ENTER=0x1C, KP_DIVIDE=0x35).items():
    KEYS[getattr(pyxel, "KEY_" + name)] = (0xE0, code)
# A gamepad plays: move, fire, open, run, and Enter, Escape for the menu
PAD = {"DPAD_UP": (0xE0, 0x48), "DPAD_DOWN": (0xE0, 0x50), "DPAD_LEFT": (0xE0, 0x4B), "DPAD_RIGHT": (0xE0, 0x4D), "A": (0x1D,), "B": (0x39,), "X": (0x1C,), "Y": (0x2A,), "START": (0x1C,), "BACK": (0x01,)}
KEYS.update({getattr(pyxel, "GAMEPAD1_BUTTON_" + name): code for name, code in PAD.items()})
# While a game is on the screen these do a second thing: W A S D move, F and the mouse button fire, E opens.
# Ctrl with an arrow key belongs to the system on a Mac, and Ctrl with W closes the tab elsewhere
GAME = {pyxel.KEY_W: (0xE0, 0x48), pyxel.KEY_S: (0xE0, 0x50), pyxel.KEY_A: (0x33,), pyxel.KEY_D: (0x34,), pyxel.KEY_F: (0x1D,), pyxel.KEY_E: (0x39,), pyxel.MOUSE_BUTTON_LEFT: (0x1D,)}
WORDS = {getattr(pyxel, "KEY_" + c) for c in "YUIOPHJKLNM"}  # a letter of the right hand begins a word, and for two seconds letters are only letters


class App:
    def __init__(self):
        pyxel.init(640, 400, title="pyxel-dos", fps=60, quit_key=pyxel.KEY_NONE)
        self.keys = set(); self.moves = set(); self.word = 0; self.held = set(); self.last = None; self.wait = 30; self.changed = -1; pyxel.run(self.update, self.draw)

    def update(self):
        if not PC.ready:
            if PC.status == "loaded": PC.start()
            return
        keys = {k for k in {**KEYS, **GAME} if pyxel.btn(k)}; new = keys - self.keys; self.keys = keys
        self.word = 120 if new & WORDS else max(0, self.word - 1)
        if not self.word: self.moves |= new & GAME.keys()
        self.moves = self.moves & keys if PC.game else set()
        now = {KEYS[k] for k in keys if k in KEYS} | {GAME[k] for k in self.moves}
        for c in now - self.held: self.send(c, 0); self.last = c; self.wait = 31
        for c in self.held - now: self.send(c, 0x80)
        self.held = now; self.wait = 30 if self.last not in now else self.wait - 1
        if self.last in now and not self.wait: self.wait = 3; self.send(self.last, 0)                   # a key that is held repeats

    def send(self, codes, up):
        for c in codes[:-1]: PC.key(c)
        PC.key(codes[-1] | up)

    def draw(self):
        if not PC.ready: pyxel.cls(0); pyxel.text(8, 8, "NOT LOADED" if PC.status == "error" else "LOADING...", 7); return
        if PC.changed != self.changed: self.changed = PC.changed; pyxel.colors[:] = PC.colours.to_py().tolist()
        PC.view.assign_to(pyxel.screen.data_ptr())


App()
