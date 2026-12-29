// Instruction execution.
use crate::cpu::*;
use crate::machine::*;

#[derive(Clone, Copy, Default)]
pub struct Prefix {
    pub op_size: bool, pub addr_size: bool,
    pub seg: Option<usize>, pub rep: u8, // 0 none, 2 REPNZ, 3 REPZ
    pub lock: bool,
}

impl Machine {
    // ---------- memory with paging ----------
    pub fn translate(&mut self, linear: u32, write: bool, user: bool) -> Res<u32> {
        if self.cpu.cr[0] & 0x8000_0000 == 0 {
            return Ok(linear);
        }
        {
            let idx = ((linear >> 12) & 0xFF) as usize;
            let (lp, pp, fl) = self.tlb[idx];
            if lp == (linear & 0xFFFF_F000) {
                if (!write || fl & 1 != 0 || !(user || self.cpu.cr[0] & 0x10000 != 0))
                    && (!user || fl & 2 != 0) {
                    return Ok(pp | (linear & 0xFFF));
                }
            }
        }
        let cr3 = self.cpu.cr[3] & 0xFFFF_F000;
        let pde_addr = cr3 + ((linear >> 22) & 0x3FF) * 4;
        let pde = self.phys_read_n(pde_addr, 4);
        if pde & 1 == 0 {
            self.cpu.cr[2] = linear;
            return Err(Fault::err(14, (write as u32) << 1 | (user as u32) << 2));
        }
        if pde & 2 == 0 && write && (user || self.cpu.cr[0] & 0x10000 != 0) {
            self.cpu.cr[2] = linear;
            return Err(Fault::err(14, 1 | 2 | (user as u32) << 2));
        }
        if pde & 4 == 0 && user {
            self.cpu.cr[2] = linear;
            return Err(Fault::err(14, 1 | (write as u32) << 1 | 4));
        }
        if pde & 0x20 == 0 { self.phys_write_n(pde_addr, pde | 0x20, 4); }
        let pte_addr = (pde & 0xFFFF_F000) + ((linear >> 12) & 0x3FF) * 4;
        let pte = self.phys_read_n(pte_addr, 4);
        if pte & 1 == 0 {
            self.cpu.cr[2] = linear;
            return Err(Fault::err(14, (write as u32) << 1 | (user as u32) << 2));
        }
        if pte & 2 == 0 && write && (user || self.cpu.cr[0] & 0x10000 != 0) {
            self.cpu.cr[2] = linear;
            return Err(Fault::err(14, 1 | 2 | (user as u32) << 2));
        }
        if pte & 4 == 0 && user {
            self.cpu.cr[2] = linear;
            return Err(Fault::err(14, 1 | (write as u32) << 1 | 4));
        }
        let mut npte = pte | 0x20;
        if write { npte |= 0x40; }
        if npte != pte { self.phys_write_n(pte_addr, npte, 4); }
        let idx = ((linear >> 12) & 0xFF) as usize;
        let fl = ((pde & pte & 2) != 0) as u8 | (((pde & pte & 4) != 0) as u8) << 1;
        self.tlb[idx] = (linear & 0xFFFF_F000, pte & 0xFFFF_F000, fl);
        Ok((pte & 0xFFFF_F000) | (linear & 0xFFF))
    }
    #[inline(always)]
    fn user_mode(&self) -> bool { self.cpu.vm() || self.cpu.cpl == 3 }
    #[inline(always)]
    pub fn mem_read(&mut self, linear: u32, n: usize) -> Res<u32> {
        let user = self.user_mode();
        // fast path: no paging
        if self.cpu.cr[0] & 0x8000_0000 == 0 {
            return Ok(self.phys_read_n(linear, n));
        }
        self.mem_read_paged(linear, n, user)
    }
    fn mem_read_paged(&mut self, linear: u32, n: usize, user: bool) -> Res<u32> {
        if (linear & 0xFFF) as usize + n <= 0x1000 {
            let pa = self.translate(linear, false, user)?;
            return Ok(self.phys_read_n(pa, n));
        }
        let mut v = 0u32;
        for i in 0..n {
            let pa = self.translate(linear.wrapping_add(i as u32), false, user)?;
            v |= (self.phys_read(pa) as u32) << (8 * i);
        }
        Ok(v)
    }
    #[inline(always)]
    pub fn mem_write(&mut self, linear: u32, v: u32, n: usize) -> Res<()> {
        let user = self.user_mode();
        if self.cpu.cr[0] & 0x8000_0000 == 0 {
            self.phys_write_n(linear, v, n);
            return Ok(());
        }
        self.mem_write_paged(linear, v, n, user)
    }
    fn mem_write_paged(&mut self, linear: u32, v: u32, n: usize, user: bool) -> Res<()> {
        if (linear & 0xFFF) as usize + n <= 0x1000 {
            let pa = self.translate(linear, true, user)?;
            self.phys_write_n(pa, v, n);
            return Ok(());
        }
        // translate all first to avoid partial writes on fault
        let mut pas = [0u32; 4];
        for i in 0..n {
            pas[i] = self.translate(linear.wrapping_add(i as u32), true, user)?;
        }
        for i in 0..n {
            self.phys_write(pas[i], (v >> (8 * i)) as u8);
        }
        Ok(())
    }
    /// The page that code is read from is remembered, so that most reads need no translation.
    /// Its tag holds the linear page and everything that can change what is there.
    #[inline(always)]
    fn code_tag(&self, lin: u32) -> u32 {
        lin & 0xFFFF_F000 | 4 | (self.user_mode() as u32) << 1 | self.cpu.a20 as u32
    }
    #[inline(always)]
    pub fn fetch8(&mut self) -> Res<u8> {
        let cs = &self.cpu.seg[CS]; let eip = self.cpu.eip;
        let lin = cs.base.wrapping_add(eip);
        if (eip <= cs.limit || !self.cpu.pe() || self.cpu.vm()) && self.code_tag == self.code_tag(lin) {
            let narrow = !cs.big && !self.cpu.pe();
            // SAFETY: code_base + 4096 <= RAM_SIZE, see fetch8_slow
            let v = unsafe { *self.ram.get_unchecked(self.code_base + (lin & 0xFFF) as usize) };
            self.cpu.eip = eip.wrapping_add(1);
            if narrow { self.cpu.eip &= 0xFFFF; }
            return Ok(v);
        }
        self.fetch8_slow()
    }
    fn fetch8_slow(&mut self) -> Res<u8> {
        let v = self.fetch8_old()?;
        let lin = self.cpu.seg[CS].base.wrapping_add(self.cpu.eip).wrapping_sub(1);
        let user = self.user_mode();
        let page = if self.cpu.cr[0] & 0x8000_0000 == 0 { lin } else { self.translate(lin, false, user)? } & 0xFFFF_F000;
        let page = if self.cpu.a20 { page } else { page & !0x10_0000 };
        if (page < 0xA0000 || page >= 0x100000) && (page as usize) + 4096 <= RAM_SIZE {
            self.code_tag = self.code_tag(lin); self.code_base = page as usize;
        }
        Ok(v)
    }
    fn fetch8_old(&mut self) -> Res<u8> {
        let cs = self.cpu.seg[CS];
        if !self.cpu.vm() && self.cpu.pe() && self.cpu.eip > cs.limit {
            return Err(Fault::err(13, 0));
        }
        let lin = cs.base.wrapping_add(self.cpu.eip);
        let v = self.mem_read(lin, 1)? as u8;
        self.cpu.eip = self.cpu.eip.wrapping_add(1);
        if !cs.big && !self.cpu.pe() { self.cpu.eip &= 0xFFFF; }
        Ok(v)
    }
    #[inline(always)]
    pub fn fetch(&mut self, n: usize) -> Res<u32> {
        let cs = &self.cpu.seg[CS]; let eip = self.cpu.eip; let lin = cs.base.wrapping_add(eip);
        if cs.big && eip.wrapping_add(4) <= cs.limit && lin & 0xFFF <= 0xFFC && self.code_tag == self.code_tag(lin) {
            // SAFETY: as in fetch8, and all 4 bytes lie in the page
            let v = unsafe { (self.ram.as_ptr().add(self.code_base + (lin & 0xFFF) as usize) as *const u32).read_unaligned() };
            self.cpu.eip = eip.wrapping_add(n as u32);
            return Ok(match n { 1 => v & 0xFF, 2 => v & 0xFFFF, _ => v });
        }
        let mut v = 0u32;
        for i in 0..n { v |= (self.fetch8()? as u32) << (8 * i); }
        Ok(v)
    }
    pub fn push(&mut self, v: u32, n: usize) -> Res<()> {
        let ss = self.cpu.seg[SS];
        let sp = self.cpu.sp().wrapping_sub(n as u32);
        let sp = if ss.big { sp } else { sp & 0xFFFF };
        self.cpu.set_sp(sp);
        let lin = ss.base.wrapping_add(sp);
        self.mem_write(lin, v, n)
    }
    pub fn pop(&mut self, n: usize) -> Res<u32> {
        let ss = self.cpu.seg[SS];
        let sp = self.cpu.sp();
        let lin = ss.base.wrapping_add(sp);
        let v = self.mem_read(lin, n)?;
        let nsp = sp.wrapping_add(n as u32);
        self.cpu.set_sp(if ss.big { nsp } else { nsp & 0xFFFF });
        Ok(v)
    }
    pub fn push16(&mut self, v: u16) -> Res<()> { self.push(v as u32, 2) }
    pub fn pop16(&mut self) -> Res<u16> { Ok(self.pop(2)? as u16) }
    pub fn push32(&mut self, v: u32) -> Res<()> { self.push(v, 4) }
    pub fn pop32(&mut self) -> Res<u32> { self.pop(4) }

    // ---------- descriptors ----------
    pub fn read_descriptor(&mut self, sel: u16) -> Res<(u32, u32, u8, bool)> {
        // returns base, limit, access, big
        let idx = (sel >> 3) as u32;
        let (base, limit) = if sel & 4 != 0 {
            (self.cpu.ldtr.base, self.cpu.ldtr.limit)
        } else {
            (self.cpu.gdtr_base, self.cpu.gdtr_limit as u32)
        };
        if idx * 8 + 7 > limit {
            return Err(Fault::err(13, (sel & 0xFFFC) as u32));
        }
        let addr = base.wrapping_add(idx * 8);
        let lo = self.mem_read(addr, 4)?;
        let hi = self.mem_read(addr.wrapping_add(4), 4)?;
        let mut lim = (lo & 0xFFFF) | ((hi & 0x000F_0000));
        let gran = hi & 0x0080_0000 != 0;
        if gran { lim = (lim << 12) | 0xFFF; }
        let base_addr = ((lo >> 16) & 0xFFFF) | ((hi & 0xFF) << 16) | (hi & 0xFF00_0000);
        let access = (hi >> 8) as u8;
        let big = hi & 0x0040_0000 != 0;
        Ok((base_addr, lim, access, big))
    }
    pub fn load_seg(&mut self, idx: usize, sel: u16) -> Res<()> {
        if !self.cpu.pe() || self.cpu.vm() {
            self.cpu.seg[idx].sel = sel;
            self.cpu.seg[idx].base = (sel as u32) << 4;
            self.cpu.seg[idx].limit = 0xFFFF;
            self.cpu.seg[idx].big = false;
            self.cpu.seg[idx].access = if idx == CS { 0x9B } else { 0x93 };
            return Ok(());
        }
        if sel & 0xFFFC == 0 {
            if idx == SS || idx == CS {
                return Err(Fault::err(13, 0));
            }
            self.cpu.seg[idx] = Seg { sel, base: 0, limit: 0, access: 0, big: false, gran: false };
            return Ok(());
        }
        let (base, limit, access, big) = self.read_descriptor(sel)?;
        if access & 0x80 == 0 {
            let vec = if idx == SS { 12 } else { 11 };
            return Err(Fault::err(vec, (sel & 0xFFFC) as u32));
        }
        // type checks (permissive on DPL to avoid false faults, strict on kind)
        let typ = access & 0x1F;
        if access & 0x10 == 0 {
            // system segment: only LDT/TSS via LLDT/LTR handled elsewhere
            return Err(Fault::err(13, (sel & 0xFFFC) as u32));
        }
        let is_code = typ & 0x08 != 0;
        if idx == CS && !is_code {
            return Err(Fault::err(13, (sel & 0xFFFC) as u32));
        }
        if idx == SS && (is_code || typ & 0x02 == 0) {
            return Err(Fault::err(13, (sel & 0xFFFC) as u32));
        }
        self.cpu.seg[idx] = Seg { sel, base, limit, access, big, gran: false };
        Ok(())
    }
    fn set_accessed(&mut self, sel: u16) {
        if !self.cpu.pe() || sel & 0xFFFC == 0 { return; }
        let idx = (sel >> 3) as u32;
        let base = if sel & 4 != 0 { self.cpu.ldtr.base } else { self.cpu.gdtr_base };
        let addr = base.wrapping_add(idx * 8 + 5);
        if let Ok(v) = self.mem_read(addr, 1) {
            let _ = self.mem_write(addr, v | 1, 1);
        }
    }

    // ---------- interrupts / exceptions ----------
    pub fn interrupt(&mut self, vec: u8, err: Option<u32>, is_hw: bool) -> Res<()> {
        if !self.cpu.pe() || self.cpu.vm() {
            // real mode / V86 with IOPL=3 handled by caller for V86 monitor;
            // here: if VM and IOPL<3, #GP(0)
            if self.cpu.vm() && self.cpu.iopl() < 3 && !is_hw {
                return Err(Fault::err(13, 0));
            }
            if self.cpu.vm() && is_hw {
                // hardware interrupt in V86 goes through protected IDT
                return self.interrupt_protected(vec, err);
            }
            let addr = (vec as u32) * 4;
            let new_ip = self.mem_read(addr, 2)?;
            let new_cs = self.mem_read(addr + 2, 2)? as u16;
            self.push16(self.cpu.eflags as u16)?;
            self.cpu.set_flag(F_IF, false);
            self.cpu.set_flag(F_TF, false);
            self.push16(self.cpu.seg[CS].sel)?;
            self.push16(self.cpu.eip as u16)?;
            self.load_seg(CS, new_cs)?;
            self.cpu.eip = new_ip;
            self.cpu.halted = false;
            return Ok(());
        }
        self.interrupt_protected(vec, err)
    }
    fn interrupt_protected(&mut self, vec: u8, err: Option<u32>) -> Res<()> {
        let idx = vec as u32;
        if idx * 8 + 7 > self.cpu.idtr_limit as u32 {
            return Err(Fault::err(13, (vec as u32) << 3 | 2));
        }
        let addr = self.cpu.idtr_base.wrapping_add(idx * 8);
        let lo = self.mem_read(addr, 4)?;
        let hi = self.mem_read(addr.wrapping_add(4), 4)?;
        let sel = (lo >> 16) as u16;
        let offset = (lo & 0xFFFF) | (hi & 0xFFFF_0000);
        let access = (hi >> 8) as u8;
        let gate_type = access & 0x0F;
        if access & 0x80 == 0 {
            return Err(Fault::err(11, (vec as u32) << 3 | 2));
        }
        let old_cs = self.cpu.seg[CS].sel;
        let old_eip = self.cpu.eip;
        let old_flags = self.cpu.eflags;
        let old_ss = self.cpu.seg[SS].sel;
        let old_esp = self.cpu.r[4];
        let (cbase, clim, caccess, cbig) = self.read_descriptor(sel)?;
        if caccess & 0x80 == 0 {
            return Err(Fault::err(11, (sel & 0xFFFC) as u32));
        }
        let target_dpl = (caccess >> 5) & 3;
        let conforming = caccess & 0x04 != 0;
        let new_cpl = if conforming { self.cpu.cpl } else { target_dpl };
        let from_vm = self.cpu.vm();
        if new_cpl < self.cpu.cpl || from_vm {
            // stack switch via TSS
            let tss = self.cpu.tr.base;
            let esp_off = 4 + (new_cpl as u32) * 8;
            let new_esp = self.mem_read(tss + esp_off, 4)?;
            let new_ss = self.mem_read(tss + esp_off + 4, 2)? as u16;
            self.load_seg(SS, new_ss)?;
            self.cpu.r[4] = new_esp;
            if from_vm {
                for s in [GS, FS, DS, ES] {
                    self.push32(self.cpu.seg[s].sel as u32)?;
                }
            }
            self.push32(old_ss as u32)?;
            self.push32(old_esp)?;
        }
        self.push32(old_flags)?;
        self.push32(old_cs as u32)?;
        self.push32(old_eip)?;
        if let Some(e) = err {
            self.push32(e)?;
        }
        if gate_type == 0x0E {
            self.cpu.set_flag(F_IF, false);
        }
        self.cpu.set_flag(F_TF, false);
        self.cpu.set_flag(F_NT, false);
        self.cpu.set_flag(F_VM, false);
        self.cpu.seg[CS] = Seg { sel, base: cbase, limit: clim, access: caccess, big: cbig, gran: false };
        self.cpu.cpl = new_cpl;
        self.cpu.eip = offset;
        self.cpu.halted = false;
        Ok(())
    }
    pub fn deliver_fault(&mut self, f: Fault) {
        // try to deliver; on double fault, reset-ish halt
        let saved_eip = self.cpu.eip;
        match self.interrupt(f.vec, f.err, false) {
            Ok(()) => {}
            Err(_) => {
                if f.vec != 8 {
                    self.cpu.eip = saved_eip;
                    if self.interrupt(8, Some(0), false).is_err() {
                        self.cpu.halted = true;
                        self.debug_log.push("triple fault".into());
                    }
                } else {
                    self.cpu.halted = true;
                    self.debug_log.push("double fault delivery failed".into());
                }
            }
        }
    }
}
