// PC machine: RAM, VGA (text + mode 13h + planar basics), PIC, PIT,
// keyboard controller, RTC/CMOS, DMA stubs, ATA disk (PIO), PC speaker.
use crate::cpu::*;

pub const RAM_SIZE: usize = 16 * 1024 * 1024;

#[derive(Default, Clone)]
pub struct Pic {
    pub irr: u8, pub isr: u8, pub imr: u8,
    pub init_step: u8, pub icw1: u8, pub base: u8, pub auto_eoi: bool,
    pub read_isr: bool, pub special_mask: bool, pub rotate: u8,
}
impl Pic {
    fn pending(&self) -> Option<u8> {
        let p = self.irr & !self.imr;
        if p == 0 { return None; }
        // priority order starting at rotate (0 = IRQ0 highest)
        for i in 0..8 {
            let irq = (self.rotate + i) & 7;
            if p & (1 << irq) != 0 {
                if !self.special_mask {
                    // blocked by in-service of same/higher priority
                    for j in 0..=i {
                        let q = (self.rotate + j) & 7;
                        if self.isr & (1 << q) != 0 { return None; }
                    }
                }
                return Some(irq);
            }
        }
        None
    }
}

#[derive(Default, Clone)]
pub struct PitCh {
    pub mode: u8, pub access: u8, pub reload: u16, pub count: u16,
    pub latch: u16, pub latched: bool, pub read_hi: bool, pub write_hi: bool,
    pub out: bool, pub gate: bool, pub counting: bool, pub bcd: bool,
    pub frac: u32,
}

pub struct Machine {
    pub cpu: Cpu,
    pub ram: Vec<u8>,
    pub rom: Vec<u8>,       // 64KB BIOS at F0000
    pub vga_mem: Vec<u8>,   // 256KB, 4 planes of 64KB
    pub disk: Vec<u8>,      // hard disk image (also used for INT 13h)
    pub floppy: Vec<u8>,
    // VGA registers
    pub vga_mode13: bool,
    pub vga_text: bool,
    pub dac_pal: [[u8; 3]; 256],
    pub dac_write_idx: u8, pub dac_read_idx: u8, pub dac_sub: u8,
    pub dac_mask: u8,
    pub seq: [u8; 32], pub seq_idx: u8,
    pub gc: [u8; 16], pub gc_idx: u8,
    pub crtc: [u8; 64], pub crtc_idx: u8,
    pub attr: [u8; 32], pub attr_idx: u8, pub attr_flip: bool,
    pub misc_out: u8,
    pub vga_latch: [u8; 4],
    pub retrace_counter: u32,
    // devices
    pub pic_m: Pic, pub pic_s: Pic,
    pub pit: [PitCh; 3],
    pub kbd_queue: std::collections::VecDeque<u8>,
    pub kbd_cmd: u8, pub kbd_out_full: bool, pub kbd_out: u8,
    pub kbd_scan_set: u8, pub kbd_enabled: bool, pub kbd_leds: u8,
    pub a20_via_kbd: bool,
    pub cmos: [u8; 128], pub cmos_idx: u8,
    pub dma_page: [u8; 16],
    pub dma_regs: [u8; 32],
    pub speaker_gate: bool,
    pub speaker_freq: u32,
    pub time_ms: u64,
    pub time_us: u64,
    pub pit0_hz_acc: u64,
    pub bios_tick: u32,
    pub ata: Ata,
    pub last_bios_service: u32,
    pub debug_log: Vec<String>,
    pub text_cursor: (u8, u8),
    pub video_page: u8,
    pub key_buffer_head: u16, // BIOS data area managed in RAM directly
    pub shifted_keys: u8,
    pub extended_shift: u8,
    pub mouse: [i32; 2], // how far the mouse has moved since a program last asked, right and down
    pub reboot_requested: bool,
    pub disk_dirty: bool,
    pub user_wad: Option<Vec<u8>>,
    pub sound: crate::sound::Sound,
    pub pit_frac: u64,
    pub code_tag: u32, pub code_base: usize, // the page of memory that instructions come from, see fetch8
    pub tlb: [(u32, u32, u8); 256], // linear page, phys page, flags bit0 writable bit1 user
}

#[derive(Default)]
pub struct Ata {
    pub sector: u32, pub count: u16, pub drive: u8, pub status: u8,
    pub buf: Vec<u8>, pub buf_pos: usize, pub writing: bool,
    pub error: u8, pub features: u8, pub lba_mode: bool,
    pub cyl: u16, pub head: u8, pub sec: u8,
}

impl Default for Machine {
    fn default() -> Self { Self::new() }
}

impl Machine {
    pub fn new() -> Self {
        let mut m = Machine {
            cpu: Cpu::new(),
            ram: vec![0; RAM_SIZE],
            rom: vec![0xFF; 0x10000],
            vga_mem: vec![0; 0x40000],
            disk: Vec::new(), floppy: Vec::new(),
            vga_mode13: false, vga_text: true,
            dac_pal: [[0; 3]; 256], dac_write_idx: 0, dac_read_idx: 0, dac_sub: 0,
            dac_mask: 0xFF, seq: [0; 32], seq_idx: 0, gc: [0; 16], gc_idx: 0,
            crtc: [0; 64], crtc_idx: 0, attr: [0; 32], attr_idx: 0, attr_flip: false,
            misc_out: 0x63, vga_latch: [0; 4], retrace_counter: 0,
            pic_m: Pic { imr: 0xFF, base: 8, ..Default::default() },
            pic_s: Pic { imr: 0xFF, base: 0x70, ..Default::default() },
            pit: [PitCh::default(), PitCh::default(), PitCh::default()],
            kbd_queue: Default::default(), kbd_cmd: 0, kbd_out_full: false, kbd_out: 0,
            kbd_scan_set: 1, kbd_enabled: true, kbd_leds: 0, a20_via_kbd: false,
            cmos: [0; 128], cmos_idx: 0, dma_page: [0; 16], dma_regs: [0; 32],
            speaker_gate: false, speaker_freq: 0, time_ms: 0, time_us: 0, pit0_hz_acc: 0,
            bios_tick: 0, ata: Ata::default(), last_bios_service: 0,
            debug_log: Vec::new(), text_cursor: (0, 0), video_page: 0,
            key_buffer_head: 0, shifted_keys: 0, extended_shift: 0, mouse: [0; 2],
            reboot_requested: false, disk_dirty: false, user_wad: None, sound: crate::sound::Sound::new(), pit_frac: 0, code_tag: 0, code_base: 0, tlb: [(u32::MAX, 0, 0); 256],
        };
        m.pit[0].gate = true; m.pit[1].gate = true; m.pit[2].gate = false;
        m.seq[2] = 0x0F; // map mask all planes
        m.gc[5] = 0; m.gc[6] = 0x0E; // memory map A0000-BFFFF? set by BIOS
        m.init_dac_default();
        m.init_cmos();
        crate::bios::install(&mut m);
        m
    }

    fn init_dac_default(&mut self) {
        // standard VGA 256-color default palette (first 16 + color cube + grays)
        let base16: [[u8;3];16] = [
            [0,0,0],[0,0,42],[0,42,0],[0,42,42],[42,0,0],[42,0,42],[42,21,0],[42,42,42],
            [21,21,21],[21,21,63],[21,63,21],[21,63,63],[63,21,21],[63,21,63],[63,63,21],[63,63,63]];
        for i in 0..16 { self.dac_pal[i] = base16[i]; }
        let levels = [0u8, 21, 42, 63];
        let mut idx = 16;
        for r in 0..4 { for g in 0..4 { for b in 0..4 {
            if idx < 232 { self.dac_pal[idx] = [levels[r], levels[g], levels[b]]; idx += 1; }
        }}}
        // Actually VGA default cube is 6x6x6 starting at 16 in mode 13h BIOS set;
        // DOOM sets its own palette every frame, text mode uses first 16.
        let lv6 = [0u8, 12, 24, 36, 48, 63];
        let mut i = 16;
        for r in 0..6 { for g in 0..6 { for b in 0..6 {
            if i < 232 { self.dac_pal[i] = [lv6[r], lv6[g], lv6[b]]; i += 1; }
        }}}
        for k in 0..24 { let v = 3 + (k as u8) * 2; self.dac_pal[232 + k] = [v, v, v]; }
    }

    fn init_cmos(&mut self) {
        self.cmos[0x0A] = 0x26; self.cmos[0x0B] = 0x02; self.cmos[0x0D] = 0x80;
        self.cmos[0x10] = 0x40; // floppy type 1.44M in high nibble
        self.cmos[0x12] = 0xF0; // hard disk type
        let kb = 640u16; self.cmos[0x15] = kb as u8; self.cmos[0x16] = (kb >> 8) as u8;
        let ext = ((RAM_SIZE - 1024 * 1024) / 1024) as u16;
        self.cmos[0x17] = ext as u8; self.cmos[0x18] = (ext >> 8) as u8;
        self.cmos[0x30] = ext as u8; self.cmos[0x31] = (ext >> 8) as u8;
        self.cmos[0x32] = 0x20; // century BCD 20
        self.cmos[0x14] = 0x02 | 0x40; // equipment: VGA, 1 floppy
    }

    // ---- physical memory ----
    pub fn phys_read(&mut self, addr: u32) -> u8 {
        let a = if self.cpu.a20 { addr } else { addr & !0x10_0000 };
        match a {
            0xA0000..=0xBFFFF => self.vga_read(a),
            0xC0000..=0xEFFFF => 0xFF,
            0xF0000..=0xFFFFF => self.rom[(a - 0xF0000) as usize],
            _ => {
                let i = a as usize;
                if i < self.ram.len() { self.ram[i] } else { 0xFF }
            }
        }
    }
    pub fn phys_write(&mut self, addr: u32, v: u8) {
        let a = if self.cpu.a20 { addr } else { addr & !0x10_0000 };
        match a {
            0xA0000..=0xBFFFF => self.vga_write(a, v),
            0xC0000..=0xFFFFF => {}
            _ => {
                let i = a as usize;
                if i < self.ram.len() { self.ram[i] = v; }
            }
        }
    }
    #[inline(always)]
    pub fn phys_read_n(&mut self, addr: u32, n: usize) -> u32 {
        let a = if self.cpu.a20 { addr } else { addr & !0x10_0000 };
        if a < 0xA0000 || (a >= 0x100000 && a < RAM_SIZE as u32 - 4) {
            // SAFETY: a + 4 <= RAM_SIZE, the length of ram
            unsafe {
                let p = self.ram.as_ptr().add(a as usize);
                return match n { 1 => *p as u32, 2 => u16::from_le((p as *const u16).read_unaligned()) as u32, _ => u32::from_le((p as *const u32).read_unaligned()) };
            }
        }
        self.phys_read_slow(addr, n)
    }
    fn phys_read_slow(&mut self, addr: u32, n: usize) -> u32 {
        let a = if self.cpu.a20 { addr } else { addr & !0x10_0000 };
        if a < 0xA0000 || a >= 0x100000 {
            let i = a as usize;
            if i + n <= self.ram.len() && a.wrapping_add(n as u32) >= a {
                let mut buf = [0u8; 4];
                buf[..n].copy_from_slice(&self.ram[i..i + n]);
                return u32::from_le_bytes(buf);
            }
        }
        let mut v = 0u32;
        for i in 0..n { v |= (self.phys_read(addr.wrapping_add(i as u32)) as u32) << (8 * i); }
        v
    }
    #[inline(always)]
    pub fn phys_write_n(&mut self, addr: u32, v: u32, n: usize) {
        let a = if self.cpu.a20 { addr } else { addr & !0x10_0000 };
        let p = if a < 0xA0000 || (a >= 0x100000 && a < RAM_SIZE as u32 - 4) { unsafe { self.ram.as_mut_ptr().add(a as usize) } } // SAFETY: a + 4 <= RAM_SIZE
        else if self.vga_mode13 && a >= 0xA0000 && a < 0xAFFFC { unsafe { self.vga_mem.as_mut_ptr().add((a - 0xA0000) as usize) } } // SAFETY: below 64 KB of 256
        else { return self.phys_write_slow(addr, v, n); };
        unsafe { match n { 1 => *p = v as u8, 2 => (p as *mut u16).write_unaligned((v as u16).to_le()), _ => (p as *mut u32).write_unaligned(v.to_le()) } }
    }
    fn phys_write_slow(&mut self, addr: u32, v: u32, n: usize) {
        let a = if self.cpu.a20 { addr } else { addr & !0x10_0000 };
        if a < 0xA0000 || a >= 0x100000 {
            let i = a as usize;
            if i + n <= self.ram.len() && a.wrapping_add(n as u32) >= a {
                self.ram[i..i + n].copy_from_slice(&v.to_le_bytes()[..n]);
                return;
            }
        }
        for i in 0..n { self.phys_write(addr.wrapping_add(i as u32), (v >> (8 * i)) as u8); }
    }
    pub fn flush_tlb(&mut self) { self.code_tag = 0; self.tlb = [(u32::MAX, 0, 0); 256]; }
    // direct RAM access bypassing devices (for BIOS / loaders); addr < RAM
    pub fn ram_read(&self, addr: u32) -> u8 { self.ram.get(addr as usize).copied().unwrap_or(0xFF) }
    pub fn ram_write(&mut self, addr: u32, v: u8) {
        if (addr as usize) < self.ram.len() { self.ram[addr as usize] = v; }
    }

    fn vga_read(&mut self, a: u32) -> u8 {
        if self.vga_mode13 {
            // chain-4: linear 320x200 at A0000
            let off = (a - 0xA0000) as usize;
            if off < 0x10000 { return self.vga_mem[off]; }
            return 0xFF;
        }
        if a >= 0xB8000 {
            // text memory stored in plane 0/1 interleaved as bytes
            let off = (a - 0xB8000) as usize;
            if off < 0x8000 { return self.vga_mem[0x20000 + off]; }
            return 0xFF;
        }
        // planar read (mode 12h etc.): read map select gc[4]
        let plane = (self.gc[4] & 3) as usize;
        let off = (a - 0xA0000) as usize & 0xFFFF;
        for p in 0..4 { self.vga_latch[p] = self.vga_mem[p * 0x10000 + off]; }
        self.vga_mem[plane * 0x10000 + off]
    }
    fn vga_write(&mut self, a: u32, v: u8) {
        if self.vga_mode13 {
            let off = (a - 0xA0000) as usize;
            if off < 0x10000 { self.vga_mem[off] = v; }
            return;
        }
        if a >= 0xB8000 {
            let off = (a - 0xB8000) as usize;
            if off < 0x8000 { self.vga_mem[0x20000 + off] = v; }
            return;
        }
        let off = (a - 0xA0000) as usize & 0xFFFF;
        for p in 0..4 { self.vga_latch[p] = self.vga_mem[p * 0x10000 + off]; }
        let map_mask = self.seq[2] & 0x0F;
        let write_mode = self.gc[5] & 3;
        let bit_mask = self.gc[8];
        let set_reset = self.gc[0];
        let enable_sr = self.gc[1];
        for p in 0..4 {
            if map_mask & (1 << p) == 0 { continue; }
            let mut val = match write_mode {
                0 => {
                    let mut x = v;
                    if enable_sr & (1 << p) != 0 {
                        x = if set_reset & (1 << p) != 0 { 0xFF } else { 0x00 };
                    }
                    x
                }
                1 => self.vga_latch[p],
                2 => if v & (1 << p) != 0 { 0xFF } else { 0x00 },
                _ => {
                    let x = if set_reset & (1 << p) != 0 { 0xFF } else { 0x00 };
                    x
                }
            };
            if write_mode != 1 {
                let rot = self.gc[3] & 7;
                if write_mode == 0 && rot != 0 { val = val.rotate_right(rot as u32); }
                let bm = if write_mode == 3 { bit_mask & v } else { bit_mask };
                val = (val & bm) | (self.vga_latch[p] & !bm);
            }
            self.vga_mem[p * 0x10000 + off] = val;
        }
    }

    pub fn raise_irq(&mut self, irq: u8) {
        if irq < 8 { self.pic_m.irr |= 1 << irq; }
        else { self.pic_s.irr |= 1 << (irq - 8); self.pic_m.irr |= 1 << 2; }
    }
    pub fn lower_irq(&mut self, irq: u8) {
        if irq < 8 { self.pic_m.irr &= !(1 << irq); }
        else { self.pic_s.irr &= !(1 << (irq - 8)); }
    }
    /// Returns interrupt vector if PIC has one ready (and acknowledges it).
    pub fn pic_ack(&mut self) -> Option<u8> {
        let irq = self.pic_m.pending()?;
        if irq == 2 {
            if let Some(sirq) = self.pic_s.pending() {
                self.pic_s.irr &= !(1 << sirq);
                if !self.pic_s.auto_eoi { self.pic_s.isr |= 1 << sirq; }
                self.pic_m.irr &= !(1 << 2);
                if !self.pic_m.auto_eoi { self.pic_m.isr |= 1 << 2; }
                return Some(self.pic_s.base.wrapping_add(sirq));
            }
            return None;
        }
        self.pic_m.irr &= !(1 << irq);
        if !self.pic_m.auto_eoi { self.pic_m.isr |= 1 << irq; }
        Some(self.pic_m.base.wrapping_add(irq))
    }
    pub fn pic_has_pending(&mut self) -> bool {
        match self.pic_m.pending() {
            Some(2) => self.pic_s.pending().is_some(),
            Some(_) => true,
            None => false,
        }
    }

    /// Advance timers by elapsed microseconds of guest time.
    pub fn tick(&mut self, micros: u64) {
        self.time_us += micros;
        self.time_ms = self.time_us / 1000;
        // PIT input 1.193182 MHz
        let t = micros * 1_193_182 + self.pit_frac;
        self.pit_frac = t % 1_000_000;
        for ch in 0..3 {
            self.pit_advance(ch, (t / 1_000_000) as u32);
        }
        self.sound_tick(micros as u32);
        // keyboard: move queued scancode to output if free
        self.kbd_pump();
    }
    fn pit_advance(&mut self, ch: usize, mut ticks: u32) {
        let mut irq0 = false;
        let p = &mut self.pit[ch];
        if !p.counting { return; }
        let mode = p.mode;
        if mode == 3 { ticks *= 2; } // the square wave counts down in steps of two, so that both halves together take the whole count
        while ticks > 0 {
            if p.count == 0 {
                p.count = if p.reload == 0 { 0xFFFF } else { p.reload };
                if mode == 0 { p.out = true; p.counting = false; break; }
            }
            let step = ticks.min(p.count as u32);
            p.count -= step as u16;
            ticks -= step;
            if p.count == 0 {
                match mode {
                    0 => { p.out = true; p.counting = false; }
                    2 => { p.out = false; if ch == 0 { irq0 = true; } p.count = if p.reload == 0 { 0xFFFF } else { p.reload }; p.out = true; }
                    3 => {
                        p.out = !p.out;
                        if ch == 0 && p.out { irq0 = true; }
                        p.count = if p.reload == 0 { 0xFFFF } else { p.reload };
                    }
                    4 | 5 => { p.out = false; if ch == 0 { irq0 = true; } p.counting = false; }
                    _ => { p.count = if p.reload == 0 { 0xFFFF } else { p.reload }; }
                }
            }
        }
        if irq0 { self.raise_irq(0); }
        if ch == 2 {
            let reload = if self.pit[2].reload == 0 { 65536u32 } else { self.pit[2].reload as u32 };
            self.speaker_freq = if self.speaker_gate && self.pit[2].gate {
                1_193_182 / reload.max(1)
            } else { 0 };
        }
    }
    pub fn kbd_pump(&mut self) {
        if !self.kbd_out_full && self.kbd_enabled {
            if let Some(b) = self.kbd_queue.pop_front() {
                self.kbd_out = b;
                self.kbd_out_full = true;
                self.raise_irq(1);
            }
        }
    }
    pub fn push_scancode(&mut self, code: u8) {
        self.kbd_queue.push_back(code);
        self.kbd_pump();
    }
}
