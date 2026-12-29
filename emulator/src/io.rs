// Port I/O: PIC, PIT, keyboard, CMOS, DMA, VGA, ATA, speaker, A20.
use crate::machine::*;

impl Machine {
    pub fn io_read(&mut self, port: u16) -> u8 {
        match port {
            0x20 => if self.pic_m.read_isr { self.pic_m.isr } else { self.pic_m.irr },
            0x21 => self.pic_m.imr,
            0xA0 => if self.pic_s.read_isr { self.pic_s.isr } else { self.pic_s.irr },
            0xA1 => self.pic_s.imr,
            0x40..=0x42 => self.pit_read((port - 0x40) as usize),
            0x43 => 0xFF,
            0x60 => {
                let v = self.kbd_out;
                self.kbd_out_full = false;
                self.lower_irq(1);
                self.kbd_pump();
                v
            }
            0x61 => {
                let mut v = 0u8;
                if self.pit[2].gate { v |= 1; }
                if self.speaker_gate { v |= 2; }
                if self.pit[2].out { v |= 0x20; }
                // refresh toggle bit
                self.refresh = !self.refresh;
                if self.refresh { v |= 0x10; }
                v
            }
            0x64 => {
                let mut v = 0u8;
                if self.kbd_out_full { v |= 1; }
                v |= 0x10; // keyboard unlocked
                v
            }
            0x70 => 0xFF,
            0x71 => self.cmos_read(),
            0x80 => 0xFF,
            0x92 => if self.cpu.a20 { 0x02 } else { 0x00 },
            0x02 | 0x03 | 0x220..=0x22F | 0x388 | 0x389 => self.sound_read(port),
            0x00..=0x0F | 0xC0..=0xDF => 0xFF, // DMA
            0x81..=0x8F => self.dma_page[(port - 0x80) as usize],
            0x3C0 => self.attr_idx,
            0x3C1 => self.attr[(self.attr_idx & 0x1F) as usize],
            0x3C2 => 0xFF,
            0x3C4 => self.seq_idx,
            0x3C5 => self.seq[(self.seq_idx & 0x1F) as usize],
            0x3C6 => self.dac_mask,
            0x3C7 => self.dac_read_idx,
            0x3C8 => self.dac_write_idx,
            0x3C9 => {
                let v = self.dac_pal[self.dac_read_idx as usize][self.dac_sub as usize];
                self.dac_sub += 1;
                if self.dac_sub == 3 { self.dac_sub = 0; self.dac_read_idx = self.dac_read_idx.wrapping_add(1); }
                v
            }
            0x3CC => self.misc_out,
            0x3CE => self.gc_idx,
            0x3CF => self.gc[(self.gc_idx & 0x0F) as usize],
            0x3D4 | 0x3B4 => self.crtc_idx,
            0x3D5 | 0x3B5 => self.crtc[(self.crtc_idx & 0x3F) as usize],
            0x3DA | 0x3BA => {
                self.attr_flip = false;
                self.retrace_counter = self.retrace_counter.wrapping_add(1);
                // Bit 3: the beam goes back to the top, 70 times in a second (60 with 480 lines). Bit 0: no picture at the moment.
                // The clock moves in steps, so that a new picture is shown to a program for some readings at least
                let frame = if self.misc_out & 0xC0 == 0xC0 { 16_667 } else { 14_268 };
                if self.time_us / frame != self.retrace_frame { self.retrace_frame = self.time_us / frame; self.retrace_left = 12; }
                let back = self.retrace_left > 0 || self.time_us % frame < 600;
                self.retrace_left = self.retrace_left.saturating_sub(1);
                if back { 0x09 } else { (self.retrace_counter >> 1 & 1) as u8 }
            }
            0x1F0 => self.ata_read_data(),
            0x1F1 => self.ata.error,
            0x1F2 => self.ata.count as u8,
            0x1F3 => self.ata.sec,
            0x1F4 => self.ata.cyl as u8,
            0x1F5 => (self.ata.cyl >> 8) as u8,
            0x1F6 => 0xA0 | ((self.ata.drive & 1) << 4) | (self.ata.head & 0x0F) | if self.ata.lba_mode { 0x40 } else { 0 },
            0x1F7 => self.ata.status,
            0x3F6 => self.ata.status,
            0x3F2 | 0x3F4 | 0x3F5 | 0x3F7 => 0xFF, // floppy: no controller response beyond status
            0x201 => 0xFF, // game port: no joystick buttons pressed
            0x2F8..=0x2FF | 0x3E8..=0x3EF | 0x2E8..=0x2EF => 0xFF,
            0x3F8 => 0xFF,
            0x3F9 => 0,
            0x3FA => 0x01,
            0x3FB => 0,
            0x3FC => 0,
            0x3FD => 0x60,
            0x3FE => 0,
            _ => 0xFF,
        }
    }
    pub fn io_write(&mut self, port: u16, v: u8) {
        match port {
            0x20 => self.pic_cmd(true, v),
            0x21 => self.pic_data(true, v),
            0xA0 => self.pic_cmd(false, v),
            0xA1 => self.pic_data(false, v),
            0x40..=0x42 => self.pit_write((port - 0x40) as usize, v),
            0x43 => self.pit_control(v),
            0x60 => self.kbd_write_data(v),
            0x61 => {
                self.pit[2].gate = v & 1 != 0;
                self.speaker_gate = v & 2 != 0;
                if v & 0x80 != 0 { self.lower_irq(1); }
            }
            0x64 => self.kbd_write_cmd(v),
            0x70 => { self.cmos_idx = v & 0x7F; }
            0x71 => { let i = self.cmos_idx as usize; if i >= 0x0E { self.cmos[i] = v; } }
            0x92 => { self.cpu.a20 = v & 2 != 0; if v & 1 != 0 { self.reboot_requested = true; } }
            0x02 | 0x03 | 0x0A..=0x0D | 0x220..=0x22F | 0x388 | 0x389 => self.sound_write(port, v),
            0x81..=0x8F => self.dma_page[(port - 0x80) as usize] = v,
            0x3C0 => {
                if !self.attr_flip {
                    self.attr_idx = v;
                } else {
                    self.attr[(self.attr_idx & 0x1F) as usize] = v;
                }
                self.attr_flip = !self.attr_flip;
            }
            0x3C2 => self.misc_out = v,
            0x3C4 => self.seq_idx = v,
            0x3C5 => {
                self.seq[(self.seq_idx & 0x1F) as usize] = v;
                // sequencer memory mode chain-4 bit
                if self.seq_idx == 4 {
                    self.vga_mode13 = v & 0x08 != 0 && self.gc[6] & 1 != 0;
                }
            }
            0x3C6 => self.dac_mask = v,
            0x3C7 => { self.dac_read_idx = v; self.dac_sub = 0; }
            0x3C8 => { self.dac_write_idx = v; self.dac_sub = 0; }
            0x3C9 => {
                self.dac_pal[self.dac_write_idx as usize][self.dac_sub as usize] = v & 0x3F;
                self.dac_sub += 1;
                if self.dac_sub == 3 { self.dac_sub = 0; self.dac_write_idx = self.dac_write_idx.wrapping_add(1); }
            }
            0x3CE => self.gc_idx = v,
            0x3CF => {
                self.gc[(self.gc_idx & 0x0F) as usize] = v;
                if self.gc_idx == 6 { self.vga_text = v & 1 == 0; self.vga_mode13 = v & 1 != 0 && self.seq[4] & 0x08 != 0; }
            }
            0x3D4 | 0x3B4 => self.crtc_idx = v,
            0x3D5 | 0x3B5 => {
                let i = (self.crtc_idx & 0x3F) as usize;
                if i < 8 && self.crtc[0x11] & 0x80 != 0 { if i == 7 { self.crtc[7] = self.crtc[7] & !0x10 | v & 0x10; } } else { self.crtc[i] = v; } // the first eight can be locked
            }
            0x3D9 => if matches!(self.ram[0x449], 4..=6) { self.cga_colours(v); },
            0x1F0 => self.ata_write_data(v),
            0x1F1 => self.ata.features = v,
            0x1F2 => self.ata.count = v as u16,
            0x1F3 => self.ata.sec = v,
            0x1F4 => self.ata.cyl = (self.ata.cyl & 0xFF00) | v as u16,
            0x1F5 => self.ata.cyl = (self.ata.cyl & 0x00FF) | ((v as u16) << 8),
            0x1F6 => {
                self.ata.drive = (v >> 4) & 1;
                self.ata.head = v & 0x0F;
                self.ata.lba_mode = v & 0x40 != 0;
            }
            0x1F7 => self.ata_command(v),
            0x3F6 => {}
            _ => {}
        }
    }
    pub fn io_read16(&mut self, port: u16) -> u16 {
        if port == 0x1F0 {
            let lo = self.ata_read_data() as u16;
            let hi = self.ata_read_data() as u16;
            return lo | (hi << 8);
        }
        let lo = self.io_read(port) as u16;
        let hi = self.io_read(port.wrapping_add(1)) as u16;
        lo | (hi << 8)
    }
    pub fn io_write16(&mut self, port: u16, v: u16) {
        if port == 0x1F0 {
            self.ata_write_data(v as u8);
            self.ata_write_data((v >> 8) as u8);
            return;
        }
        self.io_write(port, v as u8);
        self.io_write(port.wrapping_add(1), (v >> 8) as u8);
    }

    fn pic_cmd(&mut self, master: bool, v: u8) {
        let pic = if master { &mut self.pic_m } else { &mut self.pic_s };
        if v & 0x10 != 0 {
            // ICW1
            pic.init_step = 1;
            pic.icw1 = v;
            pic.imr = 0;
            pic.isr = 0;
            pic.irr = 0;
            pic.auto_eoi = false;
            pic.rotate = 0;
        } else if v & 0x08 != 0 {
            // OCW3
            if v & 0x02 != 0 { pic.read_isr = v & 0x01 != 0; }
            if v & 0x40 != 0 { pic.special_mask = v & 0x20 != 0; }
        } else {
            // OCW2 EOI
            match v >> 5 {
                1 => { // non-specific EOI: clear highest priority in-service
                    for i in 0..8 {
                        let q = (pic.rotate + i) & 7;
                        if pic.isr & (1 << q) != 0 { pic.isr &= !(1 << q); break; }
                    }
                }
                3 => { pic.isr &= !(1 << (v & 7)); } // specific EOI
                5 => { // rotate on non-specific EOI
                    for i in 0..8 {
                        let q = (pic.rotate + i) & 7;
                        if pic.isr & (1 << q) != 0 { pic.isr &= !(1 << q); pic.rotate = (q + 1) & 7; break; }
                    }
                }
                7 => { pic.isr &= !(1 << (v & 7)); pic.rotate = ((v & 7) + 1) & 7; }
                4 => { pic.rotate = ((v & 7) + 1) & 7; }
                _ => {}
            }
        }
    }
    fn pic_data(&mut self, master: bool, v: u8) {
        let pic = if master { &mut self.pic_m } else { &mut self.pic_s };
        match pic.init_step {
            1 => { pic.base = v & 0xF8; pic.init_step = 2; }
            2 => {
                pic.init_step = if pic.icw1 & 1 != 0 { 3 } else { 0 };
            }
            3 => { pic.auto_eoi = v & 2 != 0; pic.init_step = 0; }
            _ => { pic.imr = v; }
        }
    }
    fn pit_control(&mut self, v: u8) {
        let ch = (v >> 6) as usize;
        if ch == 3 { return; } // read-back not implemented in detail
        let access = (v >> 4) & 3;
        if access == 0 {
            let p = &mut self.pit[ch];
            p.latch = p.count;
            p.latched = true;
            p.read_hi = false;
            return;
        }
        let p = &mut self.pit[ch];
        p.access = access;
        p.mode = (v >> 1) & 7;
        if p.mode > 5 { p.mode -= 4; }
        p.bcd = v & 1 != 0;
        p.write_hi = false;
        p.read_hi = false;
        p.out = p.mode != 0;
        p.counting = false;
    }
    fn pit_write(&mut self, ch: usize, v: u8) {
        let p = &mut self.pit[ch];
        match p.access {
            1 => { p.reload = v as u16; }
            2 => { p.reload = (v as u16) << 8; }
            _ => {
                if !p.write_hi {
                    p.reload = (p.reload & 0xFF00) | v as u16;
                    p.write_hi = true;
                    if p.mode == 0 { p.out = false; }
                    return;
                } else {
                    p.reload = (p.reload & 0x00FF) | ((v as u16) << 8);
                    p.write_hi = false;
                }
            }
        }
        p.count = p.reload;
        p.counting = true;
        if p.mode == 0 { p.out = false; }
        if ch == 2 {
            let reload = if p.reload == 0 { 65536u32 } else { p.reload as u32 };
            self.speaker_freq = if self.speaker_gate { 1_193_182 / reload.max(1) } else { 0 };
        }
    }
    fn pit_read(&mut self, ch: usize) -> u8 {
        let p = &mut self.pit[ch];
        let val = if p.latched { p.latch } else { p.count };
        let r = match p.access {
            1 => val as u8,
            2 => (val >> 8) as u8,
            _ => {
                if !p.read_hi { p.read_hi = true; val as u8 }
                else { p.read_hi = false; p.latched = false; (val >> 8) as u8 }
            }
        };
        if p.access != 3 { p.latched = false; }
        r
    }
    fn kbd_write_cmd(&mut self, v: u8) {
        self.kbd_cmd = v;
        match v {
            0xAA => { self.kbd_queue.push_front(0x55); }
            0xAB => { self.kbd_queue.push_front(0x00); }
            0xAD => { self.kbd_enabled = false; }
            0xAE => { self.kbd_enabled = true; }
            0xD0 => { // read output port
                let mut out = 0x01u8; // reset line high
                if self.cpu.a20 { out |= 0x02; }
                self.kbd_queue.push_front(out);
            }
            0xD1 => {} // next data byte is output port
            0xFE => { self.reboot_requested = true; }
            _ => {}
        }
        self.kbd_pump();
    }
    fn kbd_write_data(&mut self, v: u8) {
        match self.kbd_cmd {
            0x60 => { /* controller command byte */ self.kbd_cmd = 0; }
            0xD1 => {
                self.cpu.a20 = v & 0x02 != 0;
                if v & 0x01 == 0 { self.reboot_requested = true; }
                self.kbd_cmd = 0;
            }
            0xD2 => { self.kbd_queue.push_back(v); self.kbd_pump(); self.kbd_cmd = 0; }
            _ => {
                // keyboard command
                match v {
                    0xED | 0xF3 | 0xF0 => { self.kbd_queue.push_back(0xFA); self.kbd_cmd = 0xED; }
                    0xEE => { self.kbd_queue.push_back(0xEE); }
                    0xF2 => { self.kbd_queue.extend([0xFA, 0xAB, 0x83]); }
                    0xF4 => { self.kbd_enabled = true; self.kbd_queue.push_back(0xFA); }
                    0xF5 => { self.kbd_enabled = false; self.kbd_queue.push_back(0xFA); }
                    0xF6 => { self.kbd_queue.push_back(0xFA); }
                    0xFF => { self.kbd_queue.extend([0xFA, 0xAA]); }
                    _ => { self.kbd_queue.push_back(0xFA); }
                }
                self.kbd_pump();
            }
        }
    }
    fn cmos_read(&mut self) -> u8 {
        let idx = self.cmos_idx as usize;
        // RTC time from host-ish elapsed: fixed date 2026-12-29 + elapsed
        let secs = 12 * 3600 + (self.time_ms / 1000);
        let bcd = |n: u64| -> u8 { (((n / 10) % 10) << 4 | (n % 10)) as u8 };
        match idx {
            0x00 => bcd(secs % 60),
            0x02 => bcd((secs / 60) % 60),
            0x04 => bcd((secs / 3600) % 24),
            0x06 => 2, // Tuesday (approx)
            0x07 => bcd(29),
            0x08 => bcd(12),
            0x09 => bcd(26),
            0x0A => 0x26,
            0x0B => 0x02,
            0x0C => 0,
            0x0D => 0x80,
            _ => self.cmos[idx],
        }
    }
    // ---- ATA ----
    fn ata_lba(&self) -> u32 {
        if self.ata.lba_mode {
            ((self.ata.head as u32 & 0x0F) << 24) | ((self.ata.cyl as u32) << 8) | self.ata.sec as u32
        } else {
            // geometry 1024/16/63 max; use 16 heads 63 sectors
            let c = self.ata.cyl as u32;
            let h = self.ata.head as u32 & 0x0F;
            let s = if self.ata.sec == 0 { 1 } else { self.ata.sec as u32 };
            (c * 16 + h) * 63 + (s - 1)
        }
    }
    fn ata_command(&mut self, cmd: u8) {
        self.ata.error = 0;
        match cmd {
            0x20 | 0x21 => { // read sectors
                let lba = self.ata_lba() as usize;
                let count = if self.ata.count == 0 { 256 } else { self.ata.count as usize };
                self.ata.buf.clear();
                for i in 0..count * 512 {
                    let pos = lba * 512 + i;
                    self.ata.buf.push(self.disk.get(pos).copied().unwrap_or(0));
                }
                self.ata.buf_pos = 0;
                self.ata.writing = false;
                self.ata.status = 0x48; // DRDY|DSC|DRQ
                self.raise_irq(14);
            }
            0x30 | 0x31 => { // write sectors
                let count = if self.ata.count == 0 { 256 } else { self.ata.count as usize };
                self.ata.buf = vec![0; count * 512];
                self.ata.buf_pos = 0;
                self.ata.writing = true;
                self.ata.status = 0x48;
            }
            0xEC => { // identify
                self.ata.buf = vec![0; 512];
                let total = (self.disk.len() / 512) as u32;
                let put16 = |buf: &mut Vec<u8>, word: usize, v: u16| {
                    buf[word * 2] = v as u8; buf[word * 2 + 1] = (v >> 8) as u8;
                };
                put16(&mut self.ata.buf, 0, 0x0040);
                let cyls = ((total / (16 * 63)).min(16383)) as u16;
                put16(&mut self.ata.buf, 1, cyls.max(1));
                put16(&mut self.ata.buf, 3, 16);
                put16(&mut self.ata.buf, 6, 63);
                put16(&mut self.ata.buf, 49, 0x0200); // LBA supported
                put16(&mut self.ata.buf, 60, total as u16);
                put16(&mut self.ata.buf, 61, (total >> 16) as u16);
                let model = b"PYXEL-DOS VIRTUAL DISK          ";
                for i in 0..20 {
                    self.ata.buf[54 + i * 2] = model[i * 2 + 1];
                    self.ata.buf[54 + i * 2 + 1] = model[i * 2];
                }
                self.ata.buf_pos = 0;
                self.ata.writing = false;
                self.ata.status = 0x48;
                self.raise_irq(14);
            }
            0x91 => { self.ata.status = 0x40; } // initialize drive parameters
            0x10..=0x1F => { self.ata.status = 0x40; } // recalibrate/seek-ish
            0x70..=0x7F => { self.ata.status = 0x40; } // seek
            0xE7 | 0xEA => { self.ata.status = 0x40; } // flush
            0xEF => { self.ata.status = 0x40; } // set features
            _ => { self.ata.status = 0x41; self.ata.error = 0x04; }
        }
    }
    fn ata_read_data(&mut self) -> u8 {
        if self.ata.buf_pos < self.ata.buf.len() {
            let v = self.ata.buf[self.ata.buf_pos];
            self.ata.buf_pos += 1;
            if self.ata.buf_pos >= self.ata.buf.len() {
                self.ata.status = 0x40;
            }
            v
        } else { 0 }
    }
    fn ata_write_data(&mut self, v: u8) {
        if self.ata.writing && self.ata.buf_pos < self.ata.buf.len() {
            self.ata.buf[self.ata.buf_pos] = v;
            self.ata.buf_pos += 1;
            if self.ata.buf_pos >= self.ata.buf.len() {
                let lba = self.ata_lba() as usize;
                for (i, b) in self.ata.buf.clone().iter().enumerate() {
                    let pos = lba * 512 + i;
                    if pos < self.disk.len() { self.disk[pos] = *b; }
                }
                self.disk_dirty = true;
                self.ata.status = 0x40;
                self.ata.writing = false;
                self.raise_irq(14);
            }
        }
    }
}
