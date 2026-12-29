// Main instruction decoder/executor.
use crate::cpu::*;
use crate::exec::Prefix;
use crate::machine::*;

#[inline(always)]
pub fn parity(v: u8) -> bool { v.count_ones() % 2 == 0 }
#[inline(always)]
pub fn mask(n: usize) -> u32 { if n >= 4 { 0xFFFF_FFFF } else { (1u32 << (8 * n)) - 1 } }
#[inline(always)]
pub fn sign_bit(n: usize) -> u32 { 1u32 << (8 * n - 1) }

impl Machine {
    #[inline(always)]
    pub fn set_szp(&mut self, v: u32, n: usize) {
        let v = v & mask(n);
        let bits = if v & sign_bit(n) != 0 { F_SF } else { 0 } | if v == 0 { F_ZF } else { 0 } | if parity(v as u8) { F_PF } else { 0 };
        self.cpu.eflags = self.cpu.eflags & !(F_SF | F_ZF | F_PF) | bits;
    }
    #[inline(always)]
    pub fn alu(&mut self, op: u8, a: u32, b: u32, n: usize) -> u32 {
        let m = mask(n); let s = sign_bit(n);
        let a = a & m; let b = b & m;
        let cf_in = if self.cpu.flag(F_CF) { 1u32 } else { 0 };
        let (res, cf, of, af) = match op {
            0 => { // ADD
                let r = a as u64 + b as u64;
                ((r as u32) & m, r > m as u64, ((a ^ b) & s) == 0 && ((a ^ r as u32) & s) != 0,
                 ((a & 0xF) + (b & 0xF)) > 0xF)
            }
            1 => (a | b, false, false, false), // OR
            2 => { // ADC
                let r = a as u64 + b as u64 + cf_in as u64;
                ((r as u32) & m, r > m as u64, ((a ^ b) & s) == 0 && ((a ^ r as u32) & s) != 0,
                 ((a & 0xF) + (b & 0xF) + cf_in) > 0xF)
            }
            3 => { // SBB
                let r = a as i64 - b as i64 - cf_in as i64;
                ((r as u32) & m, r < 0, ((a ^ b) & s) != 0 && ((a ^ r as u32) & s) != 0,
                 ((a & 0xF) as i32 - (b & 0xF) as i32 - cf_in as i32) < 0)
            }
            4 => (a & b, false, false, false), // AND
            5 | 7 => { // SUB / CMP
                let r = a as i64 - b as i64;
                ((r as u32) & m, r < 0, ((a ^ b) & s) != 0 && ((a ^ r as u32) & s) != 0,
                 ((a & 0xF) as i32 - (b & 0xF) as i32) < 0)
            }
            6 => (a ^ b, false, false, false), // XOR
            _ => (a, false, false, false),
        };
        let bits = if cf { F_CF } else { 0 } | if of { F_OF } else { 0 } | if af { F_AF } else { 0 };
        self.cpu.eflags = self.cpu.eflags & !(F_CF | F_OF | F_AF) | bits;
        self.set_szp(res, n);
        res
    }
    pub fn inc_dec(&mut self, a: u32, n: usize, inc: bool) -> u32 {
        let cf = self.cpu.flag(F_CF);
        let r = if inc { self.alu(0, a, 1, n) } else { self.alu(5, a, 1, n) };
        self.cpu.set_flag(F_CF, cf);
        r
    }
    pub fn shift(&mut self, op: u8, a: u32, count: u32, n: usize) -> u32 {
        let bits = (8 * n) as u32;
        let m = mask(n);
        let a = a & m;
        let count = count & 0x1F;
        if count == 0 { return a; }
        let mut cf = self.cpu.flag(F_CF);
        let res = match op {
            0 => { // ROL
                let c = count % bits;
                let r = if c == 0 { a } else { ((a << c) | (a >> (bits - c))) & m };
                cf = r & 1 != 0; r
            }
            1 => { // ROR
                let c = count % bits;
                let r = if c == 0 { a } else { ((a >> c) | (a << (bits - c))) & m };
                cf = r & sign_bit(n) != 0; r
            }
            2 => { // RCL
                let total = bits + 1;
                let c = count % total;
                let wide = a as u64 | ((cf as u64) << bits);
                let r = if c == 0 { wide } else { ((wide << c) | (wide >> (total - c))) & ((1u64 << total) - 1) };
                cf = (r >> bits) & 1 != 0;
                (r as u32) & m
            }
            3 => { // RCR
                let total = bits + 1;
                let c = count % total;
                let wide = a as u64 | ((cf as u64) << bits);
                let r = if c == 0 { wide } else { ((wide >> c) | (wide << (total - c))) & ((1u64 << total) - 1) };
                cf = (r >> bits) & 1 != 0;
                (r as u32) & m
            }
            4 | 6 => { // SHL/SAL
                if count >= bits { cf = count == bits && a & 1 != 0; 0 }
                else { cf = (a >> (bits - count)) & 1 != 0; (a << count) & m }
            }
            5 => { // SHR
                if count >= bits { cf = count == bits && a & sign_bit(n) != 0; 0 }
                else { cf = (a >> (count - 1)) & 1 != 0; a >> count }
            }
            7 => { // SAR
                let sa = ((a << (32 - bits)) as i32) >> (32 - bits);
                if count >= bits { cf = sa < 0; if sa < 0 { m } else { 0 } }
                else { cf = (sa >> (count - 1)) & 1 != 0; ((sa >> count) as u32) & m }
            }
            _ => a,
        };
        self.cpu.set_flag(F_CF, cf);
        if op >= 4 {
            self.set_szp(res, n);
            self.cpu.set_flag(F_AF, false);
        }
        if count == 1 {
            let of = match op {
                0 | 2 => cf ^ (res & sign_bit(n) != 0),
                1 | 3 => (res & sign_bit(n) != 0) ^ (res & (sign_bit(n) >> 1) != 0),
                4 | 6 => cf ^ (res & sign_bit(n) != 0),
                5 => a & sign_bit(n) != 0,
                7 => false,
                _ => self.cpu.flag(F_OF),
            };
            self.cpu.set_flag(F_OF, of);
        }
        res
    }
    #[inline(always)]
    pub fn cond(&self, cc: u8) -> bool {
        let cf = self.cpu.flag(F_CF); let pf = self.cpu.flag(F_PF);
        let zf = self.cpu.flag(F_ZF); let sf = self.cpu.flag(F_SF);
        let of = self.cpu.flag(F_OF);
        match cc & 0xF {
            0x0 => of, 0x1 => !of, 0x2 => cf, 0x3 => !cf,
            0x4 => zf, 0x5 => !zf, 0x6 => cf || zf, 0x7 => !cf && !zf,
            0x8 => sf, 0x9 => !sf, 0xA => pf, 0xB => !pf,
            0xC => sf != of, 0xD => sf == of,
            0xE => zf || (sf != of), _ => !zf && (sf == of),
        }
    }
    #[inline(always)]
    pub fn get_reg(&self, i: usize, n: usize) -> u32 {
        if n == 1 { self.cpu.reg8(i) as u32 }
        else if n == 2 { self.cpu.r[i] & 0xFFFF }
        else { self.cpu.r[i] }
    }
    #[inline(always)]
    pub fn set_reg(&mut self, i: usize, n: usize, v: u32) {
        if n == 1 { self.cpu.set_reg8(i, v as u8); }
        else if n == 2 { self.cpu.r[i] = (self.cpu.r[i] & 0xFFFF_0000) | (v & 0xFFFF); }
        else { self.cpu.r[i] = v; }
    }

    // ModRM decode: returns (reg field, rm linear address or None if register, rm reg index)
    pub fn decode_modrm(&mut self, p: &Prefix) -> Res<(u8, Option<u32>, usize, usize)> {
        // returns reg, addr, rm_reg, default_seg
        let modrm = self.fetch8()?;
        let md = modrm >> 6;
        let reg = (modrm >> 3) & 7;
        let rm = (modrm & 7) as usize;
        if md == 3 {
            return Ok((reg, None, rm, DS));
        }
        let addr32 = if self.cpu.seg[CS].big { !p.addr_size } else { p.addr_size };
        let mut seg = DS;
        let mut ea: u32;
        if addr32 {
            let mut base_reg: Option<usize> = None;
            let mut index_reg: Option<usize> = None;
            let mut scale = 0u32;
            let mut disp: i32 = 0;
            let mut need_disp32 = false;
            if rm == 4 {
                let sib = self.fetch8()?;
                scale = (sib >> 6) as u32;
                let index = ((sib >> 3) & 7) as usize;
                let base = (sib & 7) as usize;
                let alone = index == 4; // no index: a 386 then scales the base
                if !alone { index_reg = Some(index); }
                if base == 5 && md == 0 {
                    need_disp32 = true;
                } else {
                    if alone && scale > 0 { index_reg = Some(base); } else { base_reg = Some(base); }
                    if base == 4 || base == 5 { seg = SS; }
                }
            } else if rm == 5 && md == 0 {
                need_disp32 = true;
            } else {
                base_reg = Some(rm);
                if rm == 4 || rm == 5 { seg = SS; }
            }
            if md == 1 { disp = self.fetch8()? as i8 as i32; }
            else if md == 2 || need_disp32 { disp = self.fetch(4)? as i32; }
            ea = disp as u32;
            if let Some(b) = base_reg { ea = ea.wrapping_add(self.cpu.r[b]); }
            if let Some(i) = index_reg { ea = ea.wrapping_add(self.cpu.r[i] << scale); }
        } else {
            let mut disp: i32 = 0;
            let r = &self.cpu.r;
            ea = match rm {
                0 => (r[3] & 0xFFFF).wrapping_add(r[6] & 0xFFFF),
                1 => (r[3] & 0xFFFF).wrapping_add(r[7] & 0xFFFF),
                2 => { seg = SS; (r[5] & 0xFFFF).wrapping_add(r[6] & 0xFFFF) }
                3 => { seg = SS; (r[5] & 0xFFFF).wrapping_add(r[7] & 0xFFFF) }
                4 => r[6] & 0xFFFF,
                5 => r[7] & 0xFFFF,
                6 => {
                    if md == 0 { disp = self.fetch(2)? as i16 as i32; 0 }
                    else { seg = SS; r[5] & 0xFFFF }
                }
                _ => r[3] & 0xFFFF,
            };
            if md == 1 { disp = self.fetch8()? as i8 as i32; }
            else if md == 2 { disp = self.fetch(2)? as i16 as i32; }
            ea = ea.wrapping_add(disp as u32) & 0xFFFF;
        }
        let use_seg = p.seg.unwrap_or(seg);
        let linear = self.cpu.seg[use_seg].base.wrapping_add(ea);
        Ok((reg, Some(linear), rm, use_seg))
    }
    #[inline(always)]
    pub fn rm_read(&mut self, addr: Option<u32>, rm: usize, n: usize) -> Res<u32> {
        match addr {
            Some(a) => self.mem_read(a, n),
            None => Ok(self.get_reg(rm, n)),
        }
    }
    #[inline(always)]
    pub fn rm_write(&mut self, addr: Option<u32>, rm: usize, n: usize, v: u32) -> Res<()> {
        match addr {
            Some(a) => self.mem_write(a, v, n),
            None => { self.set_reg(rm, n, v); Ok(()) }
        }
    }
    pub fn op_size(&self, p: &Prefix) -> usize {
        let big = self.cpu.seg[CS].big;
        if big != p.op_size { 4 } else { 2 }
    }
    pub fn check_io(&self) -> Res<()> {
        if self.cpu.pe() && (self.cpu.vm() || self.cpu.cpl > self.cpu.iopl() as u8) {
            // No I/O bitmap support: trap to monitor via #GP(0)
            return Err(Fault::err(13, 0));
        }
        Ok(())
    }
    pub fn check_priv(&self) -> Res<()> {
        if self.cpu.pe() && (self.cpu.vm() || self.cpu.cpl != 0) {
            return Err(Fault::err(13, 0));
        }
        Ok(())
    }
}
