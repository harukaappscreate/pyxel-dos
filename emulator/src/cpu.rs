// 80386 CPU core: real mode, protected mode, paging, virtual-8086.
// FPU instructions raise #NM (device not available) unless CR0.EM=0 and
// the opcode is a simple ESC which we treat as NOP-with-ModRM-skip when
// CR0.MP/EM allow; FastDoom does not require an FPU.

#[derive(Clone, Copy, Debug)]
pub struct Fault { pub vec: u8, pub err: Option<u32> }
impl Fault {
    pub fn new(vec: u8) -> Self { Fault { vec, err: None } }
    pub fn err(vec: u8, e: u32) -> Self { Fault { vec, err: Some(e) } }
}
pub type Res<T> = Result<T, Fault>;

pub const F_CF: u32 = 1 << 0;
pub const F_PF: u32 = 1 << 2;
pub const F_AF: u32 = 1 << 4;
pub const F_ZF: u32 = 1 << 6;
pub const F_SF: u32 = 1 << 7;
pub const F_TF: u32 = 1 << 8;
pub const F_IF: u32 = 1 << 9;
pub const F_DF: u32 = 1 << 10;
pub const F_OF: u32 = 1 << 11;
pub const F_IOPL: u32 = 3 << 12;
pub const F_NT: u32 = 1 << 14;
pub const F_RF: u32 = 1 << 16;
pub const F_VM: u32 = 1 << 17;

#[derive(Clone, Copy, Default)]
pub struct Seg {
    pub sel: u16,
    pub base: u32,
    pub limit: u32,
    pub access: u8, // descriptor access byte (P|DPL|S|type)
    pub big: bool,  // D/B bit
    pub gran: bool,
}

pub struct Cpu {
    pub r: [u32; 8], // EAX ECX EDX EBX ESP EBP ESI EDI
    pub eip: u32,
    pub eflags: u32,
    pub seg: [Seg; 6], // ES CS SS DS FS GS
    pub cr: [u32; 5],
    pub dr: [u32; 8],
    pub gdtr_base: u32, pub gdtr_limit: u16,
    pub idtr_base: u32, pub idtr_limit: u16,
    pub ldtr: Seg,
    pub tr: Seg,
    pub cpl: u8,
    pub halted: bool,
    pub intr_shadow: bool, // STI / MOV SS shadow
    pub a20: bool,
    pub cycles: u64,
}

pub const ES: usize = 0; pub const CS: usize = 1; pub const SS: usize = 2;
pub const DS: usize = 3; pub const FS: usize = 4; pub const GS: usize = 5;

impl Default for Cpu {
    fn default() -> Self { Self::new() }
}

impl Cpu {
    pub fn new() -> Self {
        let mut c = Cpu {
            r: [0; 8], eip: 0xFFF0, eflags: 0x0002,
            seg: [Seg::default(); 6], cr: [0; 5], dr: [0; 8],
            gdtr_base: 0, gdtr_limit: 0xFFFF,
            idtr_base: 0, idtr_limit: 0x3FF,
            ldtr: Seg::default(), tr: Seg::default(),
            cpl: 0, halted: false, intr_shadow: false, a20: false, cycles: 0,
        };
        c.cr[0] = 0x6000_0010; // CD|NW|ET like a 386 reset (ET=1)
        for i in 0..6 {
            c.seg[i].limit = 0xFFFF;
            c.seg[i].access = 0x93;
        }
        c.seg[CS].sel = 0xF000;
        c.seg[CS].base = 0xF0000;
        c.seg[CS].access = 0x9B;
        c
    }
    pub fn pe(&self) -> bool { self.cr[0] & 1 != 0 }
    pub fn vm(&self) -> bool { self.eflags & F_VM != 0 }
    pub fn iopl(&self) -> u32 { (self.eflags >> 12) & 3 }
    pub fn flag(&self, f: u32) -> bool { self.eflags & f != 0 }
    pub fn set_flag(&mut self, f: u32, v: bool) {
        if v { self.eflags |= f; } else { self.eflags &= !f; }
    }
    pub fn reg8(&self, i: usize) -> u8 {
        if i < 4 { self.r[i] as u8 } else { (self.r[i - 4] >> 8) as u8 }
    }
    pub fn set_reg8(&mut self, i: usize, v: u8) {
        if i < 4 { self.r[i] = (self.r[i] & !0xFF) | v as u32; }
        else { self.r[i - 4] = (self.r[i - 4] & !0xFF00) | ((v as u32) << 8); }
    }
    pub fn sp(&self) -> u32 {
        if self.seg[SS].big { self.r[4] } else { self.r[4] & 0xFFFF }
    }
    pub fn set_sp(&mut self, v: u32) {
        if self.seg[SS].big { self.r[4] = v; }
        else { self.r[4] = (self.r[4] & 0xFFFF_0000) | (v & 0xFFFF); }
    }
}
