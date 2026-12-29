// Starts the PC of the page in Node: DOS comes up, DOOM is typed, and the game shows its first picture.      node tests/wasm_test.mjs
import assert from "node:assert";
import fs from "node:fs";
import zlib from "node:zlib";

const file = (name) => fs.readFileSync(new URL("../web/" + name, import.meta.url));
const ex = (await WebAssembly.instantiate(file("emu.wasm"), {})).instance.exports, disk = zlib.gunzipSync(file("disk.img.gz"));
const memory = () => new Uint8Array(ex.memory.buffer), p = ex.emu_alloc(disk.length), text = ex.emu_alloc(4000), fb = ex.emu_alloc(64000), snd = ex.emu_alloc(99432);
memory().set(disk, p);
ex.emu_reset();
ex.emu_load_disk(p, disk.length);
ex.emu_free(p, disk.length);
const lines = () => { ex.emu_text(text); const m = memory(); return Array.from({ length: 25 }, (_, r) => Array.from({ length: 80 }, (_, c) => String.fromCharCode(m[text + (r * 80 + c) * 2] || 32)).join("").trimEnd()); };
let done = 0, loudest = 0;
const run = (millions) => { for (let i = 0; i < millions * 10; i++) { done += ex.emu_run_timed(100000, 4000); const n = ex.emu_sound(snd, 49716); for (const v of new Int16Array(ex.memory.buffer, snd, n)) loudest = Math.max(loudest, Math.abs(v)); } };
const t0 = performance.now();
run(12);
assert(lines().some((l) => l === "C:\\>"), "the prompt of DOS");
for (const c of [0x20, 0x18, 0x18, 0x32, 0x1c]) { ex.emu_key(c); run(0.5); ex.emu_key(c | 0x80); run(0.5); }
let waited = 0, mouse = false;
while (ex.emu_video_mode() !== 0x13 && waited++ < 600) { run(0.5); mouse ||= lines().some((l) => l === "Mouse: detected"); }
assert.equal(ex.emu_video_mode(), 0x13, "the game changes to 320 x 200");
run(60);
ex.emu_framebuffer(fb);
const colours = new Set(memory().subarray(fb, fb + 64000));
assert(mouse, "the game finds the mouse");
assert(colours.size > 60, "a picture");
assert(loudest > 300, "sound");
console.log(`ok: ${(done / 1e6).toFixed(0)} million instructions, ${(done / 1000 / (performance.now() - t0)).toFixed(1)} million in a second, ${colours.size} colours, loudest sample ${loudest}`);
