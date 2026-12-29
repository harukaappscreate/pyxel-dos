// Drive D: in Node: packs a ZIP with two small programs, reads it and makes a disk as the page does, and starts them.      node tests/drive_test.mjs
import assert from "node:assert";
import fs from "node:fs";
import vm from "node:vm";
import zlib from "node:zlib";

const file = (name) => fs.readFileSync(new URL("../web/" + name, import.meta.url));
vm.runInThisContext(file("drive.js").toString());
const { readZip, makeDrive } = globalThis.pyxelDosDrive;

// HELLO.COM writes a line. DOTS.COM changes to 320 x 200 with 16 colours, draws a line with the service of the BIOS and waits for a key
const hello = Buffer.concat([Buffer.from("ba0901b409cd21c390", "hex"), Buffer.from("Hello from drive D\r\n$")]);
const dots = Buffer.from("b80d00cd10b90000ba6400b40cb00abb0000cd104181f94001 75f0 b400cd16 b80300cd10 c3".replaceAll(" ", ""), "hex");
function zip(files) {
  const u16 = (...v) => { const b = Buffer.alloc(v.length * 2); v.forEach((x, i) => b.writeUInt16LE(x, i * 2)); return b; }, u32 = (...v) => { const b = Buffer.alloc(v.length * 4); v.forEach((x, i) => b.writeUInt32LE(x, i * 4)); return b; };
  const parts = [], list = []; let at = 0;
  for (const [name, data, way] of files) {
    const packed = way === 8 ? zlib.deflateRawSync(data) : data, sum = zlib.crc32(data), n = Buffer.from(name);
    const about = Buffer.concat([u16(20, 0, way, 0x6000, 0x5d9e), u32(sum, packed.length, data.length), u16(n.length, 0)]);
    const head = Buffer.concat([u32(0x04034b50), about, n, packed]);
    list.push(Buffer.concat([u32(0x02014b50), u16(20), about, u16(0, 0, 0), u32(0, at), n]));
    parts.push(head); at += head.length;
  }
  const end = Buffer.concat(list);
  return Buffer.concat([...parts, end, u32(0x06054b50), u16(0, 0, files.length, files.length), u32(end.length, at), u16(0)]);
}
const big = Buffer.alloc(300_000, "0123456789abcdef"), packed = zip([["game/hello.com", hello, 8], ["game/dots.com", dots, 0], ["game/data/A long name 1.text", big, 8], ["game/data/A long name 2.text", Buffer.from("x"), 0]]);
const files = await readZip(packed.buffer.slice(packed.byteOffset, packed.byteOffset + packed.length));
assert.deepEqual(files.map((f) => f.data.length), [hello.length, dots.length, big.length, 1]);
await assert.rejects(readZip(new ArrayBuffer(100)), { code: "zip" });

const ex = (await WebAssembly.instantiate(file("emu.wasm"), {})).instance.exports, disk = zlib.gunzipSync(file("disk.img.gz")), drive = makeDrive(files, disk.subarray(63 * 512, 64 * 512));
const memory = () => new Uint8Array(ex.memory.buffer), text = ex.emu_alloc(4000), picture = ex.emu_alloc(800 * 480);
ex.emu_reset();
for (const [bytes, load] of [[disk, ex.emu_load_disk], [drive, ex.emu_load_disk2]]) { const p = ex.emu_alloc(bytes.length); memory().set(bytes, p); load(p, bytes.length); ex.emu_free(p, bytes.length); }
const run = (millions) => { for (let i = 0; i < millions * 10; i++) ex.emu_run_timed(100000, 4000); };
const lines = () => { ex.emu_text(text); const m = memory(); return Array.from({ length: 25 }, (_, r) => Array.from({ length: 80 }, (_, c) => String.fromCharCode(m[text + (r * 80 + c) * 2] || 32)).join("").trimEnd()); };
const KEYS = "\0\x1b1234567890-=\b\tqwertyuiop[]\r\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";
const type = (s) => { for (const c of s) { const k = c === ":" ? 0x27 : KEYS.indexOf(c); if (c === ":") ex.emu_key(0x2a); ex.emu_key(k); run(0.3); ex.emu_key(k | 0x80); if (c === ":") ex.emu_key(0xaa); run(0.3); } run(5); };
run(12);
type("d:\rdir\r");
assert(lines().some((l) => /^HELLO +COM +30 /.test(l)), "the list of the files");
assert(lines().some((l) => /^DATA +<DIR>/.test(l)), "a folder in it");
type("hello\r");
assert(lines().includes("Hello from drive D"), "a program starts");
type("dir data\r");
assert(lines().some((l) => /^ALONGNAM TEX +300000/.test(l)) && lines().some((l) => /^ALONGN~1 TEX +1 /.test(l)), "long names become short ones");
type("copy hello.com new.com\rnew\r");
assert(lines().filter((l) => l === "Hello from drive D").length >= 2, "a program can write to the drive");
type("dots\r");
const size = ex.emu_picture(picture), at = picture + 100 * 320;
assert.equal(size, 320 | 200 << 16, "320 x 200 with 16 colours");
assert.equal(new Set(memory().subarray(at, at + 320)).size, 1, "a line over the whole width");
assert.notEqual(memory()[at], memory()[at - 320], "in another colour than the background");
type(" ");
assert(lines().some((l) => l === "D:\\>"), "back at the prompt");
console.log("ok: ZIP, drive D, programs on it");
