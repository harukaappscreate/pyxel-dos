//! The graphics card: memory in four planes, and a picture made from its registers, as a program has set them.
//! Text of 40 or 80 columns, the 4 and 2 colours of the CGA, the 16 colours of the EGA and VGA, 256 colours linear or in planes.
use crate::machine::Machine;

/// Letters and colours of the text screen (32 KB at B8000), behind the 256 KB of the planes. The CGA modes use the same place
pub const TEXT: usize = 0x40000;
pub const FONT16: &[u8; 4096] = include_bytes!("font.bin");

/// Letters of 8 lines, made from those of 16: of each two lines the one with more in it
pub fn font8() -> [u8; 2048] {
    let mut out = [0; 2048];
    for (i, o) in out.iter_mut().enumerate() {
        let (c, y) = (i / 8, i % 8);
        let (a, b) = (FONT16[c * 16 + y * 2], FONT16[c * 16 + y * 2 + 1]);
        *o = if b.count_ones() > a.count_ones() { b } else { a };
    }
    if out[0xB3 * 8] == 0 { out[0xB3 * 8..0xB3 * 8 + 8].fill(0x18); }
    out
}
/// Letters of 14 lines: without the first and the last of the 16
pub fn font14() -> Vec<u8> { (0..256).flat_map(|c| FONT16[c * 16 + 1..c * 16 + 15].to_vec()).collect() }

/// The arrow of the mouse: its dots, and those of them that are white
const ARROW: [(u16, u16); 16] = [(0x8000, 0), (0xC000, 0), (0xE000, 0x4000), (0xF000, 0x6000), (0xF800, 0x7000), (0xFC00, 0x7800), (0xFE00, 0x7C00), (0xFF00, 0x7E00), (0xFF80, 0x7F00), (0xFFC0, 0x7C00), (0xFE00, 0x6C00),
    (0xEF00, 0x4600), (0xCF00, 0x0600), (0x8780, 0x0300), (0x0780, 0x0300), (0x0300, 0)];
struct Mode { misc: u8, seq: [u8; 4], crtc: [u8; 25], gc: [u8; 9], attr: [u8; 21] }
const TEXT_ATTR: [u8; 21] = [0, 1, 2, 3, 4, 5, 0x14, 7, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 0x0C, 0, 0x0F, 8, 0];
const EGA200: [u8; 21] = [0, 1, 2, 3, 4, 5, 6, 7, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 1, 0, 0x0F, 0, 0];
const EGA350: [u8; 21] = [0, 1, 2, 3, 4, 5, 0x14, 7, 0x38, 0x39, 0x3A, 0x3B, 0x3C, 0x3D, 0x3E, 0x3F, 1, 0, 0x0F, 0, 0];

/// The registers of the modes that a BIOS can set
fn table(mode: u8) -> Mode {
    let wide = [0x5F, 0x4F, 0x50, 0x82, 0x54, 0x80, 0xBF, 0x1F, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x9C, 0x8E, 0x8F, 0x28, 0, 0x96, 0xB9, 0xE3, 0xFF];
    let narrow = [0x2D, 0x27, 0x28, 0x90, 0x2B, 0x80, 0xBF, 0x1F, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x9C, 0x8E, 0x8F, 0x14, 0, 0x96, 0xB9, 0xE3, 0xFF];
    let planes = [0, 0, 0, 0, 0, 0, 5, 0x0F, 0xFF];
    let with = |mut c: [u8; 25], list: &[(usize, u8)]| { for &(i, v) in list { c[i] = v; } c };
    match mode {
        0 | 1 => Mode { misc: 0x67, seq: [8, 3, 0, 2], crtc: with(narrow, &[(5, 0xA0), (9, 0x4F), (10, 0x0D), (11, 0x0E), (20, 0x1F), (23, 0xA3)]), gc: [0, 0, 0, 0, 0, 0x10, 0x0E, 0, 0xFF], attr: TEXT_ATTR },
        4 | 5 => Mode { misc: 0x63, seq: [9, 3, 0, 2], crtc: with(narrow, &[(9, 0xC1), (23, 0xA2)]), gc: [0, 0, 0, 0, 0, 0x30, 0x0F, 0, 0xFF],
            attr: [0, 0x13, 0x15, 0x17, 2, 4, 6, 7, 0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 1, 0, 3, 0, 0] },
        6 => Mode { misc: 0x63, seq: [1, 1, 0, 6], crtc: with(wide, &[(9, 0xC1), (23, 0xC2)]), gc: [0, 0, 0, 0, 0, 0, 0x0D, 0, 0xFF],
            attr: [0, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 1, 0, 1, 0, 0] },
        0x0D => Mode { misc: 0x63, seq: [9, 0x0F, 0, 6], crtc: narrow, gc: planes, attr: EGA200 },
        0x0E => Mode { misc: 0x63, seq: [1, 0x0F, 0, 6], crtc: wide, gc: planes, attr: EGA200 },
        0x0F | 0x10 => Mode { misc: 0xA3, seq: [1, 0x0F, 0, 6], crtc: with(wide, &[(9, 0x40), (16, 0x83), (17, 0x85), (18, 0x5D), (20, 0x0F), (21, 0x63), (22, 0xBA)]), gc: planes,
            attr: if mode == 0x10 { EGA350 } else { [0, 8, 0, 0, 0x18, 0x18, 0, 0, 0, 8, 0, 0, 0, 0x18, 0, 0, 0x0B, 0, 5, 0, 0] } },
        0x11 | 0x12 => Mode { misc: 0xE3, seq: [1, 0x0F, 0, 6], crtc: with(wide, &[(6, 0x0B), (7, 0x3E), (9, 0x40), (16, 0xEA), (17, 0x8C), (18, 0xDF), (21, 0xE7), (22, 0x04)]), gc: planes,
            attr: if mode == 0x12 { EGA350 } else { [0, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 0x3F, 1, 0, 0x0F, 0, 0] } },
        0x13 => Mode { misc: 0x63, seq: [1, 0x0F, 0, 0x0E], crtc: with(wide, &[(9, 0x41), (20, 0x40), (23, 0xA3)]), gc: [0, 0, 0, 0, 0, 0x40, 5, 0x0F, 0xFF],
            attr: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 0x41, 0, 0x0F, 0, 0] },
        _ => Mode { misc: 0x67, seq: [0, 3, 0, 2], crtc: with(wide, &[(4, 0x55), (5, 0x81), (9, 0x4F), (10, 0x0D), (11, 0x0E), (20, 0x1F), (23, 0xA3)]), gc: [0, 0, 0, 0, 0, 0x10, 0x0E, 0, 0xFF], attr: TEXT_ATTR },
    }
}

impl Machine {
    /// Sets all registers and colours for a mode of the BIOS
    pub fn vga_set_mode(&mut self, mode: u8, clear: bool) {
        let t = table(mode);
        self.misc_out = t.misc;
        self.seq[0] = 3;
        self.seq[1..5].copy_from_slice(&t.seq);
        self.crtc[..25].copy_from_slice(&t.crtc);
        self.gc[..9].copy_from_slice(&t.gc);
        self.attr[..21].copy_from_slice(&t.attr);
        self.attr_flip = false;
        self.attr_idx = 0x20;
        self.dac_mask = 0xFF;
        self.vga_text = t.gc[6] & 1 == 0;
        self.vga_mode13 = mode == 0x13;
        self.vga_colours(mode);
        if clear {
            self.vga_mem[..TEXT].fill(0);
            if self.vga_text { for p in self.vga_mem[TEXT..].chunks_exact_mut(2) { p.copy_from_slice(&[b' ', 7]); } } else { self.vga_mem[TEXT..].fill(0); }
        }
        if self.vga_text { self.vga_load_font(FONT16, 16, 0, 256); }
    }

    /// Text of 200 or 350 lines, with letters 8 or 14 high, instead of 400
    pub fn vga_text_lines(&mut self, height: u16) {
        if height == 8 { self.crtc[9] = 0xC7; self.vga_load_font(&font8(), 8, 0, 256); } else { self.crtc[9] = 0x4D; self.crtc[0x12] = 0x5D; self.vga_load_font(&font14(), 14, 0, 256); }
    }

    /// The colours that a BIOS puts into the table of 256
    fn vga_colours(&mut self, mode: u8) {
        if mode == 0x13 { self.init_dac_default_pub(); return; }
        let bright = matches!(mode, 4 | 5 | 6 | 0x0D | 0x0E);
        for i in 0..64u8 {
            self.dac_pal[i as usize] = if bright { // four times the same 16 colours, the bright ones from 16 on
                let up = if i & 0x10 != 0 { 21 } else { 0 };
                let c = [i >> 2 & 1, i >> 1 & 1, i & 1].map(|b| b * 42 + up);
                if i & 0x17 == 6 { [42, 21, 0] } else { c }
            } else { // two bits for each of red, green and blue
                let c = |high: u8, low: u8| (i >> high & 1) * 42 + (i >> low & 1) * 21;
                [c(2, 5), c(1, 4), c(0, 3)]
            };
        }
    }

    /// The colours of the CGA with 4 or 2 colours: background, brightness and which of the two sets
    pub fn cga_colours(&mut self, v: u8) {
        let ega = |c: u8| c & 7 | (c & 8) << 1;
        if self.ram[0x449] == 6 { self.attr[1] = ega(v & 15); return; }
        self.attr[0] = ega(v & 15);
        for i in 1..4 { self.attr[i] = i as u8 * 2 + (v >> 5 & 1) | v & 0x10; }
    }

    /// Letters into plane 2, 32 bytes for each
    pub fn vga_load_font(&mut self, font: &[u8], height: usize, first: usize, count: usize) {
        for c in 0..count {
            if first + c > 255 { break; }
            for y in 0..32 { self.vga_mem[0x20000 + (first + c) * 32 + y] = if y < height { font.get(c * height + y).copied().unwrap_or(0) } else { 0 }; }
        }
    }

    pub fn vga_height(&self) -> usize { (self.crtc[0x12] as usize | (self.crtc[7] as usize & 2) << 7 | (self.crtc[7] as usize & 0x40) << 3) + 1 }

    fn vga_map(&self, a: u32) -> Option<usize> {
        let off = a as usize - 0xA0000;
        match self.gc[6] >> 2 & 3 { 0 => Some(off & 0xFFFF), 1 if off < 0x10000 => Some(off), 2 if (0x10000..0x18000).contains(&off) => Some(off - 0x10000), 3 if off >= 0x18000 => Some(off - 0x18000), _ => None }
    }
    pub fn vga_read(&mut self, a: u32) -> u8 {
        if self.vga_mode13 { return if a < 0xB0000 { self.vga_mem[a as usize - 0xA0000] } else { 0xFF }; }
        if a >= 0xB8000 && self.vga_shared() { return self.vga_mem[TEXT + a as usize - 0xB8000]; }
        let Some(off) = self.vga_map(a) else { return 0xFF };
        for p in 0..4 { self.vga_latch[p] = self.vga_mem[p * 0x10000 + off]; }
        if self.gc[5] & 8 != 0 { // which dots have the colour asked for
            let mut same = 0xFF;
            for p in 0..4 { if self.gc[7] >> p & 1 != 0 { same &= if self.gc[2] >> p & 1 != 0 { self.vga_latch[p] } else { !self.vga_latch[p] }; } }
            return same;
        }
        self.vga_latch[(self.gc[4] & 3) as usize]
    }
    /// At B8000 there are letters or the picture of a CGA, not planes
    fn vga_shared(&self) -> bool { self.gc[6] & 0x0C == 0x0C && self.seq[4] & 4 == 0 || self.ram[0x449] == 6 && self.gc[6] & 0x0C == 0x0C }
    pub fn vga_write(&mut self, a: u32, v: u8) {
        if self.vga_mode13 { if a < 0xB0000 { self.vga_mem[a as usize - 0xA0000] = v; } return; }
        if a >= 0xB8000 && self.vga_shared() { self.vga_mem[TEXT + a as usize - 0xB8000] = v; return; }
        let Some(off) = self.vga_map(a) else { return };
        let (mask, mode, bits) = (self.seq[2] & 15, self.gc[5] & 3, self.gc[8]);
        let turned = v.rotate_right(self.gc[3] as u32 & 7);
        for p in 0..4 {
            if mask >> p & 1 == 0 { continue; }
            let set = |on: u8| if on >> p & 1 != 0 { 0xFF } else { 0 };
            let (old, at) = (self.vga_latch[p], p * 0x10000 + off);
            let (new, bits) = match mode {
                0 => (if self.gc[1] >> p & 1 != 0 { set(self.gc[0]) } else { turned }, bits),
                1 => { self.vga_mem[at] = old; continue; }
                2 => (set(v), bits),
                _ => (set(self.gc[0]), bits & turned),
            };
            let new = match self.gc[3] >> 3 & 3 { 0 => new, 1 => new & old, 2 => new | old, _ => new ^ old };
            self.vga_mem[at] = new & bits | old & !bits;
        }
    }

    /// The mouse counts 640 x 200 in most modes, a line of letters being 8 high, and all lines where there are more
    pub fn mouse_height(&self) -> i32 { if self.gc[6] & 1 == 0 { (self.ram[0x484] as i32 + 1) * 8 } else { match self.vga_height() { 480 => 480, 350 => 350, _ => 200 } } }

    /// Draws what is on the screen, one byte for each dot, and gives its width and height
    pub fn vga_picture(&self, out: &mut [u8]) -> (usize, usize) {
        let (w, h) = self.vga_screen(out);
        if self.mouse.asked && self.mouse.shown == 0 {
            let (x, y) = ((self.mouse.x as usize * w / 640).min(w - 1), (self.mouse.y as usize * h / self.mouse_height().max(1) as usize).min(h - 1));
            if self.gc[6] & 1 == 0 { // the letter under it turns over
                let tall = (self.crtc[9] as usize & 31) + 1;
                let (x, y) = (x & !7, y / tall * tall);
                let (a, b) = (self.attr[7] & 63, self.attr[0] & 63);
                for i in y..(y + tall).min(h) { for o in &mut out[i * w + x..i * w + x + 8] { *o = if *o == a { b } else { a }; } }
            } else { // an arrow
                let deep = self.gc[5] & 0x40 != 0;
                let (white, black) = if deep { (self.nearest(63), self.nearest(0)) } else { (self.attr[15 & if self.ram[0x449] == 6 { 1 } else if self.ram[0x449] < 6 { 3 } else { 15 }] & 63, self.attr[0] & 63) };
                for (i, (all, inside)) in ARROW.iter().enumerate() {
                    if y + i >= h { break; }
                    for b in 0..12 { if x + b < w && all >> (15 - b) & 1 != 0 { out[(y + i) * w + x + b] = if inside >> (15 - b) & 1 != 0 { white } else { black }; } }
                }
            }
        }
        (w, h)
    }
    fn nearest(&self, v: i32) -> u8 { (0..256).min_by_key(|&i| self.dac_pal[i].iter().map(|&c| (c as i32 - v).pow(2)).sum::<i32>()).unwrap_or(0) as u8 }

    fn vga_screen(&self, out: &mut [u8]) -> (usize, usize) {
        let (crtc, text) = (&self.crtc, self.gc[6] & 1 == 0);
        let lines = self.vga_height();
        let start = (crtc[0x0C] as usize) << 8 | crtc[0x0D] as usize;
        let split = crtc[0x18] as usize | (crtc[7] as usize & 0x10) << 4 | (crtc[9] as usize & 0x40) << 3;
        let double = if crtc[9] & 0x80 != 0 { 2 } else { 1 };
        let pitch = crtc[0x13] as usize * 2;
        let cells = crtc[1] as usize + 1;
        // colour of 16 -> place in the table of 256
        let ink: [u8; 16] = std::array::from_fn(|i| {
            let c = self.attr[i & self.attr[0x12] as usize & 15] & 0x3F;
            (if self.attr[0x10] & 0x80 != 0 { c & 15 | (self.attr[0x14] & 3) << 4 } else { c }) | (self.attr[0x14] & 0x0C) << 4
        });
        if text {
            let ink: [u8; 16] = std::array::from_fn(|i| self.attr[i] & 0x3F);
            let tall = (crtc[9] as usize & 31) + 1;
            let (w, h) = (cells.min(100) * 8, (lines / double).min(480));
            let cursor = (crtc[0x0E] as usize) << 8 | crtc[0x0F] as usize;
            let (from, to) = (crtc[0x0A] as usize & 31, crtc[0x0B] as usize & 31);
            let on = crtc[0x0A] & 0x20 == 0 && self.time_us / 266_000 % 2 == 0;
            let off = self.time_us / 533_000 % 2 == 1;
            for y in 0..h {
                let (row, line) = (y / tall, y % tall);
                for x in 0..w / 8 {
                    let at = start + row * pitch + x;
                    let (c, a) = (self.vga_mem[TEXT + (at * 2 & 0x7FFF)] as usize, self.vga_mem[TEXT + (at * 2 & 0x7FFF) + 1]);
                    let mut bits = self.vga_mem[0x20000 + c * 32 + line];
                    let mut paper = a >> 4;
                    if self.attr[0x10] & 8 != 0 { if paper & 8 != 0 && off { bits = 0; } paper &= 7; }
                    if on && at == cursor && line >= from && line <= to { bits = 0xFF; }
                    let (front, back, o) = (ink[a as usize & 15], ink[paper as usize], y * w + x * 8);
                    for b in 0..8 { out[o + b] = if bits >> (7 - b) & 1 != 0 { front } else { back }; }
                }
            }
            return (w, h);
        }
        let mode = self.ram[0x449];
        let repeat = ((crtc[9] as usize & 31) + 1) * double;
        if matches!(mode, 4 | 5 | 6) && self.gc[6] & 0x0C == 0x0C { // even lines, then odd lines
            let w = if mode == 6 { 640 } else { 320 };
            for y in 0..200 { for x in 0..w {
                let at = TEXT + (start * 2 + (y & 1) * 0x2000 + (y >> 1) * 80 & 0x3FFF);
                let i = if mode == 6 { self.vga_mem[at + x / 8] >> (7 - x % 8) & 1 } else { self.vga_mem[at + x / 4] >> (6 - x % 4 * 2) & 3 };
                out[y * w + x] = ink[i as usize];
            } }
            return (w, 200);
        }
        let h = (lines / repeat).clamp(1, 480);
        let deep = self.gc[5] & 0x40 != 0;
        let w = if deep { (cells * 4).min(400) } else { (cells * 8).min(800) };
        let pan = self.attr[0x13] as usize & 7;
        let chain = self.vga_mode13 || deep && self.seq[4] & 8 != 0;
        for y in 0..h {
            let (row, first, pan) = if y * repeat > split { (y - split / repeat - 1, 0, if self.attr[0x10] & 0x20 != 0 { 0 } else { pan }) } else { (y, start, pan) };
            let line = &mut out[y * w..(y + 1) * w];
            if chain {
                let at = first * 4 + row * pitch * 4 + pan / 2;
                for (x, o) in line.iter_mut().enumerate() { *o = self.vga_mem[at + x & 0xFFFF]; }
            } else if deep {
                let at = first + row * pitch;
                for (x, o) in line.iter_mut().enumerate() { let x = x + pan / 2; *o = self.vga_mem[(x & 3) << 16 | at + x / 4 & 0xFFFF]; }
            } else {
                let at = first + row * pitch;
                for (x, o) in line.iter_mut().enumerate() {
                    let x = x + pan;
                    let (i, b) = (at + x / 8 & 0xFFFF, 7 - x % 8);
                    *o = ink[(self.vga_mem[i] >> b & 1 | (self.vga_mem[0x10000 + i] >> b & 1) << 1 | (self.vga_mem[0x20000 + i] >> b & 1) << 2 | (self.vga_mem[0x30000 + i] >> b & 1) << 3) as usize];
                }
            }
        }
        (w, h)
    }

    /// One dot, for the services of the BIOS. Bit 7 of the colour turns over what is there
    pub fn vga_dot(&mut self, page: usize, x: usize, y: usize, c: u8) {
        let mode = self.ram[0x449];
        match mode {
            4..=6 => {
                let (each, wide) = if mode == 6 { (1, 640) } else { (2, 320) };
                if x >= wide || y >= 200 { return; }
                let (at, b) = (TEXT + (y & 1) * 0x2000 + (y >> 1) * 80 + x * each / 8, 8 - each - x * each % 8);
                let m = ((1u8 << each) - 1) << b; let v = c << b & m;
                self.vga_mem[at] = if c & 0x80 != 0 { self.vga_mem[at] ^ v } else { self.vga_mem[at] & !m | v };
            }
            0x0D..=0x12 => {
                let pitch = self.crtc[0x13] as usize * 2;
                if x >= pitch * 8 { return; }
                let (at, b) = (page * self.vga_page() + y * pitch + x / 8 & 0xFFFF, 0x80u8 >> (x % 8));
                for p in 0..4 { let i = p << 16 | at; let on = c >> p & 1 != 0; self.vga_mem[i] = if c & 0x80 != 0 { self.vga_mem[i] ^ if on { b } else { 0 } } else if on { self.vga_mem[i] | b } else { self.vga_mem[i] & !b }; }
            }
            0x13 => if x < 320 && y < 200 { self.vga_mem[y * 320 + x] = c; },
            _ => {}
        }
    }
    pub fn vga_dot_read(&self, page: usize, x: usize, y: usize) -> u8 {
        match self.ram[0x449] {
            6 => self.vga_mem[TEXT + ((y & 1) * 0x2000 + (y >> 1) * 80 + x / 8 & 0x3FFF)] >> (7 - x % 8) & 1,
            4 | 5 => self.vga_mem[TEXT + ((y & 1) * 0x2000 + (y >> 1) * 80 + x / 4 & 0x3FFF)] >> (6 - x % 4 * 2) & 3,
            0x13 => self.vga_mem[y * 320 + x & 0xFFFF],
            _ => { let at = page * self.vga_page() + y * self.crtc[0x13] as usize * 2 + x / 8 & 0xFFFF; (0..4).map(|p| (self.vga_mem[p << 16 | at] >> (7 - x % 8) & 1) << p).sum() }
        }
    }
    /// Bytes from one page to the next, as the BIOS notes them
    pub fn vga_page(&self) -> usize { self.ram[0x44C] as usize | (self.ram[0x44D] as usize) << 8 }
}
