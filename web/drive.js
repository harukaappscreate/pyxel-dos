// Makes the second hard disk (drive D:) of the PC out of dropped files: reads a ZIP and writes a FAT16 disk.
// Copyright (c) 2026 haruka_apps. MIT License.
(function () {
  "use strict";
  const SECTOR = 512, HEADS = 16, TRACK = 63, FIRST = 63, FREE = 4 << 20; // FREE: place for what programs write

  // The files of a ZIP: [{ path, data, date }]. An error has a code: "zip" it cannot be read, "old" packed in a way of the first years, "locked" with a password
  async function readZip(buffer) {
    const fail = (code) => { throw Object.assign(new Error(code), { code }); };
    const bytes = new Uint8Array(buffer), v = new DataView(buffer), files = [];
    let end = bytes.length - 22;
    while (end >= 0 && v.getUint32(end, true) !== 0x06054b50) end--;
    if (end < 0) fail("zip");
    let at = v.getUint32(end + 16, true);
    for (let n = v.getUint16(end + 10, true); n > 0; n--) {
      if (at + 46 > bytes.length || v.getUint32(at, true) !== 0x02014b50) fail("zip");
      const flags = v.getUint16(at + 8, true), way = v.getUint16(at + 10, true), packed = v.getUint32(at + 20, true), size = v.getUint32(at + 24, true);
      const name = v.getUint16(at + 28, true), head = v.getUint32(at + 42, true), date = [v.getUint16(at + 12, true), v.getUint16(at + 14, true)];
      const path = Array.from(bytes.subarray(at + 46, at + 46 + name), (c) => String.fromCharCode(c)).join("").replaceAll("\\", "/");
      at += 46 + name + v.getUint16(at + 30, true) + v.getUint16(at + 32, true);
      if (path.endsWith("/")) { files.push({ path, data: null, date }); continue; }
      if (/(^|\/)(__MACOSX\/|\.DS_Store$|\._)/.test(path)) continue;
      if (flags & 1) fail("locked");
      if (head + 30 > bytes.length) fail("zip");
      const from = head + 30 + v.getUint16(head + 26, true) + v.getUint16(head + 28, true), part = bytes.subarray(from, from + packed);
      let data = part;
      if (way === 8) data = new Uint8Array(await new Response(new Blob([part]).stream().pipeThrough(new DecompressionStream("deflate-raw"))).arrayBuffer().catch(() => fail("zip")));
      else if (way !== 0) fail("old");
      if (data.length !== size) fail("zip");
      files.push({ path, data, date });
    }
    return files;
  }

  // Eight letters, a dot and three more, as DOS wants them. "taken" holds the names of the same folder
  function shortName(name, taken) {
    const clean = (s) => s.toUpperCase().replace(/[^A-Z0-9!#$%&'()\-@^_`{}~]/g, "_"), dot = name.lastIndexOf(".");
    const base = clean((dot > 0 ? name.slice(0, dot) : name).replace(/[. ]/g, "")) || "_", ext = clean(dot > 0 ? name.slice(dot + 1) : "").slice(0, 3);
    let short = base.slice(0, 8);
    for (let i = 1; taken.has(short + "." + ext); i++) short = base.slice(0, 7 - String(i).length) + "~" + i;
    taken.add(short + "." + ext);
    return short.padEnd(8) + ext.padEnd(3);
  }

  // files -> the bytes of the disk. "boot" is the first sector of the partition of drive C:, of which only the numbers are changed. null: too much
  function makeDrive(files, boot, limit = 200 << 20) {
    const root = { folders: new Map(), files: [] };
    const parts = files.map((f) => f.path.split("/").filter((p) => p && p !== "." && p !== ".."));
    // One folder around everything is left out
    const strip = parts.length && parts.every((p, i) => p[0] === parts[0][0] && (p.length > 1 || files[i].data === null)) ? 1 : 0;
    files.forEach((f, i) => {
      const path = parts[i].slice(strip), name = f.data ? path.pop() : null;
      let folder = root;
      for (const p of path) { const k = p.toUpperCase(); if (!folder.folders.has(k)) folder.folders.set(k, { name: p, folders: new Map(), files: [], date: f.date }); folder = folder.folders.get(k); }
      if (name) folder.files.push({ name, data: f.data, date: f.date });
    });
    const every = [];
    (function walk(folder) { for (const f of folder.files) every.push(f.data.length); for (const d of folder.folders.values()) { every.push((d.files.length + d.folders.size + 2) * 32); walk(d); } })(root);
    // The largest clusters with which there are still enough of them for FAT16
    let per = 64, clusters, need;
    do {
      need = every.reduce((sum, n) => sum + Math.max(1, Math.ceil(n / (per * SECTOR))), 0);
      clusters = Math.max(4200, need + Math.ceil(FREE / (per * SECTOR)));
      if (clusters > 4200 || per === 1) break;
      per >>= 1;
    } while (true);
    if (clusters > 65000 || clusters * per * SECTOR > limit || root.files.length + root.folders.size > 510) return null;
    const fatSize = Math.ceil((clusters + 2) * 2 / SECTOR), size = 1 + 2 * fatSize + 32 + clusters * per, cylinders = Math.ceil((FIRST + size) / (HEADS * TRACK));
    const disk = new Uint8Array(cylinders * HEADS * TRACK * SECTOR), v = new DataView(disk.buffer), part = FIRST * SECTOR, fat = part + SECTOR, rootAt = fat + 2 * fatSize * SECTOR, data = rootAt + 32 * SECTOR;
    // The table of partitions
    const place = (at, sector) => { const c = Math.floor(sector / (HEADS * TRACK)); disk.set([Math.floor(sector / TRACK) % HEADS, sector % TRACK + 1 | c >> 2 & 0xc0, c & 255], at); };
    disk[0x1be] = 0;
    place(0x1bf, FIRST);
    disk[0x1c2] = size > 65535 ? 6 : 4;
    place(0x1c3, FIRST + size - 1);
    v.setUint32(0x1c6, FIRST, true);
    v.setUint32(0x1ca, size, true);
    v.setUint16(0x1fe, 0xaa55, true);
    // The first sector of the partition
    disk.set(boot, part);
    v.setUint16(part + 11, SECTOR, true); disk[part + 13] = per; v.setUint16(part + 14, 1, true); disk[part + 16] = 2; v.setUint16(part + 17, 512, true);
    v.setUint16(part + 19, size > 65535 ? 0 : size, true); disk[part + 21] = 0xf8; v.setUint16(part + 22, fatSize, true); v.setUint16(part + 24, TRACK, true); v.setUint16(part + 26, HEADS, true);
    v.setUint32(part + 28, FIRST, true); v.setUint32(part + 32, size > 65535 ? size : 0, true); disk[part + 36] = 0x81;
    // Files and folders
    let next = 2;
    const link = (i, to) => { for (let f = 0; f < 2; f++) v.setUint16(fat + f * fatSize * SECTOR + i * 2, to, true); };
    link(0, 0xfff8); link(1, 0xffff);
    const take = (length) => { const n = Math.max(1, Math.ceil(length / (per * SECTOR))), first = next; for (let i = 0; i < n; i++) link(next + i, i < n - 1 ? next + i + 1 : 0xffff); next += n; return first; };
    const where = (cluster) => data + (cluster - 2) * per * SECTOR;
    const entry = (at, name, kind, cluster, length, date) => { for (let i = 0; i < 11; i++) disk[at + i] = name.charCodeAt(i); disk[at + 11] = kind; v.setUint16(at + 22, date?.[0] ?? 0, true); v.setUint16(at + 24, date?.[1] || 0x5d9d, true); v.setUint16(at + 26, cluster, true); v.setUint32(at + 28, length, true); };
    (function write(folder, at, self) {
      const taken = new Set();
      for (const f of folder.files) {
        const c = f.data.length ? take(f.data.length) : 0;
        if (c) disk.set(f.data, where(c));
        entry(at, shortName(f.name, taken), 0x20, c, f.data.length, f.date);
        at += 32;
      }
      for (const d of folder.folders.values()) {
        const c = take((d.files.length + d.folders.size + 2) * 32), to = where(c);
        entry(at, shortName(d.name, taken), 0x10, c, 0, d.date);
        at += 32;
        entry(to, ".".padEnd(11), 0x10, c, 0, d.date);
        entry(to + 32, "..".padEnd(11), 0x10, self, 0, d.date);
        write(d, to + 64, c);
      }
    })(root, rootAt, 0);
    return disk;
  }

  globalThis.pyxelDosDrive = { readZip, makeDrive };
})();
