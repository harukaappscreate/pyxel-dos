// Runs the PC (emu.wasm) and hands its picture, colours and keys over to main.py.
// Everything stays in this browser tab: dropped files go onto disks in memory and are not sent anywhere.
// Copyright (c) 2026 haruka_apps. MIT License.
(function () {
  "use strict";
  const WIDTH = 640, HEIGHT = 400, RATE = 49716;
  const state = {
    ready: false, status: "loading", mips: 0, changed: 0, // changed: counts up with every new set of colours
    game: false, graphics: false, mouse: false, // a game played with W A S D runs, a picture instead of letters is on the screen, a program uses the mouse
    view: new Uint8Array(WIDTH * HEIGHT), colours: new Uint32Array(256),
    key() {}, reset() {}, async drop() {},
  };
  window.pyxelDos = state;
  let ex = null, disk = null, first = null, second = null, picture = 0, pal = 0, text = 0, snd = 0; // disk: C:, second: D:
  const memory = () => new Uint8Array(ex.memory.buffer);

  function loadDisk() {
    ex.emu_reset();
    for (const [bytes, load] of [[disk, ex.emu_load_disk], [second, ex.emu_load_disk2]]) {
      if (!bytes) continue;
      const p = ex.emu_alloc(bytes.length);
      memory().set(bytes, p);
      load(p, bytes.length);
      ex.emu_free(p, bytes.length);
    }
  }

  // The game knows by the name of the file which kind of WAD it has. The names for Freedoom go with a WAD of any size, the others with their own
  function nameFor(wad) {
    const v = new DataView(wad.buffer, wad.byteOffset, wad.byteLength), count = v.getUint32(4, true), at = v.getUint32(8, true), lumps = new Set();
    if (at + count * 16 > wad.length) return null;
    for (let i = at; i < at + count * 16; i += 16) lumps.add(String.fromCharCode(...wad.subarray(i + 8, i + 16)).split("\0")[0].toUpperCase());
    if (lumps.has("MAP01")) return { 14604584: "DOOM2", 17420824: "PLUTONIA", 18240172: "PLUTONIA", 18195736: "TNT", 18654796: "TNT" }[wad.length] ?? "FREEDM2";
    if (lumps.has("E4M1")) return wad.length === 12408292 ? "DOOMU" : "FREEDM1";
    return lumps.has("E2M1") ? "DOOM" : lumps.has("E1M1") ? "DOOM1" : null;
  }

  // Puts the bytes of a WAD in the place of FREEDM1.WAD on the FAT16 disk. It has to fit into the clusters that file had.
  // FREEDM1.TCF, a table for see-through colours that is the same for all of them, gets the same new name
  function putWad(disk, wad, name) {
    const v = new DataView(disk.buffer, disk.byteOffset, disk.byteLength), part = v.getUint32(0x1be + 8, true) * 512;
    const sector = v.getUint16(part + 11, true), cluster = v.getUint8(part + 13) * sector, fats = v.getUint8(part + 16);
    const entries = v.getUint16(part + 17, true), fatSize = v.getUint16(part + 22, true) * sector, fat = part + v.getUint16(part + 14, true) * sector;
    const root = fat + fats * fatSize, data = root + entries * 32;
    const find = (what) => { for (let e = root; e < data; e += 32) if (String.fromCharCode(...disk.subarray(e, e + 11)) === what) return e; };
    const entry = find("FREEDM1 WAD"), table = find("FREEDM1 TCF"), chain = [];
    for (let c = v.getUint16(entry + 26, true); c >= 2 && c < 0xfff8; c = v.getUint16(fat + c * 2, true)) chain.push(c);
    const need = Math.ceil(wad.length / cluster);
    if (need > chain.length) return false;
    chain.forEach((c, i) => {
      if (i < need) disk.set(wad.subarray(i * cluster, (i + 1) * cluster), data + (c - 2) * cluster);
      for (let f = 0; f < fats; f++) v.setUint16(fat + f * fatSize + c * 2, i < need - 1 ? chain[i + 1] : i === need - 1 ? 0xffff : 0, true);
    });
    v.setUint32(entry + 28, wad.length, true);
    for (const e of [entry, table]) for (let i = 0; i < 8; i++) disk[e + i] = name.padEnd(8).charCodeAt(i);
    return true;
  }

  // Files from the page. A WAD goes to drive C: in the place of the one of Freedoom, everything else, or what is in a ZIP, onto a drive D:.
  // Returns what to tell: "wadOk", "wadKind", "wadSize", "wait", "zipOk", "zip", "old", "locked", "zipSize"
  state.drop = async (list) => {
    if (!state.ready) return "wait";
    const files = [];
    for (const file of list) {
      const buffer = await file.arrayBuffer(), bytes = new Uint8Array(buffer), kind = String.fromCharCode(...bytes.subarray(0, 4));
      if (list.length === 1 && (kind === "IWAD" || kind === "PWAD")) return dropWad(bytes, kind, file.name);
      if (kind === "PK\x03\x04") {
        try { files.push(...await window.pyxelDosDrive.readZip(buffer)); } catch (e) { return e.code ?? "zip"; }
      } else files.push({ path: file.name, data: bytes, date: [0, 0] });
    }
    if (!files.some((f) => f.data)) return "zip";
    const made = window.pyxelDosDrive.makeDrive(files, first.subarray(63 * 512, 64 * 512));
    if (!made) return "zipSize";
    second = made;
    loadDisk();
    state.status = list[0].name;
    type("D:\rDIR /W\r");
    return "zipOk";
  };
  function dropWad(wad, kind, name) {
    const title = kind === "IWAD" && wad.length > 12 ? nameFor(wad) : null;
    if (!title) return "wadKind";
    const copy = first.slice(); // always from the disk as it came: a small WAD leaves no place for a larger one
    if (!putWad(copy, wad, title)) return "wadSize";
    disk = copy;
    loadDisk();
    state.status = name;
    return "wadOk";
  }

  // Types on the keyboard of the PC, as soon as DOS waits for a command
  const KEYS = "\0\x1b1234567890-=\b\tQWERTYUIOP[]\r\0ASDFGHJKL;'`\0\\ZXCVBNM,./\0*\0 ", pause = (ms) => new Promise((r) => setTimeout(r, ms));
  async function type(words) {
    const prompt = () => { ex.emu_text(text); return /[A-Z]:\\>\s*$/.test(Array.from(memory().subarray(text, text + 4000).filter((_, i) => i % 2 === 0), (c) => String.fromCharCode(c || 32)).join("")); };
    for (const line of words.split(/(?<=\r)/)) {
      for (let i = 0; i < 100 && !prompt(); i++) await pause(100);
      for (const c of line) {
        const code = c === ":" ? 0x27 : KEYS.indexOf(c), keys = c === ":" ? [0x2a, code, code | 0x80, 0xaa] : [code, code | 0x80];
        for (const k of keys) state.key(k);
        await pause(20);
      }
      await pause(200);
    }
  }
  state.type = type;
  state.reset = () => { if (state.ready) loadDisk(); };
  let escape = -1e9; // when Esc was last sent
  state.key = (code) => { if (ex) ex.emu_key(code & 0xff); if (code === 1) escape = performance.now(); };

  // A click on the picture takes the mouse, if a program uses it, and Esc gives it back. Some browsers keep that Esc for themselves, so it is sent from here
  const STEPS = 2.6; // steps of the mouse of the PC for one dot on the page: about 0.11 degrees in the game
  let rest = [0, 0, 0, 0];
  const locked = () => Boolean(document.pointerLockElement);
  window.addEventListener("click", (e) => {
    if (state.mouse && e.target instanceof HTMLCanvasElement && e.pointerType !== "touch" && !locked()) e.target.requestPointerLock?.()?.catch?.(() => {});
  }, true);
  document.addEventListener("mousemove", (e) => {
    if (!state.mouse || !locked()) return;
    const box = document.pointerLockElement.getBoundingClientRect(), x = e.movementX, y = e.movementY;
    const move = [x * STEPS, y * STEPS, x / box.width * 10000, y / box.height * 10000].map((v, i) => v + rest[i]), whole = move.map(Math.trunc);
    rest = move.map((v, i) => v - whole[i]);
    ex.emu_mouse(...whole);
  }, true);
  for (const type of ["mousedown", "mouseup"]) document.addEventListener(type, (e) => { if (state.mouse && (type === "mouseup" || e.target instanceof HTMLCanvasElement)) ex.emu_buttons(e.buttons & 3); }, true);
  document.addEventListener("pointerlockchange", () => {
    if (!locked()) setTimeout(() => {
      if (!state.graphics || !document.hasFocus() || performance.now() - escape < 500) return;
      state.key(0x01);
      setTimeout(() => state.key(0x81), 60);
    }, 150);
  });

  // Sound: samples are booked with the browser a little ahead of time, by "cushion" seconds. It grows when pictures come unevenly, so that
  // the sound does not break, and becomes smaller again, so that the sound does not lag behind the picture
  const sound = {
    context: null, next: 0, gaps: 0, on: true, cushion: 0.03,
    open() {
      try { this.context ??= new AudioContext({ sampleRate: RATE }); } catch { return; }
      this.context.resume();
    },
    push(samples) {
      const c = this.context;
      if (!c || c.state !== "running" || !samples.length) return;
      const now = Math.ceil(c.currentTime * RATE), room = Math.ceil(this.cushion * RATE);
      if (this.next < now + 128) { // it came too late: what is long past is not played any more
        this.next = now + 512; this.gaps++;
        this.cushion = Math.min(0.12, this.cushion * 1.4);
        samples = samples.subarray(Math.max(0, samples.length - room));
      } else this.cushion = Math.max(0.03, this.cushion * 0.9995);
      if (this.next - now > room * 2 + samples.length) return; // too far ahead: leave some out
      const b = c.createBuffer(1, samples.length, RATE), d = b.getChannelData(0), s = c.createBufferSource();
      for (let i = 0; i < d.length; i++) d[i] = samples[i] * (0.6 / 32768);
      s.buffer = b;
      s.connect(c.destination);
      s.start(this.next / RATE);
      this.next += samples.length;
    },
  };
  state.sound = sound;
  for (const type of ["click", "touchend", "keydown"]) window.addEventListener(type, () => sound.open(), true);

  const view16 = new Uint16Array(state.view.buffer), across = new Uint16Array(WIDTH);
  function setColours(list) {
    let same = true;
    for (let i = 0; i < 256; i++) if (state.colours[i] !== list(i)) { same = false; state.colours[i] = list(i); }
    if (!same) state.changed++;
  }
  function draw() {
    const now = ex.emu_state(), graphics = Boolean(now & 1);
    if (state.graphics && !graphics && document.pointerLockElement) document.exitPointerLock(); // back at the prompt
    state.graphics = graphics;
    state.game = (now & 3) === 3;
    state.mouse = Boolean(now & 4);
    const size = ex.emu_picture(picture), w = size & 0xffff, h = size >>> 16, m = memory();
    ex.emu_palette(pal);
    setColours((i) => m[pal + i * 3] << 16 | m[pal + i * 3 + 1] << 8 | m[pal + i * 3 + 2]);
    if (w === WIDTH && h === HEIGHT) state.view.set(m.subarray(picture, picture + WIDTH * HEIGHT));
    else if (w === 320 && h === 200) {
      for (let y = 0, i = picture; y < HEIGHT; y += 2) { // every dot twice in both directions
        for (let x = 0, o = y * 320; x < 320; x++) { const c = m[i++]; view16[o + x] = c << 8 | c; }
        view16.copyWithin((y + 1) * 320, y * 320, (y + 1) * 320);
      }
    } else { // other sizes are stretched to fill the screen, as a monitor did
      for (let x = 0; x < WIDTH; x++) across[x] = x * w / WIDTH;
      for (let y = 0, last = -1; y < HEIGHT; y++) {
        const from = Math.floor(y * h / HEIGHT), o = y * WIDTH;
        if (from === last) { state.view.copyWithin(o, o - WIDTH, o); continue; }
        last = from;
        for (let x = 0, i = picture + from * w; x < WIDTH; x++) state.view[o + x] = m[i + across[x]];
      }
    }
  }

  // The clock of the PC follows the clock on the wall. In each picture it gets a part of the time to calculate
  let last = 0, speed = 8000, counted = 0, count = 0; // speed: instructions in a millisecond
  function frame(now) {
    requestAnimationFrame(frame);
    const passed = Math.min(100, now - last || 16), slices = Math.max(2, Math.ceil(passed / 4)), budget = Math.min(passed, 40) * 0.7;
    last = now;
    const begin = performance.now(), each = Math.max(2000, Math.round(speed * budget / slices));
    for (let i = 0; i < slices; i++) ex.emu_run_timed(each, Math.round(passed * 1000 / slices));
    const used = Math.max(0.1, performance.now() - begin);
    speed += (each * slices / used - speed) * 0.1;
    count += each * slices;
    if (now - counted > 1000) { state.mips = count / (now - counted) / 1000; count = 0; counted = now; }
    const n = ex.emu_sound(snd, RATE);
    if (sound.on) sound.push(new Int16Array(ex.memory.buffer, snd, n));
    draw();
  }

  async function init() {
    const get = async (name) => { const r = await fetch("web/" + name); if (!r.ok) throw new Error(name); return r; };
    const [wasm, image] = await Promise.all([get("emu.wasm").then((r) => r.arrayBuffer()),
      get("disk.img.gz").then((r) => new Response(r.body.pipeThrough(new DecompressionStream("gzip"))).arrayBuffer())]);
    ex = (await WebAssembly.instantiate(wasm, {})).instance.exports;
    first = disk = new Uint8Array(image);
    picture = ex.emu_alloc(800 * 480); pal = ex.emu_alloc(768); text = ex.emu_alloc(4000); snd = ex.emu_alloc(RATE * 2);
    state.start = () => { if (state.ready) return; loadDisk(); state.ready = true; state.status = "FREEDM1.WAD"; requestAnimationFrame(frame); };
    state.status = "loaded";
  }
  init().catch((e) => { state.status = "error"; console.error(e); });
})();
