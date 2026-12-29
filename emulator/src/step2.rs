// One instruction step.
use crate::cpu::*;
use crate::exec::Prefix;
use crate::machine::*;
use crate::step::{mask, sign_bit};

impl Machine {
    pub fn step(&mut self) -> Res<()> {
        // hardware interrupts
        if !self.cpu.intr_shadow && self.cpu.flag(F_IF) && self.pic_has_pending() {
            if let Some(vec) = self.pic_ack() {
                return self.interrupt(vec, None, true);
            }
        }
        if self.cpu.halted {
            if self.pic_has_pending() {
                self.cpu.halted = false;
            } else {
                return Ok(());
            }
        }
        let start_eip = self.cpu.eip;
        let start_cs = self.cpu.seg[CS].sel;
        let mut p = Prefix::default();
        let mut opcode: u8;
        loop {
            opcode = self.fetch8()?;
            match opcode {
                0x26 => p.seg = Some(ES),
                0x2E => p.seg = Some(CS),
                0x36 => p.seg = Some(SS),
                0x3E => p.seg = Some(DS),
                0x64 => p.seg = Some(FS),
                0x65 => p.seg = Some(GS),
                0x66 => p.op_size = true,
                0x67 => p.addr_size = true,
                0xF0 => p.lock = true,
                0xF2 => p.rep = 2,
                0xF3 => p.rep = 3,
                _ => break,
            }
        }
        self.cpu.intr_shadow = false;
        self.cpu.cycles += 1;
        let n = self.op_size(&p);
        let r = self.exec_op(opcode, &p, n, start_eip);
        if r.is_err() {
            // restore IP to instruction start for fault restart (CS unchanged
            // unless the instruction itself changed it before faulting)
            if self.cpu.seg[CS].sel == start_cs {
                self.cpu.eip = start_eip;
            }
        }
        r
    }

    fn exec_op(&mut self, op: u8, p: &Prefix, n: usize, _start: u32) -> Res<()> {
        match op {
            // ALU reg/mem forms 00-3F
            0x00..=0x3F if op & 0xC0 == 0 && (op & 7) <= 5 && !matches!(op, 0x06|0x07|0x0E|0x16|0x17|0x1E|0x1F|0x26|0x27|0x2E|0x2F|0x36|0x37|0x3E|0x3F) => {
                let aluop = op >> 3;
                match op & 7 {
                    0 | 1 => {
                        let sz = if op & 1 == 0 { 1 } else { n };
                        let (reg, addr, rm, _) = self.decode_modrm(p)?;
                        let a = self.rm_read(addr, rm, sz)?;
                        let b = self.get_reg(reg as usize, sz);
                        let r = self.alu(aluop, a, b, sz);
                        if aluop != 7 { self.rm_write(addr, rm, sz, r)?; }
                    }
                    2 | 3 => {
                        let sz = if op & 1 == 0 { 1 } else { n };
                        let (reg, addr, rm, _) = self.decode_modrm(p)?;
                        let a = self.get_reg(reg as usize, sz);
                        let b = self.rm_read(addr, rm, sz)?;
                        let r = self.alu(aluop, a, b, sz);
                        if aluop != 7 { self.set_reg(reg as usize, sz, r); }
                    }
                    4 => {
                        let imm = self.fetch8()? as u32;
                        let a = self.cpu.reg8(0) as u32;
                        let r = self.alu(aluop, a, imm, 1);
                        if aluop != 7 { self.cpu.set_reg8(0, r as u8); }
                    }
                    _ => {
                        let imm = self.fetch(n)?;
                        let a = self.get_reg(0, n);
                        let r = self.alu(aluop, a, imm, n);
                        if aluop != 7 { self.set_reg(0, n, r); }
                    }
                }
                Ok(())
            }
            0x06 | 0x0E | 0x16 | 0x1E => { // PUSH seg
                let idx = match op { 0x06 => ES, 0x0E => CS, 0x16 => SS, _ => DS };
                let v = self.cpu.seg[idx].sel as u32;
                if n == 4 { self.push32(v) } else { self.push16(v as u16) }
            }
            0x07 | 0x17 | 0x1F => { // POP seg
                let idx = match op { 0x07 => ES, 0x17 => SS, _ => DS };
                let v = if n == 4 { self.pop32()? as u16 } else { self.pop16()? };
                self.load_seg(idx, v)?;
                if idx == SS { self.cpu.intr_shadow = true; }
                Ok(())
            }
            0x27 => { // DAA
                let old = self.cpu.reg8(0); let mut al = old; let carry = self.cpu.flag(F_CF);
                let half = (old & 0xF) > 9 || self.cpu.flag(F_AF); let more = old > 0x99 || carry;
                let mut cf = more;
                if half { let (r, c) = al.overflowing_add(6); al = r; cf |= c; }
                if more { al = al.wrapping_add(0x60); }
                self.cpu.set_reg8(0, al);
                self.cpu.set_flag(F_AF, half);
                self.cpu.set_flag(F_CF, cf);
                self.set_szp(al as u32, 1);
                Ok(())
            }
            0x2F => { // DAS
                let old = self.cpu.reg8(0); let mut al = old; let carry = self.cpu.flag(F_CF);
                let half = (old & 0xF) > 9 || self.cpu.flag(F_AF); let more = old > 0x99 || carry;
                let mut cf = more;
                if half { let (r, c) = al.overflowing_sub(6); al = r; cf |= c; }
                if more { al = al.wrapping_sub(0x60); }
                self.cpu.set_reg8(0, al);
                self.cpu.set_flag(F_AF, half);
                self.cpu.set_flag(F_CF, cf);
                self.set_szp(al as u32, 1);
                Ok(())
            }
            0x37 => { // AAA
                let half = (self.cpu.reg8(0) & 0xF) > 9 || self.cpu.flag(F_AF); let mut ax = self.cpu.r[0] as u16;
                if half { ax = ax.wrapping_add(0x106); }
                self.set_reg(0, 2, (ax & 0xFF0F) as u32);
                self.cpu.set_flag(F_AF, half);
                self.cpu.set_flag(F_CF, half);
                Ok(())
            }
            0x3F => { // AAS
                let half = (self.cpu.reg8(0) & 0xF) > 9 || self.cpu.flag(F_AF); let mut ax = self.cpu.r[0] as u16;
                if half { ax = ax.wrapping_sub(0x106); }
                self.set_reg(0, 2, (ax & 0xFF0F) as u32);
                self.cpu.set_flag(F_AF, half);
                self.cpu.set_flag(F_CF, half);
                Ok(())
            }
            0x40..=0x47 => { // INC reg
                let i = (op & 7) as usize;
                let v = self.get_reg(i, n);
                let r = self.inc_dec(v, n, true);
                self.set_reg(i, n, r);
                Ok(())
            }
            0x48..=0x4F => { // DEC reg
                let i = (op & 7) as usize;
                let v = self.get_reg(i, n);
                let r = self.inc_dec(v, n, false);
                self.set_reg(i, n, r);
                Ok(())
            }
            0x50..=0x57 => {
                let v = self.get_reg((op & 7) as usize, n);
                if n == 4 { self.push32(v) } else { self.push16(v as u16) }
            }
            0x58..=0x5F => {
                let v = if n == 4 { self.pop32()? } else { self.pop16()? as u32 };
                self.set_reg((op & 7) as usize, n, v);
                Ok(())
            }
            0x60 => { // PUSHA
                let sp = self.cpu.r[4];
                if n == 4 {
                    for i in 0..8 {
                        let v = if i == 4 { sp } else { self.cpu.r[i] };
                        self.push32(v)?;
                    }
                } else {
                    for i in 0..8 {
                        let v = if i == 4 { sp } else { self.cpu.r[i] } as u16;
                        self.push16(v)?;
                    }
                }
                Ok(())
            }
            0x61 => { // POPA
                if n == 4 {
                    for i in (0..8).rev() {
                        let v = self.pop32()?;
                        if i != 4 { self.cpu.r[i] = v; }
                        else if !self.cpu.seg[SS].big { self.cpu.r[4] = self.cpu.r[4] & 0xFFFF | v & 0xFFFF_0000; } // as a 386 does
                    }
                } else {
                    for i in (0..8).rev() {
                        let v = self.pop16()?;
                        if i != 4 { self.set_reg(i, 2, v as u32); }
                    }
                }
                Ok(())
            }
            0x62 => { // BOUND
                let (reg, addr, _, _) = self.decode_modrm(p)?;
                let a = addr.ok_or(Fault::err(13, 0))?;
                let lo = self.mem_read(a, n)? as i32;
                let hi = self.mem_read(a.wrapping_add(n as u32), n)? as i32;
                let v = self.get_reg(reg as usize, n) as i32;
                // sign-extend for 16-bit
                let (lo, hi, v) = if n == 2 {
                    (lo as i16 as i32, hi as i16 as i32, v as i16 as i32)
                } else { (lo, hi, v) };
                if v < lo || v > hi { return Err(Fault::new(5)); }
                Ok(())
            }
            0x63 => { // ARPL
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let a = self.rm_read(addr, rm, 2)?;
                let b = self.get_reg(reg as usize, 2);
                if (a & 3) < (b & 3) {
                    self.cpu.set_flag(F_ZF, true);
                    self.rm_write(addr, rm, 2, (a & !3) | (b & 3))?;
                } else {
                    self.cpu.set_flag(F_ZF, false);
                }
                Ok(())
            }
            0x68 => { let v = self.fetch(n)?; if n == 4 { self.push32(v) } else { self.push16(v as u16) } }
            0x69 => { // IMUL reg, rm, imm
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let imm = self.fetch(n)? as i32;
                let b = self.rm_read(addr, rm, n)? as i32;
                let (imm, b) = if n == 2 { (imm as i16 as i32, b as i16 as i32) } else { (imm, b) };
                let r = imm as i64 * b as i64;
                self.set_reg(reg as usize, n, r as u32);
                let over = r != ((r as i32) as i64) && n == 4 || n == 2 && r != ((r as i16) as i64);
                self.cpu.set_flag(F_CF, over);
                self.cpu.set_flag(F_OF, over);
                self.set_szp(r as u32, n);
                Ok(())
            }
            0x6A => { let v = self.fetch8()? as i8 as i32 as u32; if n == 4 { self.push32(v) } else { self.push16(v as u16) } }
            0x6B => {
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let imm = self.fetch8()? as i8 as i32;
                let b = self.rm_read(addr, rm, n)? as i32;
                let b = if n == 2 { b as i16 as i32 } else { b };
                let r = imm as i64 * b as i64;
                self.set_reg(reg as usize, n, r as u32);
                let over = if n == 4 { r != (r as i32) as i64 } else { r != (r as i16) as i64 };
                self.cpu.set_flag(F_CF, over);
                self.cpu.set_flag(F_OF, over);
                self.set_szp(r as u32, n);
                Ok(())
            }
            0x6C..=0x6F => self.string_io(op, p),
            0x70..=0x7F => {
                let d = self.fetch8()? as i8 as i32;
                if self.cond(op & 0xF) {
                    self.cpu.eip = self.cpu.eip.wrapping_add(d as u32);
                    if !self.cpu.seg[CS].big && !self.cpu.pe() { self.cpu.eip &= 0xFFFF; }
                }
                Ok(())
            }
            0x80 | 0x81 | 0x82 | 0x83 => { // group 1
                let sz = if op == 0x80 || op == 0x82 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let imm = match op {
                    0x81 => self.fetch(n)?,
                    0x83 => self.fetch8()? as i8 as i32 as u32,
                    _ => self.fetch8()? as u32,
                };
                let a = self.rm_read(addr, rm, sz)?;
                let r = self.alu(reg, a, imm & mask(sz), sz);
                if reg != 7 { self.rm_write(addr, rm, sz, r)?; }
                Ok(())
            }
            0x84 | 0x85 => { // TEST
                let sz = if op == 0x84 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let a = self.rm_read(addr, rm, sz)?;
                let b = self.get_reg(reg as usize, sz);
                self.alu(4, a, b, sz);
                Ok(())
            }
            0x86 | 0x87 => { // XCHG
                let sz = if op == 0x86 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let a = self.rm_read(addr, rm, sz)?;
                let b = self.get_reg(reg as usize, sz);
                self.rm_write(addr, rm, sz, b)?;
                self.set_reg(reg as usize, sz, a);
                Ok(())
            }
            0x88..=0x8B => { // MOV
                let sz = if op & 1 == 0 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                if op & 2 == 0 {
                    let v = self.get_reg(reg as usize, sz);
                    self.rm_write(addr, rm, sz, v)?;
                } else {
                    let v = self.rm_read(addr, rm, sz)?;
                    self.set_reg(reg as usize, sz, v);
                }
                Ok(())
            }
            0x8C => { // MOV rm, seg
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let idx = (reg & 7) as usize;
                if idx > 5 { return Err(Fault::err(13, 0)); }
                let v = self.cpu.seg[idx].sel as u32;
                self.rm_write(addr, rm, if addr.is_some() { 2 } else { n }, v)?;
                Ok(())
            }
            0x8D => { // LEA
                let (reg, addr, _, seg) = self.decode_modrm(p)?;
                let a = addr.ok_or(Fault::err(13, 0))?;
                let ea = a.wrapping_sub(self.cpu.seg[seg].base);
                self.set_reg(reg as usize, n, ea);
                Ok(())
            }
            0x8E => { // MOV seg, rm
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let idx = (reg & 7) as usize;
                if idx == CS || idx > 5 { return Err(Fault::err(13, 0)); }
                let v = self.rm_read(addr, rm, 2)? as u16;
                self.load_seg(idx, v)?;
                if idx == SS { self.cpu.intr_shadow = true; }
                Ok(())
            }
            0x8F => { // POP rm
                // An address with ESP in it counts from the place behind what is popped
                let before = self.cpu.r[4];
                let v = self.pop(n)?;
                let done = self.decode_modrm(p).and_then(|(_, addr, rm, _)| self.rm_write(addr, rm, n, v));
                if done.is_err() { self.cpu.r[4] = before; }
                done
            }
            0x90 => Ok(()), // NOP / XCHG eax,eax
            0x91..=0x97 => {
                let i = (op & 7) as usize;
                let a = self.get_reg(0, n);
                let b = self.get_reg(i, n);
                self.set_reg(0, n, b);
                self.set_reg(i, n, a);
                Ok(())
            }
            0x98 => { // CBW/CWDE
                if n == 2 {
                    let al = self.cpu.reg8(0) as i8;
                    self.set_reg(0, 2, al as i16 as u16 as u32);
                } else {
                    let ax = self.get_reg(0, 2) as i16;
                    self.cpu.r[0] = ax as i32 as u32;
                }
                Ok(())
            }
            0x99 => { // CWD/CDQ
                if n == 2 {
                    let ax = self.get_reg(0, 2) as i16;
                    self.set_reg(2, 2, if ax < 0 { 0xFFFF } else { 0 });
                } else {
                    let eax = self.cpu.r[0] as i32;
                    self.cpu.r[2] = if eax < 0 { 0xFFFF_FFFF } else { 0 };
                }
                Ok(())
            }
            0x9A => { // CALL far
                let off = self.fetch(n)?;
                let sel = self.fetch(2)? as u16;
                self.call_far(sel, off, n)
            }
            0x9B => Ok(()), // WAIT
            0x9C => { // PUSHF
                if n == 4 { self.push32(self.cpu.eflags & 0x00FC_FFFF | 0x0002) }
                else { self.push16(self.cpu.eflags as u16) }
            }
            0x9D => { // POPF
                let v = if n == 4 { self.pop32()? } else { self.pop16()? as u32 };
                let keep = self.cpu.eflags & (F_IOPL | F_VM);
                let maskf = if self.cpu.pe() && self.cpu.cpl != 0 {
                    0x0000_0FD5 // no IF/IOPL/VM change
                } else if self.cpu.vm() {
                    0x0000_0FD5
                } else { 0x0025_7FD5 };
                self.cpu.eflags = (self.cpu.eflags & !maskf) | (v & maskf) | 0x0002;
                if self.cpu.pe() && self.cpu.cpl == 0 && !self.cpu.vm() {
                    self.cpu.eflags = (self.cpu.eflags & !(F_IOPL | F_VM)) | (v & (F_IOPL | F_VM));
                } else {
                    self.cpu.eflags = (self.cpu.eflags & !(F_IOPL | F_VM)) | keep;
                }
                Ok(())
            }
            0x9E => { // SAHF
                let ah = self.cpu.reg8(4) as u32;
                self.cpu.eflags = (self.cpu.eflags & !0xD5) | (ah & 0xD5) | 0x02;
                Ok(())
            }
            0x9F => { // LAHF
                let v = (self.cpu.eflags & 0xD5) | 0x02;
                self.cpu.set_reg8(4, v as u8);
                Ok(())
            }
            0xA0..=0xA3 => { // MOV moffs
                let addr_size32 = if self.cpu.seg[CS].big { !p.addr_size } else { p.addr_size };
                let ea = if addr_size32 { self.fetch(4)? } else { self.fetch(2)? };
                let seg = p.seg.unwrap_or(DS);
                let lin = self.cpu.seg[seg].base.wrapping_add(ea);
                let sz = if op & 1 == 0 { 1 } else { n };
                if op & 2 == 0 {
                    let v = self.mem_read(lin, sz)?;
                    self.set_reg(0, sz, v);
                } else {
                    let v = self.get_reg(0, sz);
                    self.mem_write(lin, v, sz)?;
                }
                Ok(())
            }
            0xA4..=0xA7 | 0xAA..=0xAF => self.string_op(op, p, n),
            0xA8 => { let imm = self.fetch8()? as u32; let a = self.cpu.reg8(0) as u32; self.alu(4, a, imm, 1); Ok(()) }
            0xA9 => { let imm = self.fetch(n)?; let a = self.get_reg(0, n); self.alu(4, a, imm, n); Ok(()) }
            0xB0..=0xB7 => { let v = self.fetch8()?; self.cpu.set_reg8((op & 7) as usize, v); Ok(()) }
            0xB8..=0xBF => { let v = self.fetch(n)?; self.set_reg((op & 7) as usize, n, v); Ok(()) }
            0xC0 | 0xC1 => { // shift imm8
                let sz = if op == 0xC0 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let count = self.fetch8()? as u32;
                let a = self.rm_read(addr, rm, sz)?;
                let r = self.shift(reg, a, count, sz);
                self.rm_write(addr, rm, sz, r)?;
                Ok(())
            }
            0xC2 => { let imm = self.fetch(2)?; self.ret_near(n, imm) }
            0xC3 => self.ret_near(n, 0),
            0xC4 | 0xC5 => { // LES/LDS
                let (reg, addr, _, _) = self.decode_modrm(p)?;
                let a = addr.ok_or(Fault::err(13, 0))?;
                let off = self.mem_read(a, n)?;
                let sel = self.mem_read(a.wrapping_add(n as u32), 2)? as u16;
                self.set_reg(reg as usize, n, off);
                self.load_seg(if op == 0xC4 { ES } else { DS }, sel)?;
                Ok(())
            }
            0xC6 | 0xC7 => { // MOV rm, imm
                let sz = if op == 0xC6 { 1 } else { n };
                let (_reg, addr, rm, _) = self.decode_modrm(p)?;
                let imm = self.fetch(sz)?;
                self.rm_write(addr, rm, sz, imm)?;
                Ok(())
            }
            0xC8 => { // ENTER
                let frame = self.fetch(2)? as usize;
                let level = (self.fetch8()? & 0x1F) as usize;
                if n == 4 {
                    self.push32(self.cpu.r[5])?;
                    let narrow = |v: u32, big: bool| if big { v } else { v & 0xFFFF };
                    let big = self.cpu.seg[SS].big;
                    let fp = narrow(self.cpu.r[4], big);
                    if level > 0 {
                        for i in 1..level {
                            let v = self.mem_read(self.cpu.seg[SS].base.wrapping_add(narrow(self.cpu.r[5].wrapping_sub(4 * i as u32), big)), 4)?;
                            self.push32(v)?;
                        }
                        self.push32(fp)?;
                    }
                    self.cpu.r[5] = fp;
                    let sp = self.cpu.sp().wrapping_sub(frame as u32);
                    self.cpu.set_sp(sp);
                } else {
                    self.push16(self.cpu.r[5] as u16)?;
                    let fp = self.cpu.r[4] & 0xFFFF;
                    if level > 0 {
                        for i in 1..level {
                            let v = self.mem_read(self.cpu.seg[SS].base.wrapping_add((self.cpu.r[5] & 0xFFFF).wrapping_sub(2 * i as u32) & 0xFFFF), 2)?;
                            self.push16(v as u16)?;
                        }
                        self.push16(fp as u16)?;
                    }
                    self.set_reg(5, 2, fp);
                    let sp = (self.cpu.r[4] & 0xFFFF).wrapping_sub(frame as u32) & 0xFFFF;
                    self.set_reg(4, 2, sp);
                }
                Ok(())
            }
            0xC9 => { // LEAVE
                if n == 4 {
                    self.cpu.set_sp(self.cpu.r[5]);
                    self.cpu.r[5] = self.pop32()?;
                } else {
                    self.set_reg(4, 2, self.cpu.r[5] & 0xFFFF);
                    let v = self.pop16()?;
                    self.set_reg(5, 2, v as u32);
                }
                Ok(())
            }
            0xCA => { let imm = self.fetch(2)?; self.ret_far(n, imm) }
            0xCB => self.ret_far(n, 0),
            0xCC => self.interrupt(3, None, false),
            0xCD => { let v = self.fetch8()?; self.int_instr(v) }
            0xCE => { if self.cpu.flag(F_OF) { self.interrupt(4, None, false) } else { Ok(()) } }
            0xCF => self.iret(n),
            0xD0..=0xD3 => { // shift by 1 / CL
                let sz = if op & 1 == 0 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let count = if op & 2 == 0 { 1 } else { self.cpu.reg8(1) as u32 };
                let a = self.rm_read(addr, rm, sz)?;
                let r = self.shift(reg, a, count, sz);
                self.rm_write(addr, rm, sz, r)?;
                Ok(())
            }
            0xD4 => { // AAM
                let base = self.fetch8()? as u32;
                if base == 0 { return Err(Fault::new(0)); }
                let al = self.cpu.reg8(0) as u32;
                self.cpu.set_reg8(4, (al / base) as u8);
                self.cpu.set_reg8(0, (al % base) as u8);
                self.set_szp((al % base) as u32, 1);
                Ok(())
            }
            0xD5 => { // AAD
                let base = self.fetch8()? as u32;
                let v = self.cpu.reg8(4) as u32 * base + self.cpu.reg8(0) as u32;
                self.cpu.set_reg8(0, v as u8);
                self.cpu.set_reg8(4, 0);
                self.set_szp(v & 0xFF, 1);
                Ok(())
            }
            0xD6 => { // SALC (undocumented, used by some code)
                self.cpu.set_reg8(0, if self.cpu.flag(F_CF) { 0xFF } else { 0 });
                Ok(())
            }
            0xD7 => { // XLAT
                let seg = p.seg.unwrap_or(DS);
                let addr32 = if self.cpu.seg[CS].big { !p.addr_size } else { p.addr_size };
                let ea = if addr32 {
                    self.cpu.r[3].wrapping_add(self.cpu.reg8(0) as u32)
                } else {
                    ((self.cpu.r[3] & 0xFFFF) + self.cpu.reg8(0) as u32) & 0xFFFF
                };
                let lin = self.cpu.seg[seg].base.wrapping_add(ea);
                let v = self.mem_read(lin, 1)? as u8;
                self.cpu.set_reg8(0, v);
                Ok(())
            }
            0xD8..=0xDF => { // ESC / FPU
                if self.cpu.cr[0] & 0x04 != 0 || self.cpu.cr[0] & 0x08 != 0 && self.cpu.flag(F_TF) {
                    // EM or MP+TS: #NM. We have no FPU: report #NM when EM set,
                    // otherwise skip the instruction (acts like no FPU present
                    // detection via FNINIT/FNSTSW patterns is imperfect).
                    if self.cpu.cr[0] & 0x04 != 0 {
                        return Err(Fault::new(7));
                    }
                }
                if self.cpu.cr[0] & 0x08 != 0 {
                    // TS set: #NM
                    return Err(Fault::new(7));
                }
                let (_reg, _addr, _rm, _) = self.decode_modrm(p)?;
                // FNSTSW AX (DF E0) etc.: leave AX; detection code checks
                // for 0xFFFF pattern changes. Set AX=0 for FNSTSW.
                if op == 0xDF {
                    // modrm already consumed; approximate
                }
                Ok(())
            }
            0xE0..=0xE3 => { // LOOPNE/LOOPE/LOOP/JCXZ
                let d = self.fetch8()? as i8 as i32;
                let addr32 = if self.cpu.seg[CS].big { !p.addr_size } else { p.addr_size };
                let take = if op == 0xE3 {
                    let cx = if addr32 { self.cpu.r[1] } else { self.cpu.r[1] & 0xFFFF };
                    cx == 0
                } else {
                    if addr32 { self.cpu.r[1] = self.cpu.r[1].wrapping_sub(1); }
                    else { self.set_reg(1, 2, (self.cpu.r[1] & 0xFFFF).wrapping_sub(1)); }
                    let cx = if addr32 { self.cpu.r[1] } else { self.cpu.r[1] & 0xFFFF };
                    cx != 0 && match op {
                        0xE0 => !self.cpu.flag(F_ZF),
                        0xE1 => self.cpu.flag(F_ZF),
                        _ => true,
                    }
                };
                if take {
                    self.cpu.eip = self.cpu.eip.wrapping_add(d as u32);
                    if !self.cpu.seg[CS].big && !self.cpu.pe() { self.cpu.eip &= 0xFFFF; }
                }
                Ok(())
            }
            0xE4..=0xE7 => { // IN/OUT imm8
                self.check_io()?;
                let port = self.fetch8()? as u16;
                match op {
                    0xE4 => { let v = self.io_read(port); self.cpu.set_reg8(0, v); }
                    0xE5 => {
                        let v = if n == 4 {
                            let lo = self.io_read16(port) as u32;
                            let hi = self.io_read16(port.wrapping_add(2)) as u32;
                            lo | (hi << 16)
                        } else { self.io_read16(port) as u32 };
                        self.set_reg(0, n, v);
                    }
                    0xE6 => { let v = self.cpu.reg8(0); self.io_write(port, v); }
                    _ => {
                        let v = self.get_reg(0, n);
                        if n == 4 {
                            self.io_write16(port, v as u16);
                            self.io_write16(port.wrapping_add(2), (v >> 16) as u16);
                        } else { self.io_write16(port, v as u16); }
                    }
                }
                Ok(())
            }
            0xE8 => { // CALL rel
                let d = if n == 4 { self.fetch(4)? as i32 } else { self.fetch(2)? as i16 as i32 };
                if n == 4 { self.push32(self.cpu.eip)?; } else { self.push16(self.cpu.eip as u16)?; }
                self.cpu.eip = self.cpu.eip.wrapping_add(d as u32);
                if n == 2 { self.cpu.eip &= 0xFFFF; }
                Ok(())
            }
            0xE9 => {
                let d = if n == 4 { self.fetch(4)? as i32 } else { self.fetch(2)? as i16 as i32 };
                self.cpu.eip = self.cpu.eip.wrapping_add(d as u32);
                if n == 2 { self.cpu.eip &= 0xFFFF; }
                Ok(())
            }
            0xEA => { // JMP far
                let off = self.fetch(n)?;
                let sel = self.fetch(2)? as u16;
                self.jmp_far(sel, off)
            }
            0xEB => {
                let d = self.fetch8()? as i8 as i32;
                self.cpu.eip = self.cpu.eip.wrapping_add(d as u32);
                if !self.cpu.seg[CS].big && !self.cpu.pe() { self.cpu.eip &= 0xFFFF; }
                Ok(())
            }
            0xEC..=0xEF => {
                self.check_io()?;
                let port = self.cpu.r[2] as u16;
                match op {
                    0xEC => { let v = self.io_read(port); self.cpu.set_reg8(0, v); }
                    0xED => {
                        let v = if n == 4 {
                            let lo = self.io_read16(port) as u32;
                            let hi = self.io_read16(port.wrapping_add(2)) as u32;
                            lo | (hi << 16)
                        } else { self.io_read16(port) as u32 };
                        self.set_reg(0, n, v);
                    }
                    0xEE => { let v = self.cpu.reg8(0); self.io_write(port, v); }
                    _ => {
                        let v = self.get_reg(0, n);
                        if n == 4 {
                            self.io_write16(port, v as u16);
                            self.io_write16(port.wrapping_add(2), (v >> 16) as u16);
                        } else { self.io_write16(port, v as u16); }
                    }
                }
                Ok(())
            }
            0xF1 => crate::bios::hle_trap(self), // BIOS HLE trap (our ROM stubs)
            0xF4 => { // HLT
                self.check_priv()?;
                self.cpu.halted = true;
                Ok(())
            }
            0xF5 => { let cf = self.cpu.flag(F_CF); self.cpu.set_flag(F_CF, !cf); Ok(()) }
            0xF6 | 0xF7 => self.group3(op, p, n),
            0xF8 => { self.cpu.set_flag(F_CF, false); Ok(()) }
            0xF9 => { self.cpu.set_flag(F_CF, true); Ok(()) }
            0xFA => {
                if self.cpu.pe() && self.cpu.cpl > self.cpu.iopl() as u8 || self.cpu.vm() && self.cpu.iopl() < 3 {
                    return Err(Fault::err(13, 0));
                }
                self.cpu.set_flag(F_IF, false);
                Ok(())
            }
            0xFB => {
                if self.cpu.pe() && self.cpu.cpl > self.cpu.iopl() as u8 || self.cpu.vm() && self.cpu.iopl() < 3 {
                    return Err(Fault::err(13, 0));
                }
                self.cpu.set_flag(F_IF, true);
                self.cpu.intr_shadow = true;
                Ok(())
            }
            0xFC => { self.cpu.set_flag(F_DF, false); Ok(()) }
            0xFD => { self.cpu.set_flag(F_DF, true); Ok(()) }
            0xFE | 0xFF => self.group5(op, p, n),
            0x0F => self.exec_0f(p, n),
            _ => Err(Fault::err(6, 0)),
        }
    }

    fn int_instr(&mut self, vec: u8) -> Res<()> {
        if self.cpu.pe() && !self.cpu.vm() {
            // check DPL of gate for software interrupt
            let idx = vec as u32;
            if idx * 8 + 7 <= self.cpu.idtr_limit as u32 {
                let addr = self.cpu.idtr_base.wrapping_add(idx * 8);
                let hi = self.mem_read(addr.wrapping_add(4), 4)?;
                let dpl = ((hi >> 13) & 3) as u8;
                if dpl < self.cpu.cpl {
                    return Err(Fault::err(13, (vec as u32) << 3 | 2));
                }
            }
        }
        self.interrupt(vec, None, false)
    }
    pub fn ret_near(&mut self, n: usize, imm: u32) -> Res<()> {
        let v = if n == 4 { self.pop32()? } else { self.pop16()? as u32 };
        self.cpu.eip = v;
        if imm != 0 {
            let sp = self.cpu.sp().wrapping_add(imm);
            self.cpu.set_sp(if self.cpu.seg[SS].big { sp } else { sp & 0xFFFF });
        }
        Ok(())
    }
    pub fn ret_far(&mut self, n: usize, imm: u32) -> Res<()> {
        let off = if n == 4 { self.pop32()? } else { self.pop16()? as u32 };
        let sel = if n == 4 { self.pop32()? as u16 } else { self.pop16()? };
        if self.cpu.pe() && !self.cpu.vm() {
            let (base, limit, access, big) = self.read_descriptor(sel)?;
            if access & 0x80 == 0 { return Err(Fault::err(11, (sel & 0xFFFC) as u32)); }
            let dpl = (access >> 5) & 3;
            let conforming = access & 0x04 != 0;
            self.cpu.seg[CS] = Seg { sel, base, limit, access, big, gran: false };
            if !conforming { self.cpu.cpl = dpl; }
            // returning to outer level: pop SS:ESP if RPL > CPL... simplified:
            // if sel RPL > old cpl handled by caller conventions (DOS/32A
            // mostly uses same-level far returns)
        } else {
            self.load_seg(CS, sel)?;
        }
        self.cpu.eip = off;
        if imm != 0 {
            let sp = self.cpu.sp().wrapping_add(imm);
            self.cpu.set_sp(if self.cpu.seg[SS].big { sp } else { sp & 0xFFFF });
        }
        Ok(())
    }
    pub fn jmp_far(&mut self, sel: u16, off: u32) -> Res<()> {
        if !self.cpu.pe() || self.cpu.vm() {
            self.load_seg(CS, sel)?;
            self.cpu.eip = off;
            return Ok(());
        }
        let (base, limit, access, big) = self.read_descriptor(sel)?;
        if access & 0x80 == 0 { return Err(Fault::err(11, (sel & 0xFFFC) as u32)); }
        let typ = access & 0x1F;
        if access & 0x10 != 0 {
            // code segment
            let dpl = (access >> 5) & 3;
            let conforming = access & 0x04 != 0;
            if !conforming && dpl != self.cpu.cpl {
                return Err(Fault::err(13, (sel & 0xFFFC) as u32));
            }
            self.cpu.seg[CS] = Seg { sel, base, limit, access, big, gran: false };
            self.cpu.eip = off;
            return Ok(());
        }
        match typ {
            0x05 => { // task gate: selector in descriptor
                let tss_sel = self.mem_read(base + 2, 2)? as u16;
                self.task_switch(tss_sel)
            }
            0x09 | 0x0B => self.task_switch(sel), // TSS
            0x0C => { // call gate used as jump: treat like call without push? #GP
                Err(Fault::err(13, (sel & 0xFFFC) as u32))
            }
            _ => Err(Fault::err(13, (sel & 0xFFFC) as u32)),
        }
    }
    pub fn call_far(&mut self, sel: u16, off: u32, n: usize) -> Res<()> {
        if !self.cpu.pe() || self.cpu.vm() {
            if n == 4 {
                self.push32(self.cpu.seg[CS].sel as u32)?;
                self.push32(self.cpu.eip)?;
            } else {
                self.push16(self.cpu.seg[CS].sel)?;
                self.push16(self.cpu.eip as u16)?;
            }
            self.load_seg(CS, sel)?;
            self.cpu.eip = off;
            return Ok(());
        }
        let (base, limit, access, big) = self.read_descriptor(sel)?;
        if access & 0x80 == 0 { return Err(Fault::err(11, (sel & 0xFFFC) as u32)); }
        let typ = access & 0x1F;
        if access & 0x10 != 0 {
            // direct code segment call (same privilege or conforming)
            let dpl = (access >> 5) & 3;
            let conforming = access & 0x04 != 0;
            if !conforming && dpl != self.cpu.cpl {
                return Err(Fault::err(13, (sel & 0xFFFC) as u32));
            }
            if n == 4 {
                self.push32(self.cpu.seg[CS].sel as u32)?;
                self.push32(self.cpu.eip)?;
            } else {
                self.push16(self.cpu.seg[CS].sel)?;
                self.push16(self.cpu.eip as u16)?;
            }
            self.cpu.seg[CS] = Seg { sel, base, limit, access, big, gran: false };
            self.cpu.eip = off;
            return Ok(());
        }
        match typ {
            0x0C => { // 386 call gate
                let gate_off = self.mem_read(base, 2)? | (self.mem_read(base + 6, 2)? << 16);
                let gate_sel = self.mem_read(base + 2, 2)? as u16;
                let param_count = (self.mem_read(base + 4, 1)? & 0x1F) as usize;
                let (cbase, clim, caccess, cbig) = self.read_descriptor(gate_sel)?;
                if caccess & 0x80 == 0 { return Err(Fault::err(11, (gate_sel & 0xFFFC) as u32)); }
                let dpl = (caccess >> 5) & 3;
                let conforming = caccess & 0x04 != 0;
                let new_cpl = if conforming { self.cpu.cpl } else { dpl };
                // copy params
                let mut params = [0u32; 31];
                let psz = if n == 4 { 4 } else { 2 };
                for i in 0..param_count {
                    let sp = self.cpu.sp().wrapping_add((i * psz) as u32);
                    params[i] = self.mem_read(self.cpu.seg[SS].base.wrapping_add(sp), psz)?;
                }
                let old_ss = self.cpu.seg[SS].sel;
                let old_esp = self.cpu.r[4];
                if new_cpl < self.cpu.cpl {
                    let tss = self.cpu.tr.base;
                    let esp_off = 4 + (new_cpl as u32) * 8;
                    let new_esp = self.mem_read(tss + esp_off, 4)?;
                    let new_ss = self.mem_read(tss + esp_off + 4, 2)? as u16;
                    self.load_seg(SS, new_ss)?;
                    self.cpu.r[4] = new_esp;
                    if n == 4 {
                        self.push32(old_ss as u32)?;
                        self.push32(old_esp)?;
                    } else {
                        self.push16(old_ss)?;
                        self.push16(old_esp as u16)?;
                    }
                }
                for i in (0..param_count).rev() {
                    if n == 4 { self.push32(params[i])?; } else { self.push16(params[i] as u16)?; }
                }
                if n == 4 {
                    self.push32(self.cpu.seg[CS].sel as u32)?;
                    self.push32(self.cpu.eip)?;
                } else {
                    self.push16(self.cpu.seg[CS].sel)?;
                    self.push16(self.cpu.eip as u16)?;
                }
                self.cpu.seg[CS] = Seg { sel: gate_sel, base: cbase, limit: clim, access: caccess, big: cbig, gran: false };
                self.cpu.cpl = new_cpl;
                self.cpu.eip = gate_off;
                Ok(())
            }
            0x05 => {
                let tss_sel = self.mem_read(base + 2, 2)? as u16;
                self.task_switch(tss_sel)
            }
            0x09 | 0x0B => self.task_switch(sel),
            _ => Err(Fault::err(13, (sel & 0xFFFC) as u32)),
        }
    }
    pub fn task_switch(&mut self, sel: u16) -> Res<()> {
        // Minimal TSS switch (386 format), no nested-task bookkeeping beyond NT.
        let (base, _limit, _access, _big) = self.read_descriptor(sel)?;
        let old_tr_base = self.cpu.tr.base;
        // save current state into old TSS
        if old_tr_base != 0 {
            let _ = self.mem_write(old_tr_base + 0x20, self.cpu.eip, 4);
            let _ = self.mem_write(old_tr_base + 0x24, self.cpu.eflags, 4);
            for i in 0..8 {
                let _ = self.mem_write(old_tr_base + 0x28 + (i as u32) * 4, self.cpu.r[i], 4);
            }
            let segs = [ES, CS, SS, DS, FS, GS];
            for (j, s) in segs.iter().enumerate() {
                let _ = self.mem_write(old_tr_base + 0x48 + (j as u32) * 4, self.cpu.seg[*s].sel as u32, 4);
            }
            let _ = self.mem_write(old_tr_base + 0x60, self.cpu.ldtr.sel as u32, 4);
        }
        let cr3 = self.mem_read(base + 0x1C, 4)?;
        self.cpu.cr[3] = cr3; self.flush_tlb();
        self.cpu.eip = self.mem_read(base + 0x20, 4)?;
        self.cpu.eflags = self.mem_read(base + 0x24, 4)? | 2;
        for i in 0..8 {
            self.cpu.r[i] = self.mem_read(base + 0x28 + (i as u32) * 4, 4)?;
        }
        let segs = [ES, CS, SS, DS, FS, GS];
        let mut sels = [0u16; 6];
        for j in 0..6 {
            sels[j] = self.mem_read(base + 0x48 + (j as u32) * 4, 2)? as u16;
        }
        let ldtr_sel = self.mem_read(base + 0x60, 2)? as u16;
        self.cpu.tr = Seg { sel, base, limit: 0x67, access: 0x8B, big: false, gran: false };
        if ldtr_sel != 0 {
            let (lb, ll, la, lbig) = self.read_descriptor(ldtr_sel)?;
            self.cpu.ldtr = Seg { sel: ldtr_sel, base: lb, limit: ll, access: la, big: lbig, gran: false };
        }
        for (j, s) in segs.iter().enumerate() {
            if *s == CS {
                let (b, l, a, big) = self.read_descriptor(sels[j])?;
                self.cpu.seg[CS] = Seg { sel: sels[j], base: b, limit: l, access: a, big, gran: false };
                self.cpu.cpl = (a >> 5) & 3;
            } else if sels[j] != 0 {
                let _ = self.load_seg(*s, sels[j]);
            }
        }
        Ok(())
    }
    pub fn iret(&mut self, n: usize) -> Res<()> {
        if !self.cpu.pe() || self.cpu.vm() {
            let ip = self.pop(n)?;
            let cs = self.pop(n)? as u16;
            let fl = self.pop(n)? as u16;
            self.load_seg(CS, cs)?;
            self.cpu.eip = ip;
            let keep_vm = self.cpu.eflags & F_VM;
            self.cpu.eflags = (self.cpu.eflags & 0xFFFF_0000) | (fl as u32) | 2;
            if self.cpu.vm() { self.cpu.eflags |= keep_vm; }
            return Ok(());
        }
        if self.cpu.flag(F_NT) {
            // return via back link
            let back = self.mem_read(self.cpu.tr.base, 2)? as u16;
            self.cpu.set_flag(F_NT, false);
            return self.task_switch(back);
        }
        let (eip, cs, flags) = if n == 4 {
            (self.pop32()?, self.pop32()? as u16, self.pop32()?)
        } else {
            (self.pop16()? as u32, self.pop16()?, self.pop16()? as u32)
        };
        if flags & F_VM != 0 && self.cpu.cpl == 0 {
            // return to V86
            let esp = self.pop32()?;
            let ss = self.pop32()? as u16;
            let es = self.pop32()? as u16;
            let ds = self.pop32()? as u16;
            let fs = self.pop32()? as u16;
            let gs = self.pop32()? as u16;
            self.cpu.eflags = flags | 2;
            self.cpu.cpl = 3;
            self.load_seg(SS, ss)?;
            self.cpu.r[4] = esp;
            self.load_seg(ES, es)?;
            self.load_seg(DS, ds)?;
            self.load_seg(FS, fs)?;
            self.load_seg(GS, gs)?;
            self.load_seg(CS, cs)?;
            self.cpu.eip = eip;
            return Ok(());
        }
        let (base, limit, access, big) = self.read_descriptor(cs)?;
        if access & 0x80 == 0 { return Err(Fault::err(11, (cs & 0xFFFC) as u32)); }
        let rpl = (cs & 3) as u8;
        let old_cpl = self.cpu.cpl;
        self.cpu.seg[CS] = Seg { sel: cs, base, limit, access, big, gran: false };
        self.cpu.eip = eip;
        self.cpu.cpl = rpl;
        let maskf = if old_cpl == 0 { 0x0025_7FD5 } else { 0x0000_0FD5 };
        self.cpu.eflags = (self.cpu.eflags & !maskf) | (flags & maskf) | 2;
        if rpl > old_cpl {
            let esp = if n == 4 { self.pop32()? } else { self.pop16()? as u32 };
            let ss = if n == 4 { self.pop32()? as u16 } else { self.pop16()? };
            self.load_seg(SS, ss)?;
            self.cpu.r[4] = esp;
            // null out segments with DPL < new CPL (simplified: keep)
        }
        Ok(())
    }

    fn group3(&mut self, op: u8, p: &Prefix, n: usize) -> Res<()> {
        let sz = if op == 0xF6 { 1 } else { n };
        let (reg, addr, rm, _) = self.decode_modrm(p)?;
        match reg {
            0 | 1 => { // TEST imm
                let imm = self.fetch(sz)?;
                let a = self.rm_read(addr, rm, sz)?;
                self.alu(4, a, imm, sz);
            }
            2 => { let a = self.rm_read(addr, rm, sz)?; self.rm_write(addr, rm, sz, !a & mask(sz))?; }
            3 => { // NEG
                let a = self.rm_read(addr, rm, sz)?;
                let r = self.alu(5, 0, a, sz);
                self.cpu.set_flag(F_CF, a != 0);
                self.rm_write(addr, rm, sz, r)?;
            }
            4 => { // MUL
                let b = self.rm_read(addr, rm, sz)? as u64;
                if sz == 1 {
                    let r = self.cpu.reg8(0) as u64 * b;
                    self.set_reg(0, 2, r as u32);
                    let over = r > 0xFF;
                    self.cpu.set_flag(F_CF, over); self.cpu.set_flag(F_OF, over);
                    self.set_szp(r as u32, 1);
                } else if sz == 2 {
                    let r = (self.get_reg(0, 2) as u64) * b;
                    self.set_reg(0, 2, r as u32);
                    self.set_reg(2, 2, (r >> 16) as u32);
                    let over = r > 0xFFFF;
                    self.cpu.set_flag(F_CF, over); self.cpu.set_flag(F_OF, over);
                    self.set_szp(r as u32, 2);
                } else {
                    let r = self.cpu.r[0] as u64 * b;
                    self.cpu.r[0] = r as u32;
                    self.cpu.r[2] = (r >> 32) as u32;
                    let over = r > 0xFFFF_FFFF;
                    self.cpu.set_flag(F_CF, over); self.cpu.set_flag(F_OF, over);
                    self.set_szp(r as u32, 4);
                }
            }
            5 => { // IMUL
                let b = self.rm_read(addr, rm, sz)? as i32;
                if sz == 1 {
                    let r = self.cpu.reg8(0) as i8 as i32 * b as i8 as i32;
                    self.set_reg(0, 2, r as u16 as u32);
                    let over = r != (r as i8) as i32;
                    self.cpu.set_flag(F_CF, over); self.cpu.set_flag(F_OF, over);
                    self.set_szp(r as u32, 1);
                } else if sz == 2 {
                    let r = self.get_reg(0, 2) as i16 as i32 * b as i16 as i32;
                    self.set_reg(0, 2, r as u32);
                    self.set_reg(2, 2, (r >> 16) as u32);
                    let over = r != (r as i16) as i32;
                    self.cpu.set_flag(F_CF, over); self.cpu.set_flag(F_OF, over);
                    self.set_szp(r as u32, 2);
                } else {
                    let r = self.cpu.r[0] as i32 as i64 * b as i64;
                    self.cpu.r[0] = r as u32;
                    self.cpu.r[2] = (r >> 32) as u32;
                    let over = r != (r as i32) as i64;
                    self.cpu.set_flag(F_CF, over); self.cpu.set_flag(F_OF, over);
                    self.set_szp(r as u32, 4);
                }
            }
            6 => { // DIV
                let b = self.rm_read(addr, rm, sz)? as u64;
                if b == 0 { return Err(Fault::new(0)); }
                if sz == 1 {
                    let a = self.get_reg(0, 2) as u64;
                    let q = a / b; let r = a % b;
                    if q > 0xFF { return Err(Fault::new(0)); }
                    self.cpu.set_reg8(0, q as u8);
                    self.cpu.set_reg8(4, r as u8);
                } else if sz == 2 {
                    let a = ((self.get_reg(2, 2) as u64) << 16) | self.get_reg(0, 2) as u64;
                    let q = a / b; let r = a % b;
                    if q > 0xFFFF { return Err(Fault::new(0)); }
                    self.set_reg(0, 2, q as u32);
                    self.set_reg(2, 2, r as u32);
                } else {
                    let a = ((self.cpu.r[2] as u64) << 32) | self.cpu.r[0] as u64;
                    let q = a / b; let r = a % b;
                    if q > 0xFFFF_FFFF { return Err(Fault::new(0)); }
                    self.cpu.r[0] = q as u32;
                    self.cpu.r[2] = r as u32;
                }
            }
            _ => { // IDIV
                let b = self.rm_read(addr, rm, sz)? as i32;
                if sz == 1 {
                    let bb = b as i8 as i32;
                    if bb == 0 { return Err(Fault::new(0)); }
                    let a = self.get_reg(0, 2) as i16 as i32;
                    let q = a / bb; let r = a % bb;
                    if q > 127 || q < -128 { return Err(Fault::new(0)); }
                    self.cpu.set_reg8(0, q as u8);
                    self.cpu.set_reg8(4, r as u8);
                } else if sz == 2 {
                    let bb = b as i16 as i32;
                    if bb == 0 { return Err(Fault::new(0)); }
                    let a = (((self.get_reg(2, 2) as u32) << 16) | self.get_reg(0, 2)) as i32;
                    let (Some(q), Some(r)) = (a.checked_div(bb), a.checked_rem(bb)) else { return Err(Fault::new(0)) };
                    if q > 32767 || q < -32768 { return Err(Fault::new(0)); }
                    self.set_reg(0, 2, q as u32);
                    self.set_reg(2, 2, r as u32);
                } else {
                    if b == 0 { return Err(Fault::new(0)); }
                    let a = (((self.cpu.r[2] as u64) << 32) | self.cpu.r[0] as u64) as i64;
                    let (Some(q), Some(r)) = (a.checked_div(b as i64), a.checked_rem(b as i64)) else { return Err(Fault::new(0)) };
                    if q > i32::MAX as i64 || q < i32::MIN as i64 { return Err(Fault::new(0)); }
                    self.cpu.r[0] = q as u32;
                    self.cpu.r[2] = r as u32;
                }
            }
        }
        Ok(())
    }

    fn group5(&mut self, op: u8, p: &Prefix, n: usize) -> Res<()> {
        let sz = if op == 0xFE { 1 } else { n };
        let (reg, addr, rm, _) = self.decode_modrm(p)?;
        match reg {
            0 => { let a = self.rm_read(addr, rm, sz)?; let r = self.inc_dec(a, sz, true); self.rm_write(addr, rm, sz, r)?; }
            1 => { let a = self.rm_read(addr, rm, sz)?; let r = self.inc_dec(a, sz, false); self.rm_write(addr, rm, sz, r)?; }
            2 => { // CALL near indirect
                let target = self.rm_read(addr, rm, n)?;
                if n == 4 { self.push32(self.cpu.eip)?; } else { self.push16(self.cpu.eip as u16)?; }
                self.cpu.eip = target;
                if n == 2 { self.cpu.eip &= 0xFFFF; }
            }
            3 => { // CALL far indirect
                let a = addr.ok_or(Fault::err(13, 0))?;
                let off = self.mem_read(a, n)?;
                let sel = self.mem_read(a.wrapping_add(n as u32), 2)? as u16;
                self.call_far(sel, off, n)?;
            }
            4 => { // JMP near indirect
                let target = self.rm_read(addr, rm, n)?;
                self.cpu.eip = target;
                if n == 2 { self.cpu.eip &= 0xFFFF; }
            }
            5 => { // JMP far indirect
                let a = addr.ok_or(Fault::err(13, 0))?;
                let off = self.mem_read(a, n)?;
                let sel = self.mem_read(a.wrapping_add(n as u32), 2)? as u16;
                self.jmp_far(sel, off)?;
            }
            6 => { // PUSH rm
                let v = self.rm_read(addr, rm, n)?;
                if n == 4 { self.push32(v)?; } else { self.push16(v as u16)?; }
            }
            _ => return Err(Fault::err(6, 0)),
        }
        Ok(())
    }

    fn string_io(&mut self, op: u8, p: &Prefix) -> Res<()> {
        // INS/OUTS
        self.check_io()?;
        let addr32 = if self.cpu.seg[CS].big { !p.addr_size } else { p.addr_size };
        let sz = if op & 1 == 0 { 1 } else if self.op_size(p) == 4 { 4 } else { 2 };
        let port = self.cpu.r[2] as u16;
        let step = if self.cpu.flag(F_DF) { -(sz as i32) } else { sz as i32 };
        let count = |m: &Machine| -> u32 {
            if addr32 { m.cpu.r[1] } else { m.cpu.r[1] & 0xFFFF }
        };
        loop {
            if p.rep != 0 {
                if count(self) == 0 { break; }
                if addr32 { self.cpu.r[1] = self.cpu.r[1].wrapping_sub(1); }
                else { self.set_reg(1, 2, (self.cpu.r[1] & 0xFFFF).wrapping_sub(1)); }
            }
            if op <= 0x6D {
                // INS to ES:DI
                let v = match sz {
                    1 => self.io_read(port) as u32,
                    2 => self.io_read16(port) as u32,
                    _ => {
                        let lo = self.io_read16(port) as u32;
                        let hi = self.io_read16(port.wrapping_add(2)) as u32;
                        lo | (hi << 16)
                    }
                };
                let di = if addr32 { self.cpu.r[7] } else { self.cpu.r[7] & 0xFFFF };
                let lin = self.cpu.seg[ES].base.wrapping_add(di);
                self.mem_write(lin, v, sz)?;
                let ndi = di.wrapping_add(step as u32);
                if addr32 { self.cpu.r[7] = ndi; } else { self.set_reg(7, 2, ndi & 0xFFFF); }
            } else {
                let seg = p.seg.unwrap_or(DS);
                let si = if addr32 { self.cpu.r[6] } else { self.cpu.r[6] & 0xFFFF };
                let lin = self.cpu.seg[seg].base.wrapping_add(si);
                let v = self.mem_read(lin, sz)?;
                match sz {
                    1 => self.io_write(port, v as u8),
                    2 => self.io_write16(port, v as u16),
                    _ => {
                        self.io_write16(port, v as u16);
                        self.io_write16(port.wrapping_add(2), (v >> 16) as u16);
                    }
                }
                let nsi = si.wrapping_add(step as u32);
                if addr32 { self.cpu.r[6] = nsi; } else { self.set_reg(6, 2, nsi & 0xFFFF); }
            }
            if p.rep == 0 { break; }
            // interrupt check between iterations (approx: every 1024)
            if count(self) & 0x3FF == 0 && self.cpu.flag(F_IF) && self.pic_has_pending() {
                // rewind EIP to repeat instruction: handled by caller? We
                // instead continue; interrupts will be taken after.
            }
        }
        Ok(())
    }

    fn string_op(&mut self, op: u8, p: &Prefix, n: usize) -> Res<()> {
        let addr32 = if self.cpu.seg[CS].big { !p.addr_size } else { p.addr_size };
        let sz = if op & 1 == 0 { 1 } else { n };
        let step = if self.cpu.flag(F_DF) { -(sz as i32) } else { sz as i32 };
        let get_cx = |m: &Machine| if addr32 { m.cpu.r[1] } else { m.cpu.r[1] & 0xFFFF };
        let dec_cx = |m: &mut Machine| {
            if addr32 { m.cpu.r[1] = m.cpu.r[1].wrapping_sub(1); }
            else { let v = (m.cpu.r[1] & 0xFFFF).wrapping_sub(1); m.set_reg(1, 2, v); }
        };
        let get_si = |m: &Machine| if addr32 { m.cpu.r[6] } else { m.cpu.r[6] & 0xFFFF };
        let get_di = |m: &Machine| if addr32 { m.cpu.r[7] } else { m.cpu.r[7] & 0xFFFF };
        let set_si = |m: &mut Machine, v: u32| {
            if addr32 { m.cpu.r[6] = v; } else { m.set_reg(6, 2, v & 0xFFFF); }
        };
        let set_di = |m: &mut Machine, v: u32| {
            if addr32 { m.cpu.r[7] = v; } else { m.set_reg(7, 2, v & 0xFFFF); }
        };
        let seg = p.seg.unwrap_or(DS);
        let mut guard: u64 = 0;
        loop {
            if p.rep != 0 {
                if get_cx(self) == 0 { break; }
                dec_cx(self);
            }
            match op {
                0xA4 | 0xA5 => { // MOVS
                    let lin = self.cpu.seg[seg].base.wrapping_add(get_si(self));
                    let v = self.mem_read(lin, sz)?;
                    let lin2 = self.cpu.seg[ES].base.wrapping_add(get_di(self));
                    self.mem_write(lin2, v, sz)?;
                    set_si(self, get_si(self).wrapping_add(step as u32));
                    set_di(self, get_di(self).wrapping_add(step as u32));
                }
                0xA6 | 0xA7 => { // CMPS
                    let lin = self.cpu.seg[seg].base.wrapping_add(get_si(self));
                    let a = self.mem_read(lin, sz)?;
                    let lin2 = self.cpu.seg[ES].base.wrapping_add(get_di(self));
                    let b = self.mem_read(lin2, sz)?;
                    self.alu(7, a, b, sz);
                    set_si(self, get_si(self).wrapping_add(step as u32));
                    set_di(self, get_di(self).wrapping_add(step as u32));
                }
                0xAA | 0xAB => { // STOS
                    let v = self.get_reg(0, sz);
                    let lin = self.cpu.seg[ES].base.wrapping_add(get_di(self));
                    self.mem_write(lin, v, sz)?;
                    set_di(self, get_di(self).wrapping_add(step as u32));
                }
                0xAC | 0xAD => { // LODS
                    let lin = self.cpu.seg[seg].base.wrapping_add(get_si(self));
                    let v = self.mem_read(lin, sz)?;
                    self.set_reg(0, sz, v);
                    set_si(self, get_si(self).wrapping_add(step as u32));
                }
                0xAE | 0xAF => { // SCAS
                    let a = self.get_reg(0, sz);
                    let lin = self.cpu.seg[ES].base.wrapping_add(get_di(self));
                    let b = self.mem_read(lin, sz)?;
                    self.alu(7, a, b, sz);
                    set_di(self, get_di(self).wrapping_add(step as u32));
                }
                _ => unreachable!(),
            }
            if p.rep == 0 { break; }
            if matches!(op, 0xA6 | 0xA7 | 0xAE | 0xAF) {
                let zf = self.cpu.flag(F_ZF);
                if p.rep == 3 && !zf { break; }
                if p.rep == 2 && zf { break; }
            }
            guard += 1;
            if guard > 4_000_000 {
                // avoid hanging host on huge REP; continue next step by
                // rewinding is complex, so just continue (guest bug)
                guard = 0;
            }
        }
        Ok(())
    }
}
