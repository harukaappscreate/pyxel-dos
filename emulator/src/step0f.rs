// 0F escape map.
use crate::cpu::*;
use crate::exec::Prefix;
use crate::machine::*;
use crate::step::mask;

impl Machine {
    pub fn exec_0f(&mut self, p: &Prefix, n: usize) -> Res<()> {
        let op = self.fetch8()?;
        match op {
            0x00 => { // group 6: SLDT STR LLDT LTR VERR VERW
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                match reg {
                    0 => { let v = self.cpu.ldtr.sel as u32; self.rm_write(addr, rm, if addr.is_some() { 2 } else { n }, v)?; }
                    1 => { let v = self.cpu.tr.sel as u32; self.rm_write(addr, rm, if addr.is_some() { 2 } else { n }, v)?; }
                    2 => {
                        self.check_priv()?;
                        let sel = self.rm_read(addr, rm, 2)? as u16;
                        if sel & 0xFFFC == 0 {
                            self.cpu.ldtr = Seg { sel: 0, base: 0, limit: 0, access: 0, big: false, gran: false };
                        } else {
                            let (base, limit, access, big) = self.read_descriptor(sel)?;
                            if access & 0x1F != 0x02 { return Err(Fault::err(13, (sel & 0xFFFC) as u32)); }
                            if access & 0x80 == 0 { return Err(Fault::err(11, (sel & 0xFFFC) as u32)); }
                            self.cpu.ldtr = Seg { sel, base, limit, access, big, gran: false };
                        }
                    }
                    3 => {
                        self.check_priv()?;
                        let sel = self.rm_read(addr, rm, 2)? as u16;
                        let (base, limit, access, big) = self.read_descriptor(sel)?;
                        if access & 0x80 == 0 { return Err(Fault::err(11, (sel & 0xFFFC) as u32)); }
                        self.cpu.tr = Seg { sel, base, limit, access, big, gran: false };
                    }
                    4 | 5 => { // VERR/VERW
                        let sel = self.rm_read(addr, rm, 2)? as u16;
                        let ok = if sel & 0xFFFC == 0 { false } else {
                            match self.read_descriptor(sel) {
                                Ok((_, _, access, _)) => {
                                    access & 0x80 != 0 && access & 0x10 != 0 &&
                                    if reg == 4 {
                                        // readable: data or readable code
                                        access & 0x08 == 0 || access & 0x02 != 0
                                    } else {
                                        access & 0x08 == 0 && access & 0x02 != 0
                                    }
                                }
                                Err(_) => false,
                            }
                        };
                        self.cpu.set_flag(F_ZF, ok);
                    }
                    _ => return Err(Fault::err(6, 0)),
                }
                Ok(())
            }
            0x01 => { // group 7: SGDT SIDT LGDT LIDT SMSW LMSW INVLPG
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                match reg {
                    0 => {
                        let a = addr.ok_or(Fault::err(13, 0))?;
                        self.mem_write(a, self.cpu.gdtr_limit as u32, 2)?;
                        self.mem_write(a.wrapping_add(2), self.cpu.gdtr_base, if n == 4 { 4 } else { 3 })?;
                    }
                    1 => {
                        let a = addr.ok_or(Fault::err(13, 0))?;
                        self.mem_write(a, self.cpu.idtr_limit as u32, 2)?;
                        self.mem_write(a.wrapping_add(2), self.cpu.idtr_base, if n == 4 { 4 } else { 3 })?;
                    }
                    2 => {
                        self.check_priv()?;
                        let a = addr.ok_or(Fault::err(13, 0))?;
                        self.cpu.gdtr_limit = self.mem_read(a, 2)? as u16;
                        self.cpu.gdtr_base = if n == 4 {
                            self.mem_read(a.wrapping_add(2), 4)?
                        } else {
                            self.mem_read(a.wrapping_add(2), 3)? & 0xFF_FFFF
                        };
                    }
                    3 => {
                        self.check_priv()?;
                        let a = addr.ok_or(Fault::err(13, 0))?;
                        self.cpu.idtr_limit = self.mem_read(a, 2)? as u16;
                        self.cpu.idtr_base = if n == 4 {
                            self.mem_read(a.wrapping_add(2), 4)?
                        } else {
                            self.mem_read(a.wrapping_add(2), 3)? & 0xFF_FFFF
                        };
                    }
                    4 => {
                        let v = self.cpu.cr[0] & 0xFFFF;
                        self.rm_write(addr, rm, if addr.is_some() { 2 } else { n }, v)?;
                    }
                    6 => {
                        self.check_priv()?;
                        let v = self.rm_read(addr, rm, 2)?;
                        // LMSW can set PE but not clear it
                        let old = self.cpu.cr[0];
                        self.cpu.cr[0] = (old & !0xF) | (v & 0xF) | (old & 1);
                    }
                    7 => { // INVLPG
                        self.check_priv()?;
                        if let Some(a) = addr {
                            let idx = ((a >> 12) & 0xFF) as usize;
                            if self.tlb[idx].0 == (a & 0xFFFF_F000) { self.tlb[idx].0 = u32::MAX; }
                        }
                    }
                    _ => return Err(Fault::err(6, 0)),
                }
                Ok(())
            }
            0x02 => { // LAR
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let sel = self.rm_read(addr, rm, 2)? as u16;
                match self.read_descriptor(sel) {
                    Ok((_, _, access, _)) if sel & 0xFFFC != 0 => {
                        self.set_reg(reg as usize, n, ((access as u32) << 8) & 0x00F0_FF00);
                        self.cpu.set_flag(F_ZF, true);
                    }
                    _ => self.cpu.set_flag(F_ZF, false),
                }
                Ok(())
            }
            0x03 => { // LSL
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let sel = self.rm_read(addr, rm, 2)? as u16;
                match self.read_descriptor(sel) {
                    Ok((_, limit, access, _)) if sel & 0xFFFC != 0 && access & 0x80 != 0 => {
                        self.set_reg(reg as usize, n, limit);
                        self.cpu.set_flag(F_ZF, true);
                    }
                    _ => self.cpu.set_flag(F_ZF, false),
                }
                Ok(())
            }
            0x05 => { // SYSCALL (not on 386; treat as #UD)
                Err(Fault::err(6, 0))
            }
            0x06 => { // CLTS
                self.check_priv()?;
                self.cpu.cr[0] &= !0x08;
                Ok(())
            }
            0x08 => Ok(()), // INVD
            0x09 => Ok(()), // WBINVD
            0x0B => Err(Fault::err(6, 0)), // UD2
            0x0D => { // PREFETCH / 3DNow: decode modrm, nop
                let _ = self.decode_modrm(p)?;
                Ok(())
            }
            0x0F => { // 3DNow suffix
                let _ = self.decode_modrm(p)?;
                let _ = self.fetch8()?;
                Ok(())
            }
            0x10..=0x17 | 0x28..=0x2F | 0x50..=0x7F | 0xC2 | 0xC6 => {
                // SSE/MMX: not on 386. #UD
                Err(Fault::err(6, 0))
            }
            0x18..=0x1F => { // hint NOPs
                let _ = self.decode_modrm(p)?;
                Ok(())
            }
            0x20 => { // MOV reg, CR
                self.check_priv()?;
                let (reg, _addr, rm, _) = self.decode_modrm(p)?;
                let v = self.cpu.cr[(reg & 7) as usize];
                self.set_reg(rm, 4, v);
                Ok(())
            }
            0x21 => { // MOV reg, DR
                self.check_priv()?;
                let (reg, _addr, rm, _) = self.decode_modrm(p)?;
                let v = self.cpu.dr[(reg & 7) as usize];
                self.set_reg(rm, 4, v);
                Ok(())
            }
            0x22 => { // MOV CR, reg
                self.check_priv()?;
                let (reg, _addr, rm, _) = self.decode_modrm(p)?;
                let v = self.cpu.r[rm];
                match reg {
                    0 => {
                        let old = self.cpu.cr[0];
                        self.cpu.cr[0] = v;
                        if (old ^ v) & 0x8000_0000 != 0 { self.flush_tlb(); }
                        if old & 1 == 0 && v & 1 != 0 {
                            // entering protected mode: CPL 0
                            self.cpu.cpl = 0;
                        }
                        if v & 0x8000_0000 != 0 && v & 1 == 0 {
                            return Err(Fault::err(13, 0));
                        }
                    }
                    2 => self.cpu.cr[2] = v,
                    3 => { self.cpu.cr[3] = v; self.flush_tlb(); }
                    4 => self.cpu.cr[4] = v,
                    _ => return Err(Fault::err(13, 0)),
                }
                Ok(())
            }
            0x23 => { // MOV DR, reg
                self.check_priv()?;
                let (reg, _addr, rm, _) = self.decode_modrm(p)?;
                self.cpu.dr[(reg & 7) as usize] = self.cpu.r[rm];
                Ok(())
            }
            0x30 => Ok(()), // WRMSR: ignore (486+; some detection code)
            0x31 => { // RDTSC
                let t = self.cpu.cycles;
                self.cpu.r[0] = t as u32;
                self.cpu.r[2] = (t >> 32) as u32;
                Ok(())
            }
            0x32 => { self.cpu.r[0] = 0; self.cpu.r[2] = 0; self.cpu.r[1] = 0; Ok(()) } // RDMSR
            0x33 => Ok(()), // RDPMC
            0x40..=0x4F => { // CMOV (686; support anyway, compilers may emit)
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                if self.cond(op & 0xF) {
                    let v = self.rm_read(addr, rm, n)?;
                    self.set_reg(reg as usize, n, v);
                }
                Ok(())
            }
            0x80..=0x8F => { // Jcc rel
                let d = if n == 4 { self.fetch(4)? as i32 } else { self.fetch(2)? as i16 as i32 };
                if self.cond(op & 0xF) {
                    self.cpu.eip = self.cpu.eip.wrapping_add(d as u32);
                    if n == 2 { self.cpu.eip &= 0xFFFF; }
                }
                Ok(())
            }
            0x90..=0x9F => { // SETcc
                let (_reg, addr, rm, _) = self.decode_modrm(p)?;
                let v = if self.cond(op & 0xF) { 1 } else { 0 };
                self.rm_write(addr, rm, 1, v)?;
                Ok(())
            }
            0xA0 | 0xA8 => { // PUSH FS/GS
                let idx = if op == 0xA0 { FS } else { GS };
                let v = self.cpu.seg[idx].sel as u32;
                if n == 4 { self.push32(v) } else { self.push16(v as u16) }
            }
            0xA1 | 0xA9 => { // POP FS/GS
                let idx = if op == 0xA1 { FS } else { GS };
                let v = if n == 4 { self.pop32()? as u16 } else { self.pop16()? };
                self.load_seg(idx, v)?;
                Ok(())
            }
            0xA2 => { // CPUID: report 486-ish without FPU/SSE
                match self.cpu.r[0] {
                    0 => {
                        self.cpu.r[0] = 1;
                        self.cpu.r[3] = 0x756E_6547; // "Genu"
                        self.cpu.r[2] = 0x4965_6E69; // "ineI"
                        self.cpu.r[1] = 0x6C65_746E; // "ntel"
                    }
                    1 => {
                        self.cpu.r[0] = 0x0000_0431; // 486 family
                        self.cpu.r[3] = 0; // no FPU, no features claimed
                        self.cpu.r[1] = 0;
                        self.cpu.r[2] = 0;
                    }
                    _ => {
                        self.cpu.r[0] = 0; self.cpu.r[1] = 0;
                        self.cpu.r[2] = 0; self.cpu.r[3] = 0;
                    }
                }
                Ok(())
            }
            0xA3 | 0xAB | 0xB3 | 0xBB => { // BT/BTS/BTR/BTC reg
                let (reg, addr, rm, seg) = self.decode_modrm(p)?;
                let at = self.get_reg(reg as usize, n); let at = if n == 2 { at as u16 as i16 as i32 } else { at as i32 };
                let bits = 8 * n as i32;
                // In memory the number of the bit reaches beyond the word that the address names
                let narrow = self.cpu.seg[CS].big == p.addr_size; let base = self.cpu.seg[seg].base;
                let addr = addr.map(|a| { let ea = a.wrapping_sub(base).wrapping_add((at.div_euclid(bits) * n as i32) as u32); base.wrapping_add(if narrow { ea & 0xFFFF } else { ea }) });
                self.bit_op(op, addr, rm, n, at.rem_euclid(bits) as u32)?;
                Ok(())
            }
            0xA4 | 0xAC => { // SHLD/SHRD imm8
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let count = self.fetch8()? as u32 & 0x1F;
                let a = self.rm_read(addr, rm, n)?;
                let b = self.get_reg(reg as usize, n);
                let r = self.shld_shrd(op == 0xA4, a, b, count, n);
                self.rm_write(addr, rm, n, r)?;
                Ok(())
            }
            0xA5 | 0xAD => { // SHLD/SHRD CL
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let count = self.cpu.reg8(1) as u32 & 0x1F;
                let a = self.rm_read(addr, rm, n)?;
                let b = self.get_reg(reg as usize, n);
                let r = self.shld_shrd(op == 0xA5, a, b, count, n);
                self.rm_write(addr, rm, n, r)?;
                Ok(())
            }
            0xAA => Ok(()), // RSM
            0xAE => { // group 15: FXSAVE etc / LFENCE...
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let _ = (addr, rm);
                match reg {
                    5 | 6 | 7 => Ok(()), // fences
                    _ => Err(Fault::err(6, 0)),
                }
            }
            0xAF => { // IMUL reg, rm
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let a = self.get_reg(reg as usize, n) as i32;
                let b = self.rm_read(addr, rm, n)? as i32;
                let (a, b) = if n == 2 { (a as i16 as i32, b as i16 as i32) } else { (a, b) };
                let r = a as i64 * b as i64;
                self.set_reg(reg as usize, n, r as u32);
                let over = if n == 4 { r != (r as i32) as i64 } else { r != (r as i16) as i64 };
                self.cpu.set_flag(F_CF, over);
                self.cpu.set_flag(F_OF, over);
                self.set_szp(r as u32, n);
                Ok(())
            }
            0xB0 | 0xB1 => { // CMPXCHG
                let sz = if op == 0xB0 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let a = self.get_reg(0, sz);
                let b = self.rm_read(addr, rm, sz)?;
                self.alu(7, a, b, sz);
                if a == b {
                    let v = self.get_reg(reg as usize, sz);
                    self.rm_write(addr, rm, sz, v)?;
                } else {
                    self.set_reg(0, sz, b);
                }
                Ok(())
            }
            0xB2 | 0xB4 | 0xB5 => { // LSS/LFS/LGS
                let (reg, addr, _, _) = self.decode_modrm(p)?;
                let a = addr.ok_or(Fault::err(13, 0))?;
                let off = self.mem_read(a, n)?;
                let sel = self.mem_read(a.wrapping_add(n as u32), 2)? as u16;
                self.set_reg(reg as usize, n, off);
                let idx = match op { 0xB2 => SS, 0xB4 => FS, _ => GS };
                self.load_seg(idx, sel)?;
                if idx == SS { self.cpu.intr_shadow = true; }
                Ok(())
            }
            0xB6 | 0xB7 => { // MOVZX
                let sz = if op == 0xB6 { 1 } else { 2 };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let v = self.rm_read(addr, rm, sz)?;
                self.set_reg(reg as usize, n, v);
                Ok(())
            }
            0xBA => { // group 8 BT/BTS/BTR/BTC imm8
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let bit = self.fetch8()? as u32 & ((8 * n - 1) as u32);
                let sub = match reg { 4 => 0xA3, 5 => 0xAB, 6 => 0xB3, 7 => 0xBB, _ => return Err(Fault::err(6, 0)) };
                self.bit_op(sub, addr, rm, n, bit)?;
                Ok(())
            }
            0xBC | 0xBD => { // BSF/BSR
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let v = self.rm_read(addr, rm, n)?;
                if v == 0 {
                    self.cpu.set_flag(F_ZF, true);
                } else {
                    self.cpu.set_flag(F_ZF, false);
                    let idx = if op == 0xBC {
                        v.trailing_zeros()
                    } else {
                        (8 * n - 1) as u32 - v.leading_zeros() + (32 - 8 * n) as u32 - (32 - 8 * n) as u32
                    };
                    let idx = if op == 0xBD {
                        let bits = 8 * n;
                        (bits - 1 - (v.leading_zeros() as usize - (32 - bits))) as u32
                    } else { idx };
                    self.set_reg(reg as usize, n, idx);
                }
                Ok(())
            }
            0xBE | 0xBF => { // MOVSX
                let sz = if op == 0xBE { 1 } else { 2 };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let v = self.rm_read(addr, rm, sz)? as i32;
                let v = if sz == 1 { v as i8 as i32 } else { v as i16 as i32 };
                self.set_reg(reg as usize, n, v as u32);
                Ok(())
            }
            0xC0 | 0xC1 => { // XADD
                let sz = if op == 0xC0 { 1 } else { n };
                let (reg, addr, rm, _) = self.decode_modrm(p)?;
                let a = self.rm_read(addr, rm, sz)?;
                let b = self.get_reg(reg as usize, sz);
                let r = self.alu(0, a, b, sz);
                self.rm_write(addr, rm, sz, r)?;
                self.set_reg(reg as usize, sz, a);
                Ok(())
            }
            0xC7 => { // group 9 CMPXCHG8B
                let (reg, addr, _rm, _) = self.decode_modrm(p)?;
                if reg == 1 {
                    let a = addr.ok_or(Fault::err(13, 0))?;
                    let lo = self.mem_read(a, 4)?;
                    let hi = self.mem_read(a.wrapping_add(4), 4)?;
                    if lo == self.cpu.r[0] && hi == self.cpu.r[2] {
                        self.cpu.set_flag(F_ZF, true);
                        self.mem_write(a, self.cpu.r[3], 4)?;
                        self.mem_write(a.wrapping_add(4), self.cpu.r[1], 4)?;
                    } else {
                        self.cpu.set_flag(F_ZF, false);
                        self.cpu.r[0] = lo;
                        self.cpu.r[2] = hi;
                    }
                    Ok(())
                } else {
                    Err(Fault::err(6, 0))
                }
            }
            0xC8..=0xCF => { // BSWAP
                let i = (op & 7) as usize;
                self.cpu.r[i] = self.cpu.r[i].swap_bytes();
                Ok(())
            }
            _ => Err(Fault::err(6, 0)),
        }
    }
    fn bit_op(&mut self, op: u8, addr: Option<u32>, rm: usize, n: usize, bit: u32) -> Res<()> {
        let a = self.rm_read(addr, rm, n)?;
        let m = 1u32 << bit;
        self.cpu.set_flag(F_CF, a & m != 0);
        let r = match op {
            0xA3 => a,
            0xAB => a | m,
            0xB3 => a & !m,
            _ => a ^ m,
        };
        if op != 0xA3 {
            self.rm_write(addr, rm, n, r & mask(n))?;
        }
        Ok(())
    }
    fn shld_shrd(&mut self, left: bool, a: u32, b: u32, count: u32, n: usize) -> u32 {
        if count == 0 { return a; }
        let bits = (8 * n) as u32;
        let count = count % 32;
        if count == 0 { return a; }
        let (r, cf) = if n == 2 && count > 16 { // what a 386 does here: the second operand comes in twice
            let (a, b) = ((a & 0xFFFF) as u64, (b & 0xFFFF) as u64);
            if left { let wide = a << 32 | b << 16 | b; ((wide >> (32 - count)) as u32 & 0xFFFF, wide >> (48 - count) & 1 != 0) }
            else { let wide = b << 32 | b << 16 | a; ((wide >> count) as u32 & 0xFFFF, wide >> (count - 1) & 1 != 0) }
        } else if left {
            let wide = ((a as u64) << bits) | (b as u64 & mask(n) as u64);
            let shifted = wide << count;
            ((shifted >> bits) as u32 & mask(n), a >> (bits - count) & 1 != 0)
        } else {
            let wide = ((b as u64 & mask(n) as u64) << bits) | (a as u64 & mask(n) as u64);
            let shifted = wide >> count;
            ((shifted as u32) & mask(n), (wide >> (count - 1)) & 1 != 0)
        };
        self.cpu.set_flag(F_CF, cf);
        self.set_szp(r, n);
        if count == 1 {
            self.cpu.set_flag(F_OF, (r & crate::step::sign_bit(n) != 0) != (a & crate::step::sign_bit(n) != 0));
        }
        r
    }
}
