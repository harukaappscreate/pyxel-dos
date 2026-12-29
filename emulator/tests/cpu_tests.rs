// CPU tests: hand-assembled snippets run in real mode (and one protected
// mode switch). Each program ends with HLT; results checked in registers.
use pyxel_dos_emu::Machine;

fn run(code: &[u8], steps: usize) -> Machine {
    let mut m = Machine::new();
    // load at 0000:7C00, jump there via boot stub bypass: set state directly
    for (i, b) in code.iter().enumerate() { m.ram[0x7C00 + i] = *b; }
    m.cpu.seg[1].sel = 0; m.cpu.seg[1].base = 0;
    m.cpu.eip = 0x7C00;
    m.cpu.r[4] = 0x7C00;
    m.cpu.eflags = 0x0002;
    for _ in 0..steps {
        match m.step() {
            Ok(()) => {}
            Err(f) => m.deliver_fault(f),
        }
        if m.cpu.halted { break; }
    }
    m
}

#[test]
fn alu_and_flags() {
    // mov ax, 0x7FFF; add ax, 1; hlt  -> AX=0x8000 OF=1 SF=1
    let m = run(&[0xB8, 0xFF, 0x7F, 0x83, 0xC0, 0x01, 0xF4], 10);
    assert_eq!(m.cpu.r[0] & 0xFFFF, 0x8000);
    assert!(m.cpu.eflags & (1 << 11) != 0);
}

#[test]
fn mul_div() {
    // mov ax, 1000; mov bx, 7; mul bx; mov cx, ax; mov ax, 100; xor dx,dx; div bx; hlt
    let code = [0xB8, 0xE8, 0x03, 0xBB, 0x07, 0x00, 0xF7, 0xE3, 0x89, 0xC1,
                0xB8, 0x64, 0x00, 0x31, 0xD2, 0xF7, 0xF3, 0xF4];
    let m = run(&code, 20);
    assert_eq!(m.cpu.r[1] & 0xFFFF, 7000);
    assert_eq!(m.cpu.r[0] & 0xFFFF, 14);
    assert_eq!(m.cpu.r[2] & 0xFFFF, 2);
}

#[test]
fn string_movsb() {
    // cld; mov si, 0x7C20; mov di, 0x8000; mov cx, 4; rep movsb; hlt; data at 7C20
    let mut code = vec![0xFC, 0xBE, 0x20, 0x7C, 0xBF, 0x00, 0x80, 0xB9, 0x04, 0x00, 0xF3, 0xA4, 0xF4];
    code.resize(0x20, 0x90);
    code.extend_from_slice(b"DOOM");
    let m = run(&code, 30);
    assert_eq!(&m.ram[0x8000..0x8004], b"DOOM");
}

#[test]
fn shifts_and_bsr() {
    // mov eax, 0x80000000 (66 B8 ..); shr eax, 4 (66 C1 E8 04); bsr ecx, eax (66 0F BD C8); hlt
    let code = [0x66, 0xB8, 0x00, 0x00, 0x00, 0x80, 0x66, 0xC1, 0xE8, 0x04,
                0x66, 0x0F, 0xBD, 0xC8, 0xF4];
    let m = run(&code, 20);
    assert_eq!(m.cpu.r[0], 0x0800_0000);
    assert_eq!(m.cpu.r[1], 27);
}

#[test]
fn protected_mode_flat() {
    // Build GDT at 0x8000: null, code flat, data flat; lgdt; mov eax,cr0; or eax,1;
    // mov cr0,eax; jmp far 08:7Cxx; then 32-bit: mov ax,0x10; mov ds,ax; mov eax,[0x100000]; hlt
    // We hand-assemble with a small builder.
    let mut code: Vec<u8> = Vec::new();
    // cli
    code.push(0xFA);
    // mov word [0x8000], 0 ... simpler: write GDT via immediate stores is long;
    // instead the test pre-writes GDT into RAM and code only does lgdt etc.
    // lgdt [0x7C40]  (0F 01 16 40 7C)
    code.extend([0x0F, 0x01, 0x16, 0x40, 0x7C]);
    // mov eax, cr0 (0F 20 C0); or al,1 (0C 01); mov cr0, eax (0F 22 C0)
    code.extend([0x0F, 0x20, 0xC0, 0x0C, 0x01, 0x0F, 0x22, 0xC0]);
    // jmp far 0008:00007C20 (66 EA 20 7C 00 00 08 00)
    code.extend([0x66, 0xEA, 0x20, 0x7C, 0x00, 0x00, 0x08, 0x00]);
    code.resize(0x20, 0x90);
    // 32-bit code at 7C20:
    // mov ax, 0x10 (66 B8 10 00); mov ds, ax (8E D8); mov ss, ax (8E D0)
    // mov esp, 0x90000 (BC 00 00 09 00)
    // mov eax, [0x100000] (A1 00 00 10 00); inc eax (40); mov [0x100000], eax (A3 ..)
    // hlt (F4)
    code.extend([0x66, 0xB8, 0x10, 0x00, 0x8E, 0xD8, 0x8E, 0xD0,
                 0xBC, 0x00, 0x00, 0x09, 0x00,
                 0xA1, 0x00, 0x00, 0x10, 0x00, 0x40,
                 0xA3, 0x00, 0x00, 0x10, 0x00, 0xF4]);
    code.resize(0x40, 0x90);
    // GDTR at 7C40: limit 0x17, base 0x8000
    code.extend([0x17, 0x00, 0x00, 0x80, 0x00, 0x00]);
    let mut m = Machine::new();
    for (i, b) in code.iter().enumerate() { m.ram[0x7C00 + i] = *b; }
    // GDT at 0x8000
    let gdt: [[u8; 8]; 3] = [
        [0; 8],
        [0xFF, 0xFF, 0x00, 0x00, 0x00, 0x9A, 0xCF, 0x00], // code flat 4GB
        [0xFF, 0xFF, 0x00, 0x00, 0x00, 0x92, 0xCF, 0x00], // data flat
    ];
    for (i, e) in gdt.iter().enumerate() {
        m.ram[0x8000 + i * 8..0x8000 + i * 8 + 8].copy_from_slice(e);
    }
    m.ram[0x100000] = 41;
    m.cpu.a20 = true;
    m.cpu.seg[1].sel = 0; m.cpu.seg[1].base = 0;
    m.cpu.eip = 0x7C00;
    m.cpu.r[4] = 0x7C00;
    m.cpu.eflags = 0x0002;
    for _ in 0..50 {
        match m.step() { Ok(()) => {} Err(f) => m.deliver_fault(f) }
        if m.cpu.halted { break; }
    }
    assert!(m.cpu.pe());
    assert_eq!(m.cpu.r[0], 42);
    assert_eq!(m.ram[0x100000], 42);
}

#[test]
fn paging_identity() {
    // Enable paging with identity map for first 4MB, then read/write.
    // Pre-write page directory at 0x10000, page table at 0x11000.
    let mut code: Vec<u8> = Vec::new();
    code.push(0xFA);
    code.extend([0x0F, 0x01, 0x16, 0x60, 0x7C]); // lgdt
    code.extend([0x0F, 0x20, 0xC0, 0x0C, 0x01, 0x0F, 0x22, 0xC0]); // PE
    code.extend([0x66, 0xEA, 0x20, 0x7C, 0x00, 0x00, 0x08, 0x00]); // jmp far
    code.resize(0x20, 0x90);
    // 32-bit: mov ax,10; mov ds,ax; mov ss,ax; mov esp,90000
    code.extend([0x66, 0xB8, 0x10, 0x00, 0x8E, 0xD8, 0x8E, 0xD0, 0xBC, 0x00, 0x00, 0x09, 0x00]);
    // mov eax, 0x10000 (B8 00 00 01 00); mov cr3, eax (0F 22 D8)
    code.extend([0xB8, 0x00, 0x00, 0x01, 0x00, 0x0F, 0x22, 0xD8]);
    // mov eax, cr0; or eax, 0x80000000 (0D 00 00 00 80); mov cr0, eax
    code.extend([0x0F, 0x20, 0xC0, 0x0D, 0x00, 0x00, 0x00, 0x80, 0x0F, 0x22, 0xC0]);
    // mov eax, [0x200000]; inc eax; mov [0x200000], eax; hlt
    code.extend([0xA1, 0x00, 0x00, 0x20, 0x00, 0x40, 0xA3, 0x00, 0x00, 0x20, 0x00, 0xF4]);
    code.resize(0x60, 0x90);
    code.extend([0x17, 0x00, 0x00, 0x80, 0x00, 0x00]);
    let mut m = Machine::new();
    for (i, b) in code.iter().enumerate() { m.ram[0x7C00 + i] = *b; }
    let gdt: [[u8; 8]; 3] = [
        [0; 8],
        [0xFF, 0xFF, 0x00, 0x00, 0x00, 0x9A, 0xCF, 0x00],
        [0xFF, 0xFF, 0x00, 0x00, 0x00, 0x92, 0xCF, 0x00],
    ];
    for (i, e) in gdt.iter().enumerate() {
        m.ram[0x8000 + i * 8..0x8000 + i * 8 + 8].copy_from_slice(e);
    }
    // page directory: entry0 -> table 0x11000 present rw user; entry1 (4MB) same table? use second table 0x12000 identity 4-8MB
    let pd = 0x10000usize;
    m.ram[pd..pd + 4].copy_from_slice(&(0x11000u32 | 7).to_le_bytes());
    m.ram[pd + 4..pd + 8].copy_from_slice(&(0x12000u32 | 7).to_le_bytes());
    for i in 0..1024 {
        let pte = ((i as u32) << 12) | 7;
        m.ram[0x11000 + i * 4..0x11000 + i * 4 + 4].copy_from_slice(&pte.to_le_bytes());
        let pte2 = (((i + 1024) as u32) << 12) | 7;
        m.ram[0x12000 + i * 4..0x12000 + i * 4 + 4].copy_from_slice(&pte2.to_le_bytes());
    }
    m.ram[0x200000] = 7;
    m.cpu.a20 = true;
    m.cpu.seg[1].sel = 0; m.cpu.seg[1].base = 0;
    m.cpu.eip = 0x7C00;
    m.cpu.r[4] = 0x7C00;
    m.cpu.eflags = 0x0002;
    for _ in 0..60 {
        match m.step() { Ok(()) => {} Err(f) => m.deliver_fault(f) }
        if m.cpu.halted { break; }
    }
    assert_eq!(m.cpu.r[0], 8);
}

#[test]
fn daa_bcd() {
    // mov al, 0x15; add al, 0x27; daa; hlt -> 0x42
    let m = run(&[0xB0, 0x15, 0x04, 0x27, 0x27, 0xF4], 10);
    assert_eq!(m.cpu.r[0] & 0xFF, 0x42);
}

#[test]
fn imul_idiv() {
    // mov eax,-6; mov ebx,7; imul ebx; mov ecx,eax; mov eax,-100; cdq; mov ebx,7; idiv ebx; hlt
    let code = [0x66, 0xB8, 0xFA, 0xFF, 0xFF, 0xFF, 0x66, 0xBB, 0x07, 0x00, 0x00, 0x00,
                0x66, 0xF7, 0xEB, 0x66, 0x89, 0xC1,
                0x66, 0xB8, 0x9C, 0xFF, 0xFF, 0xFF, 0x66, 0x99, 0x66, 0xF7, 0xFB, 0xF4];
    let m = run(&code, 30);
    assert_eq!(m.cpu.r[1] as i32, -42);
    assert_eq!(m.cpu.r[0] as i32, -14);
    assert_eq!(m.cpu.r[2] as i32, -2);
}

#[test]
fn call_ret_and_setcc() {
    // call +3; hlt; nop; mov ax,5; cmp ax,5; sete bl; ret
    let code = [0xE8, 0x02, 0x00, 0xF4, 0x90, 0xB8, 0x05, 0x00, 0x83, 0xF8, 0x05,
                0x0F, 0x94, 0xC3, 0xC3];
    let m = run(&code, 30);
    assert_eq!(m.cpu.r[3] & 0xFF, 1);
    assert!(m.cpu.halted);
}

#[test]
fn bt_and_bswap() {
    // mov eax,0x12345678; bswap eax; mov ebx,8; bt eax,ebx; hlt (bit8 of 0x78563412 = 0)
    // then bts eax,ebx -> bit set; check in second run variant below via CF only
    let code = [0x66, 0xB8, 0x78, 0x56, 0x34, 0x12, 0x66, 0x0F, 0xC8,
                0x66, 0xBB, 0x08, 0x00, 0x00, 0x00, 0x66, 0x0F, 0xA3, 0xD8, 0xF4];
    let m = run(&code, 30);
    assert_eq!(m.cpu.r[0], 0x7856_3412);
    assert_eq!(m.cpu.eflags & 1, 0);
}

#[test]
fn timer_interrupts_come_at_the_rate_that_was_set() {
    for (control, name) in [(0x36u8, "square wave"), (0x34, "rate generator")] {
        let mut m = Machine::new();
        m.io_write(0x43, control);
        for b in 11932u16.to_le_bytes() { m.io_write(0x40, b); } // 1193182 / 11932 = 100 in a second
        let mut seen = 0;
        for _ in 0..2000 { m.tick(500); if m.pic_m.irr & 1 != 0 { seen += 1; m.pic_m.irr &= !1; } }
        assert!((99..=101).contains(&seen), "{name}: {seen} in a second");
    }
}
