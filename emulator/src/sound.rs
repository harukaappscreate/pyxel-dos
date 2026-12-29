// The sound card: AdLib (YM3812, FM music) and Sound Blaster 2.0 (8-bit samples by DMA), and the PC speaker.
// Written from the documented behaviour of the chips. One mono stream at the rate of the YM3812.
use crate::machine::*;

pub const RATE: u32 = 49716;

#[derive(Clone, Copy, PartialEq, Default)]
enum Stage { #[default] Off, Attack, Decay, Sustain, Release }

#[derive(Clone, Copy, Default)]
struct Op {
    am: bool, vib: bool, hold: bool, ksr: bool, mult: u32, ksl: u8, tl: u32, ar: u32, dr: u32, sl: u32, rr: u32, wave: u8,
    phase: u32, level: i32, stage: Stage, out: i32, last: i32,
}
#[derive(Clone, Copy, Default)]
struct Channel { fnum: u32, block: u32, on: bool, fb: u32, add: bool, op: [Op; 2] }

pub struct Opl {
    ch: [Channel; 9], reg: u8, clock: u32, deep_am: bool, deep_vib: bool, waves: bool, note_sel: bool,
    timer: [u32; 2], timer_on: [bool; 2], timer_reload: [u32; 2], timer_us: [u32; 2], timer_mask: [bool; 2], status: u8,
    log_sin: [u32; 256], exp: [u32; 256],
}

/// For register offsets 0..21: channel and operator
fn slot(o: u8) -> Option<(usize, usize)> {
    let (group, k) = ((o >> 3) as usize, (o & 7) as usize);
    if group > 2 || k > 5 { None } else { Some((group * 3 + k % 3, k / 3)) }
}

impl Opl {
    pub fn new() -> Self {
        let mut log_sin = [0; 256]; let mut exp = [0; 256];
        for i in 0..256 {
            log_sin[i] = (-(((i as f64 + 0.5) * std::f64::consts::PI / 512.0).sin()).log2() * 256.0).round() as u32;
            exp[i] = ((2f64.powf((255 - i) as f64 / 256.0)) * 1024.0).round() as u32;
        }
        let mut o = Opl { ch: Default::default(), reg: 0, clock: 0, deep_am: false, deep_vib: false, waves: false, note_sel: false, timer: [0; 2], timer_on: [false; 2], timer_reload: [0; 2], timer_us: [0; 2], timer_mask: [false; 2], status: 0, log_sin, exp };
        for c in o.ch.iter_mut() { for p in c.op.iter_mut() { p.level = 1023; } }
        o
    }
    pub fn select(&mut self, v: u8) { self.reg = v; }
    pub fn status(&self) -> u8 { self.status | 0x06 }
    pub fn write(&mut self, v: u8) {
        let r = self.reg; let x = v as u32;
        match r {
            0x01 => self.waves = v & 0x20 != 0,
            0x02 | 0x03 => self.timer_reload[(r - 2) as usize] = x,
            0x04 => {
                if v & 0x80 != 0 { self.status = 0; return; }
                for t in 0..2 {
                    self.timer_mask[t] = v & (0x40 >> t) != 0;
                    let on = v >> t & 1 != 0;
                    if on && !self.timer_on[t] { self.timer[t] = self.timer_reload[t]; self.timer_us[t] = 0; }
                    self.timer_on[t] = on;
                }
            }
            0x08 => self.note_sel = v & 0x40 != 0,
            0xBD => { self.deep_am = v & 0x80 != 0; self.deep_vib = v & 0x40 != 0; } // the rhythm mode is not there
            0x20..=0x35 | 0x40..=0x55 | 0x60..=0x75 | 0x80..=0x95 | 0xE0..=0xF5 => if let Some((c, k)) = slot(r & 0x1F) {
                let p = &mut self.ch[c].op[k];
                match r & 0xE0 {
                    0x20 => { p.am = v & 0x80 != 0; p.vib = v & 0x40 != 0; p.hold = v & 0x20 != 0; p.ksr = v & 0x10 != 0; p.mult = [1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 20, 24, 24, 30, 30][(v & 15) as usize]; }
                    0x40 => { p.ksl = v >> 6; p.tl = x & 63; }
                    0x60 => { p.ar = x >> 4; p.dr = x & 15; }
                    0x80 => { p.sl = if x >> 4 == 15 { 31 } else { x >> 4 }; p.rr = x & 15; }
                    _ => p.wave = v & 3,
                }
            },
            0xA0..=0xA8 => { let c = &mut self.ch[(r & 15) as usize]; c.fnum = c.fnum & 0x300 | x; }
            0xB0..=0xB8 => {
                let c = &mut self.ch[(r & 15) as usize]; c.fnum = c.fnum & 0xFF | (x & 3) << 8; c.block = x >> 2 & 7; let on = v & 0x20 != 0;
                if on != c.on {
                    c.on = on;
                    for p in c.op.iter_mut() { if on { p.stage = Stage::Attack; p.phase = 0; } else if p.stage != Stage::Off { p.stage = Stage::Release; } }
                }
            }
            0xC0..=0xC8 => { let c = &mut self.ch[(r & 15) as usize]; c.fb = x >> 1 & 7; c.add = v & 1 != 0; }
            _ => {}
        }
    }
    pub fn tick(&mut self, us: u32) {
        for t in 0..2 {
            if !self.timer_on[t] { continue; }
            let step = if t == 0 { 80 } else { 320 }; self.timer_us[t] += us;
            while self.timer_us[t] >= step {
                self.timer_us[t] -= step; self.timer[t] += 1;
                if self.timer[t] > 255 { self.timer[t] = self.timer_reload[t]; if !self.timer_mask[t] { self.status |= 0x80 | 0x40 >> t; } }
            }
        }
    }
    /// The sine of the chip, made of logarithms: phase 0..1023, attenuation in steps of 0.1875 dB
    fn wave(&self, phase: i32, wave: u8, att: u32) -> i32 {
        let p = (phase & 1023) as usize; let minus = p & 512 != 0;
        let (silent, positive) = match wave { 0 => (false, false), 1 => (minus, true), 2 => (false, true), _ => (p & 256 != 0, true) };
        if silent || att >= 511 { return 0; }
        let q = if p & 256 != 0 { 255 - (p & 255) } else { p & 255 };
        let l = self.log_sin[q] + (att << 3); let v = ((self.exp[(l & 255) as usize] << 1) >> (l >> 8).min(31)) as i32;
        if minus && !positive { -v } else { v }
    }
    /// One sample, about +-4084 for each channel
    pub fn sample(&mut self) -> i32 {
        self.clock = self.clock.wrapping_add(1); let clock = self.clock;
        let t = clock / 64 % 210; let trem = (if t < 105 { t } else { 210 - t }) >> if self.deep_am { 2 } else { 4 };
        let v = clock / 1024 % 8; let mut sum = 0;
        for i in 0..9 {
            let mut c = self.ch[i];
            if c.op[0].stage == Stage::Off && c.op[1].stage == Stage::Off { continue; }
            let key = c.block << 1 | if self.note_sel { c.fnum >> 8 & 1 } else { c.fnum >> 9 & 1 };
            let base = { const R: [i32; 16] = [0, 32, 40, 45, 48, 51, 53, 55, 56, 58, 59, 60, 61, 62, 63, 64]; ((R[(c.fnum >> 6) as usize] << 2) - ((8 - c.block as i32) << 5)).max(0) as u32 };
            for p in c.op.iter_mut() {
                envelope(p, key, clock);
                let mut f = c.fnum as i32;
                if p.vib {
                    let mut d = (c.fnum >> 7 & 7) as i32; if v & 3 == 0 { d = 0; } else if v & 1 != 0 { d >>= 1; }
                    if !self.deep_vib { d >>= 1; }
                    f += if v & 4 != 0 { -d } else { d };
                }
                p.phase = p.phase.wrapping_add((((f as u32) << c.block) >> 1) * p.mult >> 1) & 0x7FFFF;
            }
            let att = |p: &Op| ((p.level >> 1) as u32 + (p.tl << 2) + (base >> [8, 1, 2, 0][p.ksl as usize]) + if p.am { trem } else { 0 }).min(511);
            let w = |p: &Op| if self.waves { p.wave } else { 0 };
            let m = c.op[0]; let back = if c.fb > 0 { (m.out + m.last) >> (9 - c.fb) } else { 0 };
            let a = self.wave((m.phase >> 9) as i32 + back, w(&m), att(&m)); c.op[0].last = m.out; c.op[0].out = a;
            let k = c.op[1]; let b = self.wave((k.phase >> 9) as i32 + if c.add { 0 } else { a }, w(&k), att(&k));
            sum += if c.add { a + b } else { b }; self.ch[i] = c;
        }
        sum
    }
}

/// The envelope (0 to 1023, 0.094 dB each) moves in steps; how often, and by how much, comes from the rate and the counter
fn envelope(p: &mut Op, key: u32, clock: u32) {
    let r = match p.stage { Stage::Off => return, Stage::Attack => p.ar, Stage::Decay => p.dr, Stage::Sustain => if p.hold { 0 } else { p.rr }, Stage::Release => p.rr };
    if p.stage == Stage::Decay && p.level >= (p.sl << 5) as i32 { p.stage = Stage::Sustain; return envelope(p, key, clock); }
    if r == 0 { return; }
    let rate = (r * 4 + if p.ksr { key } else { key >> 2 }).min(63); let (hi, lo) = (rate >> 2, rate & 3);
    let step = if hi < 12 {
        let shift = 11 - hi;
        if clock & ((1 << shift) - 1) != 0 { return; }
        const ROWS: [[u8; 8]; 4] = [[0, 1, 0, 1, 0, 1, 0, 1], [0, 1, 0, 1, 1, 1, 0, 1], [0, 1, 1, 1, 0, 1, 1, 1], [0, 1, 1, 1, 1, 1, 1, 1]];
        ROWS[lo as usize][(clock >> shift & 7) as usize] as i32
    } else {
        const ROWS: [[u8; 4]; 4] = [[0, 0, 0, 0], [0, 0, 0, 1], [0, 1, 0, 1], [0, 1, 1, 1]];
        let more = ROWS[lo as usize][(clock & 3) as usize] as u32; let s = 1i32 << (hi - 12);
        if hi == 15 { 8 } else if more != 0 { s * 2 } else { s }
    };
    if p.stage == Stage::Attack {
        if rate >= 60 { p.level = 0; } else if step > 0 { p.level += (!p.level * step) >> 4; }
        if p.level <= 0 { p.level = 0; p.stage = Stage::Decay; }
    } else {
        p.level += step;
        if p.level >= 1023 { p.level = 1023; if p.stage != Stage::Decay { p.stage = Stage::Off; } }
    }
}

/// The digital half of a Sound Blaster 2.0 at port 220h, IRQ 7, DMA 1
#[derive(Default)]
pub struct Blaster {
    out: std::collections::VecDeque<u8>, command: u8, need: u8, args: Vec<u8>, reset: bool, rate: u32, block: u32, left: u32,
    playing: bool, auto: bool, speaker: bool, level: i32, frac: u32, test: u8,
}

#[derive(Default)]
pub struct Dma { pub base: [u8; 4], pub addr: u16, pub count: u16, pub base_addr: u16, pub base_count: u16, pub high: bool, pub mode: u8, pub mask: bool }

pub struct Sound { pub opl: Opl, pub sb: Blaster, pub dma: Dma, pub out: Vec<i16>, frac: u32, beep: u32, us: u32 }

impl Sound {
    pub fn new() -> Self { Sound { opl: Opl::new(), sb: Blaster { rate: 11025, level: 0, ..Default::default() }, dma: Dma { mask: true, ..Default::default() }, out: Vec::new(), frac: 0, beep: 0, us: 0 } }
}

impl Machine {
    pub fn sound_read(&mut self, port: u16) -> u8 {
        let s = &mut self.sound;
        match port {
            0x388 | 0x228 => { let (t, v) = (s.us, s.opl.status()); s.opl.tick(1); s.us = t; v } // every read takes about a microsecond
            0x02 => { s.dma.high = !s.dma.high; if s.dma.high { s.dma.addr as u8 } else { (s.dma.addr >> 8) as u8 } }
            0x03 => { s.dma.high = !s.dma.high; if s.dma.high { s.dma.count as u8 } else { (s.dma.count >> 8) as u8 } }
            0x22A => s.sb.out.pop_front().unwrap_or(0xFF),
            0x22C => 0x7F,
            0x22E => { let v = if s.sb.out.is_empty() { 0x7F } else { 0xFF }; self.lower_irq(7); v }
            _ => 0xFF,
        }
    }
    pub fn sound_write(&mut self, port: u16, v: u8) {
        let s = &mut self.sound;
        match port {
            0x388 | 0x228 => s.opl.select(v),
            0x389 | 0x229 => s.opl.write(v),
            0x02 | 0x03 => {
                let d = &mut s.dma; let (b, c) = if port == 2 { (&mut d.base_addr, &mut d.addr) } else { (&mut d.base_count, &mut d.count) };
                *b = if d.high { *b & 0xFF | (v as u16) << 8 } else { *b & 0xFF00 | v as u16 }; *c = *b; d.high = !d.high;
            }
            0x0A => if v & 3 == 1 { s.dma.mask = v & 4 != 0; },
            0x0B => if v & 3 == 1 { s.dma.mode = v; },
            0x0C => s.dma.high = false,
            0x0D => { s.dma.high = false; s.dma.mask = true; }
            0x226 => {
                if v & 1 != 0 { s.sb.reset = true; }
                else if s.sb.reset { let rate = s.sb.rate; s.sb = Blaster { rate, ..Default::default() }; s.sb.out.push_back(0xAA); }
            }
            0x22C => self.blaster(v),
            _ => {}
        }
    }
    fn blaster(&mut self, v: u8) {
        let s = &mut self.sound.sb;
        if s.need == 0 {
            s.command = v; s.args.clear();
            s.need = match v { 0x10 | 0x40 | 0xE0 | 0xE4 => 1, 0x14 | 0x16 | 0x17 | 0x48 | 0x80 | 0x91 => 2, _ => 0 };
            if s.need > 0 { return; }
        } else { s.args.push(v); s.need -= 1; if s.need > 0 { return; } }
        let word = if s.args.len() == 2 { s.args[0] as u32 | (s.args[1] as u32) << 8 } else { 0 };
        match s.command {
            0x10 => s.level = (s.args[0] as i32 - 128) * 80,
            0x40 => s.rate = 1_000_000 / (256 - s.args[0] as u32),
            0x48 => s.block = word,
            0x14 | 0x91 => { s.left = word + 1; s.playing = true; s.auto = false; }
            0x1C | 0x90 => { s.left = s.block + 1; s.playing = true; s.auto = true; }
            0xD0 => s.playing = false,
            0xD4 => s.playing = true,
            0xDA => s.auto = false,
            0xD1 => s.speaker = true,
            0xD3 => s.speaker = false,
            0xE0 => { let x = !s.args[0]; s.out.push_back(x); }
            0xE1 => { s.out.push_back(2); s.out.push_back(1); }
            0xE4 => s.test = s.args[0],
            0xE8 => { let x = s.test; s.out.push_back(x); }
            0xF2 => self.raise_irq(7),
            _ => {}
        }
    }
    /// One byte from memory, as the DMA controller brings it
    fn dma_byte(&mut self) -> Option<u8> {
        if self.sound.dma.mask { return None; }
        let at = (self.dma_page[3] as u32) << 16 | self.sound.dma.addr as u32; let v = self.phys_read(at); let d = &mut self.sound.dma;
        d.addr = d.addr.wrapping_add(1); d.count = d.count.wrapping_sub(1);
        if d.count == 0xFFFF { if d.mode & 0x10 != 0 { d.addr = d.base_addr; d.count = d.base_count; } else { d.mask = true; } }
        Some(v)
    }
    /// Sound for so many microseconds, into sound.out
    pub fn sound_tick(&mut self, us: u32) {
        self.sound.opl.tick(us); let total = us as u64 * RATE as u64 + self.sound.frac as u64; self.sound.frac = (total % 1_000_000) as u32;
        for _ in 0..total / 1_000_000 {
            if self.sound.sb.playing {
                self.sound.sb.frac += self.sound.sb.rate;
                while self.sound.sb.frac >= RATE {
                    self.sound.sb.frac -= RATE;
                    if let Some(b) = self.dma_byte() {
                        let s = &mut self.sound.sb; s.level = (b as i32 - 128) * 80; s.left -= 1;
                        if s.left == 0 { if s.auto { s.left = s.block + 1; } else { s.playing = false; } self.raise_irq(7); }
                    }
                    if !self.sound.sb.playing { break; }
                }
            }
            let f = self.speaker_freq; let s = &mut self.sound;
            let beep = if f > 20 && f < 15_000 { s.beep = (s.beep + f) % RATE; if s.beep < RATE / 2 { 2500 } else { -2500 } } else { 0 };
            let x = s.opl.sample() * 5 + if s.sb.speaker { s.sb.level } else { 0 } + beep;
            if s.out.len() < RATE as usize { s.out.push(x.clamp(-32768, 32767) as i16); }
        }
    }
}
