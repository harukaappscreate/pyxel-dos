// Self-written BIOS (HLE): ROM stubs contain F1 <id> CF; the F1 opcode
// traps into this module, which performs the service and then IRETs.
// This is original code written for this project.
use crate::cpu::*;
use crate::machine::*;

pub fn install(m: &mut Machine) {
    // ROM stubs at F000:1000 + vec*16
    for vec in 0..256usize {
        let off = 0x1000 + vec * 16;
        m.rom[off] = 0xF1;
        m.rom[off + 1] = vec as u8;
        m.rom[off + 2] = 0xCF; // IRET (not reached; handler IRETs)
        // IVT
        m.ram[vec * 4] = (off & 0xFF) as u8;
        m.ram[vec * 4 + 1] = (off >> 8) as u8;
        m.ram[vec * 4 + 2] = 0x00;
        m.ram[vec * 4 + 3] = 0xF0;
    }
    // reset vector F000:FFF0 -> far jump to F000:E000
    m.rom[0xFFF0] = 0xEA;
    m.rom[0xFFF1] = 0x00; m.rom[0xFFF2] = 0xE0;
    m.rom[0xFFF3] = 0x00; m.rom[0xFFF4] = 0xF0;
    // boot stub at E000
    m.rom[0xE000] = 0xF1;
    m.rom[0xE001] = 0xFE;
    m.rom[0xE002] = 0xCF;
    // BIOS date and model
    let date = b"12/29/26";
    m.rom[0xFFF5..0xFFFD].copy_from_slice(date);
    m.rom[0xFFFE] = 0xFC; // AT model
    m.rom[0xFFFF] = 0x00;
    // floppy parameter table at F000:EFC7 (INT 1Eh points here by default
    // through IVT stub override below)
    let fpt: [u8; 11] = [0xDF, 0x02, 0x25, 0x02, 0x12, 0x1B, 0xFF, 0x54, 0xF6, 0x0F, 0x08];
    m.rom[0xEFC7..0xEFC7 + 11].copy_from_slice(&fpt);
    // INT 15h AH=C0 configuration table at F000:E6F5 (in ROM, read-only)
    let cfg: [u8; 10] = [8, 0, 0xFC, 0x00, 0x01, 0x70, 0, 0, 0, 0];
    m.rom[0xE6F5..0xE6F5 + 10].copy_from_slice(&cfg);
    // hard-disk parameter table at F000:E6E0 (INT 41h points here)
    let mut hdpt = [0u8; 16];
    hdpt[0] = 100; hdpt[2] = 16; hdpt[8] = 0xC0; hdpt[12] = 100; hdpt[14] = 63;
    m.rom[0xE6E0..0xE6E0 + 16].copy_from_slice(&hdpt);
    m.ram[0x41 * 4] = 0xE0; m.ram[0x41 * 4 + 1] = 0xE6;
    m.ram[0x41 * 4 + 2] = 0x00; m.ram[0x41 * 4 + 3] = 0xF0;
    m.ram[0x1E * 4] = 0xC7; m.ram[0x1E * 4 + 1] = 0xEF;
    m.ram[0x1E * 4 + 2] = 0x00; m.ram[0x1E * 4 + 3] = 0xF0;
    setup_bda(m);
}

pub fn setup_bda(m: &mut Machine) {
    let bda = 0x400usize;
    let w = |m: &mut Machine, off: usize, v: u16| {
        m.ram[bda + off] = v as u8;
        m.ram[bda + off + 1] = (v >> 8) as u8;
    };
    w(m, 0x00, 0x03F8); // COM1
    w(m, 0x08, 0x03BC); // LPT1
    w(m, 0x0E, 0x9FC0); // EBDA segment
    w(m, 0x10, 0x0021); // equipment: 1 floppy, 80x25 color
    m.ram[bda + 0x13] = 0x80; m.ram[bda + 0x14] = 0x02; // 640K
    m.ram[bda + 0x15] = 0; // manufacturing test
    w(m, 0x1A, 0x001E); // kbd head
    w(m, 0x1C, 0x001E); // kbd tail
    w(m, 0x80, 0x001E); // kbd buffer start
    w(m, 0x82, 0x003E); // kbd buffer end
    m.ram[bda + 0x49] = 3; // video mode
    w(m, 0x4A, 80); // columns
    w(m, 0x4C, 0x1000); // page size
    w(m, 0x4E, 0); // page offset
    for i in 0..8 {
        w(m, 0x50 + i * 2, 0);
    }
    w(m, 0x60, 0x0607); // cursor shape
    m.ram[bda + 0x62] = 0; // active page
    w(m, 0x63, 0x03D4); // CRTC port
    m.ram[bda + 0x65] = 0x29; // mode register
    m.ram[bda + 0x66] = 0x30; // palette
    // timer tick 0x46C
    for i in 0..4 { m.ram[bda + 0x6C + i] = 0; }
    m.ram[bda + 0x70] = 0;
    m.ram[bda + 0x71] = 0; // break flag
    w(m, 0x72, 0x1234); // warm boot flag
    m.ram[bda + 0x74] = 0; // last disk status
    m.ram[bda + 0x75] = 1; // number of hard disks
    m.ram[bda + 0x84] = 24; // rows-1
    w(m, 0x85, 16); // char height
    m.ram[bda + 0x87] = 0x60; // video options
    m.ram[bda + 0x88] = 0x09;
    m.ram[bda + 0x89] = 0;
    m.ram[bda + 0x8A] = 0;
    // EBDA
    let ebda = 0x9FC00usize;
    m.ram[ebda] = 1; // size in KB
}

fn bda_w(m: &Machine, off: usize) -> u16 {
    let a = 0x400 + off;
    m.ram[a] as u16 | ((m.ram[a + 1] as u16) << 8)
}
fn set_bda_w(m: &mut Machine, off: usize, v: u16) {
    let a = 0x400 + off;
    m.ram[a] = v as u8;
    m.ram[a + 1] = (v >> 8) as u8;
}

pub fn hle_trap(m: &mut Machine) -> Res<()> {
    // EIP points just after F1; next byte is service id in ROM
    let id = m.fetch8()?;
    m.last_bios_service = id as u32;
    if id == 0xFE {
        return boot(m);
    }
    let vec = id;
    let result = service(m, vec);
    match result {
        Ok(true) => {
            // perform IRET (real-mode frame)
            let ip = m.pop16()?;
            let cs = m.pop16()?;
            let fl = m.pop16()?;
            m.load_seg(CS, cs)?;
            m.cpu.eip = ip as u32;
            // preserve flags set by service (CF/ZF), restore others
            let svc_flags = m.cpu.eflags & (F_CF | F_ZF | F_SF | F_PF | F_OF | F_AF);
            m.cpu.eflags = (m.cpu.eflags & 0xFFFF_0000) | (fl as u32) | 2;
            m.cpu.eflags = (m.cpu.eflags & !(F_CF | F_ZF | F_SF | F_PF | F_OF | F_AF)) | svc_flags;
            Ok(())
        }
        Ok(false) => {
            // wait: rewind to stub start and halt until interrupt
            m.cpu.eip = m.cpu.eip.wrapping_sub(2);
            m.cpu.set_flag(F_IF, true);
            m.cpu.halted = true;
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn boot(m: &mut Machine) -> Res<()> {
    setup_bda(m);
    m.ram[0x475] = if m.disk.is_empty() { 0 } else { 1 };
    // PIT channel 0: mode 3, reload 0 (18.2 Hz)
    m.io_write(0x43, 0x36);
    m.io_write(0x40, 0);
    m.io_write(0x40, 0);
    // PIC init: master base 8, slave base 0x70, cascade IRQ2
    m.io_write(0x20, 0x11); m.io_write(0x21, 0x08); m.io_write(0x21, 0x04); m.io_write(0x21, 0x01);
    m.io_write(0xA0, 0x11); m.io_write(0xA1, 0x70); m.io_write(0xA1, 0x02); m.io_write(0xA1, 0x01);
    m.io_write(0x21, 0xF8); // unmask timer, keyboard, cascade
    m.io_write(0xA1, 0xFF);
    // keyboard enable
    m.io_write(0x64, 0xAE);
    // video mode 3
    set_video_mode(m, 3);
    m.cpu.eflags = 0x0202; // IF=1
    // load boot sector
    let (drive, img) = if !m.disk.is_empty() {
        (0x80u8, m.disk.clone())
    } else {
        (0x00u8, m.floppy.clone())
    };
    if img.len() >= 512 {
        for i in 0..512 {
            m.ram[0x7C00 + i] = img[i];
        }
    }
    m.cpu.r[2] = drive as u32; // DL
    m.cpu.r[0] = 0;
    m.cpu.r[3] = 0;
    for s in [ES, SS, DS, FS, GS] {
        m.load_seg(s, 0)?;
    }
    m.cpu.r[4] = 0x7C00;
    m.load_seg(CS, 0)?;
    m.cpu.eip = 0x7C00;
    m.debug_log.push(format!("boot drive {:02X}", drive));
    Ok(())
}

fn service(m: &mut Machine, vec: u8) -> Res<bool> {
    if cfg!(not(target_arch = "wasm32")) && std::env::var("EMU_SVC").is_ok() && vec >= 0x10 {
        eprintln!("SVC {:02X} AX={:04X} BX={:04X} CX={:04X} DX={:04X} DS={:04X} SI={:04X} ES={:04X} DI={:04X}", vec, m.cpu.r[0]&0xFFFF, m.cpu.r[3]&0xFFFF, m.cpu.r[1]&0xFFFF, m.cpu.r[2]&0xFFFF, m.cpu.seg[3].sel, m.cpu.r[6]&0xFFFF, m.cpu.seg[0].sel, m.cpu.r[7]&0xFFFF);
    }
    match vec {
        0x08 => { // IRQ0 timer
            let tick = u32::from_le_bytes([
                m.ram[0x46C], m.ram[0x46D], m.ram[0x46E], m.ram[0x46F],
            ]).wrapping_add(1);
            m.ram[0x46C..0x470].copy_from_slice(&tick.to_le_bytes());
            m.bios_tick = tick;
            m.io_write(0x20, 0x20);
            Ok(true)
        }
        0x09 => { // IRQ1 keyboard
            let code = m.io_read(0x60);
            kbd_irq(m, code);
            m.io_write(0x20, 0x20);
            Ok(true)
        }
        0x0A..=0x0F => { m.io_write(0x20, 0x20); Ok(true) }
        0x70..=0x77 => {
            m.io_write(0xA0, 0x20);
            m.io_write(0x20, 0x20);
            Ok(true)
        }
        0x10 => { int10(m); Ok(true) }
        0x11 => {
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | bda_w(m, 0x10) as u32;
            Ok(true)
        }
        0x12 => {
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | 640;
            Ok(true)
        }
        0x13 => { int13(m); Ok(true) }
        0x14 => { // serial: report timeout / no modem
            let ah = (m.cpu.r[0] >> 8) as u8;
            if ah == 3 {
                m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | 0x0060;
            } else {
                m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | 0x8000;
            }
            Ok(true)
        }
        0x15 => { int15(m); Ok(true) }
        0x16 => int16(m),
        0x17 => { m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | 0x9000; Ok(true) }
        0x18 | 0x19 => {
            m.reboot_requested = true;
            boot(m)?;
            Ok(false)
        }
        0x1A => { int1a(m); Ok(true) }
        0x1C => Ok(true), // user timer tick
        0x33 => { int33(m); Ok(true) }
        _ => Ok(true),
    }
}

// ---------------- mouse ----------------
// MOUSE.COM on the disk points interrupt 33h here. The part of a mouse driver that a game needs: is there one, and how far has it moved. The page sends its button as a key
fn int33(m: &mut Machine) {
    let moved;
    let answers: &[(usize, u32)] = match m.cpu.r[0] & 0xFFFF {
        0x00 | 0x21 => { m.mouse = [0; 2]; &[(0, 0xFFFF), (3, 2)] } // there is a mouse with two buttons
        0x03 => &[(3, 0), (1, 320), (2, 100)],                      // no button is down, the pointer rests in the middle
        0x0B => {
            let step = m.mouse.map(|v| v.clamp(-0x8000, 0x7FFF));
            m.mouse = [m.mouse[0] - step[0], m.mouse[1] - step[1]];
            moved = [(1, step[0] as u32), (2, step[1] as u32)];
            &moved
        }
        _ => &[],
    };
    for &(r, v) in answers { m.cpu.r[r] = (m.cpu.r[r] & 0xFFFF_0000) | (v & 0xFFFF); }
}

// ---------------- keyboard ----------------
const SCAN_ASCII: &[u8] = b"\x00\x1B1234567890-=\x08\tqwertyuiop[]\r\x00asdfghjkl;'`\x00\\zxcvbnm,./\x00*\x00 ";
const SCAN_ASCII_SHIFT: &[u8] = b"\x00\x1B!@#$%^&*()_+\x08\tQWERTYUIOP{}\r\x00ASDFGHJKL:\"~\x00|ZXCVBNM<>?\x00*\x00 ";

fn kbd_irq(m: &mut Machine, code: u8) {
    // shift state in BDA 0x417
    let mut shift = m.ram[0x417];
    match code {
        0x2A => { shift |= 0x02; m.ram[0x417] = shift; return; }
        0x36 => { shift |= 0x01; m.ram[0x417] = shift; return; }
        0xAA => { shift &= !0x02; m.ram[0x417] = shift; return; }
        0xB6 => { shift &= !0x01; m.ram[0x417] = shift; return; }
        0x1D => { shift |= 0x04; m.ram[0x417] = shift; return; }
        0x9D => { shift &= !0x04; m.ram[0x417] = shift; return; }
        0x38 => { shift |= 0x08; m.ram[0x417] = shift; return; }
        0xB8 => { shift &= !0x08; m.ram[0x417] = shift; return; }
        0x3A => { shift ^= 0x40; m.ram[0x417] = shift; return; }
        0xE0 => { m.extended_shift = 1; return; }
        _ => {}
    }
    if code & 0x80 != 0 {
        m.extended_shift = 0;
        return; // break codes not buffered
    }
    let ctrl = shift & 0x04 != 0;
    let alt = shift & 0x08 != 0;
    let shifted = shift & 0x03 != 0;
    let caps = shift & 0x40 != 0;
    let mut ascii = 0u8;
    let mut scan = code;
    if m.extended_shift == 1 {
        // extended keys: scan code with E0 prefix semantics for INT16 AH=10
        scan = code;
        ascii = match code {
            0x1C => b'\r',
            0x35 => b'/',
            _ => 0,
        };
        m.extended_shift = 0;
        push_key(m, scan, ascii, true);
        return;
    }
    if (code as usize) < SCAN_ASCII.len() {
        ascii = if shifted { SCAN_ASCII_SHIFT[code as usize] } else { SCAN_ASCII[code as usize] };
        if caps && ascii.is_ascii_alphabetic() {
            ascii = if shifted { ascii.to_ascii_lowercase() } else { ascii.to_ascii_uppercase() };
        }
    }
    // function keys / arrows: ascii 0
    if (0x3B..=0x44).contains(&code) || (0x47..=0x53).contains(&code) {
        ascii = 0;
    }
    if ctrl && ascii != 0 {
        if ascii.is_ascii_alphabetic() {
            ascii = ascii.to_ascii_uppercase() - b'A' + 1;
        } else if ascii == b'[' { ascii = 0x1B; }
        else if ascii == b']' { ascii = 0x1D; }
        else if ascii == b'\\' { ascii = 0x1C; }
    }
    if alt {
        ascii = 0;
    }
    push_key(m, scan, ascii, false);
}

fn push_key(m: &mut Machine, scan: u8, ascii: u8, _ext: bool) {
    let head = bda_w(m, 0x1A);
    let tail = bda_w(m, 0x1C);
    let next = if tail >= 0x3C { 0x1E } else { tail + 2 };
    if next == head { return; } // full
    let addr = 0x400 + tail as usize;
    m.ram[addr] = ascii;
    m.ram[addr + 1] = scan;
    set_bda_w(m, 0x1C, next);
}
fn pop_key(m: &mut Machine) -> Option<(u8, u8)> {
    let head = bda_w(m, 0x1A);
    let tail = bda_w(m, 0x1C);
    if head == tail { return None; }
    let addr = 0x400 + head as usize;
    let ascii = m.ram[addr];
    let scan = m.ram[addr + 1];
    let next = if head >= 0x3C { 0x1E } else { head + 2 };
    set_bda_w(m, 0x1A, next);
    Some((scan, ascii))
}
fn peek_key(m: &Machine) -> Option<(u8, u8)> {
    let head = bda_w(m, 0x1A);
    let tail = bda_w(m, 0x1C);
    if head == tail { return None; }
    let addr = 0x400 + head as usize;
    Some((m.ram[addr + 1], m.ram[addr]))
}

fn int16(m: &mut Machine) -> Res<bool> {
    let ah = (m.cpu.r[0] >> 8) as u8;
    match ah {
        0x00 | 0x10 => {
            match pop_key(m) {
                Some((scan, ascii)) => {
                    let al = if ah == 0x00 && ascii == 0xE0 { 0 } else { ascii };
                    m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | ((scan as u32) << 8) | al as u32;
                    Ok(true)
                }
                None => Ok(false), // wait
            }
        }
        0x01 | 0x11 => {
            match peek_key(m) {
                Some((scan, ascii)) => {
                    m.cpu.set_flag(F_ZF, false);
                    m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | ((scan as u32) << 8) | ascii as u32;
                }
                None => m.cpu.set_flag(F_ZF, true),
            }
            Ok(true)
        }
        0x02 => {
            let v = m.ram[0x417];
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_FF00) | v as u32;
            Ok(true)
        }
        0x12 => {
            let v = m.ram[0x417] as u32 | ((m.ram[0x418] as u32) << 8);
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | v;
            Ok(true)
        }
        0x03 => Ok(true), // typematic
        0x05 => { // store keystroke CX
            let scan = (m.cpu.r[1] >> 8) as u8;
            let ascii = m.cpu.r[1] as u8;
            push_key(m, scan, ascii, false);
            m.cpu.r[0] &= 0xFFFF_FF00;
            Ok(true)
        }
        _ => Ok(true),
    }
}

// ---------------- video ----------------
pub fn set_video_mode(m: &mut Machine, mode: u8) {
    let clear = mode & 0x80 == 0;
    let mode = mode & 0x7F;
    m.ram[0x449] = mode;
    if mode == 0x13 {
        m.vga_mode13 = true;
        m.vga_text = false;
        m.seq[4] = 0x0E; // chain4
        m.gc[5] = 0x40;
        m.gc[6] = 0x05;
        if clear {
            for i in 0..0x10000 { m.vga_mem[i] = 0; }
        }
        m.init_dac_default_pub();
    } else if mode <= 3 || mode == 7 {
        m.vga_mode13 = false;
        m.vga_text = true;
        m.seq[4] = 0x02;
        m.gc[5] = 0x10;
        m.gc[6] = 0x0E;
        set_bda_w(m, 0x4A, if mode <= 1 { 40 } else { 80 });
        if clear {
            for i in 0..0x8000 {
                m.vga_mem[0x20000 + i] = if i % 2 == 0 { b' ' } else { 0x07 };
            }
        }
        m.text_cursor = (0, 0);
        for i in 0..8 { set_bda_w(m, 0x50 + i * 2, 0); }
    } else {
        // graphics modes 0Dh-12h: planar, approximate
        m.vga_mode13 = false;
        m.vga_text = false;
        m.seq[4] = 0x06;
        m.gc[5] = 0x00;
        m.gc[6] = 0x05;
        if clear {
            for i in 0..0x40000 { m.vga_mem[i] = 0; }
        }
        m.init_dac_default_pub();
    }
    m.video_page = 0;
    m.ram[0x462] = 0;
}

fn cursor_pos(m: &Machine, page: u8) -> (u8, u8) {
    let v = bda_w(m, 0x50 + (page as usize & 7) * 2);
    ((v & 0xFF) as u8, (v >> 8) as u8) // col, row
}
fn set_cursor(m: &mut Machine, page: u8, col: u8, row: u8) {
    set_bda_w(m, 0x50 + (page as usize & 7) * 2, (col as u16) | ((row as u16) << 8));
    if page == m.video_page {
        m.text_cursor = (col, row);
    }
}
fn text_cols(m: &Machine) -> usize { bda_w(m, 0x4A) as usize }
fn text_rows(m: &Machine) -> usize { m.ram[0x484] as usize + 1 }

fn scroll_text(m: &mut Machine, lines: i32, attr: u8, top: u8, left: u8, bottom: u8, right: u8) {
    let cols = text_cols(m);
    let page_off = m.video_page as usize * 0x1000;
    let get = |m: &Machine, r: usize, c: usize| -> (u8, u8) {
        let a = 0x20000 + page_off + (r * cols + c) * 2;
        (m.vga_mem[a], m.vga_mem[a + 1])
    };
    if lines == 0 {
        for r in top..=bottom {
            for c in left..=right {
                let a = 0x20000 + page_off + (r as usize * cols + c as usize) * 2;
                m.vga_mem[a] = b' ';
                m.vga_mem[a + 1] = attr;
            }
        }
        return;
    }
    if lines > 0 {
        for r in top..=bottom {
            for c in left..=right {
                let src = r as i32 + lines;
                let (ch, at) = if src <= bottom as i32 {
                    get(m, src as usize, c as usize)
                } else { (b' ', attr) };
                let a = 0x20000 + page_off + (r as usize * cols + c as usize) * 2;
                m.vga_mem[a] = ch;
                m.vga_mem[a + 1] = at;
            }
        }
    } else {
        for r in (top..=bottom).rev() {
            for c in left..=right {
                let src = r as i32 + lines;
                let (ch, at) = if src >= top as i32 {
                    get(m, src as usize, c as usize)
                } else { (b' ', attr) };
                let a = 0x20000 + page_off + (r as usize * cols + c as usize) * 2;
                m.vga_mem[a] = ch;
                m.vga_mem[a + 1] = at;
            }
        }
    }
}

fn teletype(m: &mut Machine, ch: u8, page: u8, attr: u8) {
    let cols = text_cols(m);
    let rows = text_rows(m);
    let (mut col, mut row) = cursor_pos(m, page);
    match ch {
        b'\r' => col = 0,
        b'\n' => row += 1,
        0x08 => { if col > 0 { col -= 1; } }
        0x07 => {} // bell: speaker handled elsewhere; ignore
        b'\t' => {
            let next = ((col / 8) + 1) * 8;
            let spaces = next - col;
            for _ in 0..spaces { teletype(m, b' ', page, attr); }
            return;
        }
        _ => {
            if m.vga_text {
                let page_off = page as usize * 0x1000;
                let a = 0x20000 + page_off + (row as usize * cols + col as usize) * 2;
                if a + 1 < m.vga_mem.len() {
                    m.vga_mem[a] = ch;
                    // teletype in text mode keeps existing attribute
                    let _ = attr;
                }
            } else if m.vga_mode13 {
                // crude 8x8 font rendering not implemented for graphics
                // teletype; DOS programs use mode 13h directly.
            }
            col += 1;
            if col as usize >= cols {
                col = 0;
                row += 1;
            }
        }
    }
    if row as usize >= rows {
        scroll_text(m, 1, 0x07, 0, 0, (rows - 1) as u8, (cols - 1) as u8);
        row = (rows - 1) as u8;
    }
    set_cursor(m, page, col, row);
}

fn int10(m: &mut Machine) {
    if cfg!(not(target_arch = "wasm32")) && std::env::var("EMU_DEBUG").is_ok() { eprintln!("INT10 AH={:02X} AL={:02X}", (m.cpu.r[0]>>8) as u8, m.cpu.r[0] as u8); }
    let ah = (m.cpu.r[0] >> 8) as u8;
    let al = m.cpu.r[0] as u8;
    match ah {
        0x00 => set_video_mode(m, al),
        0x01 => set_bda_w(m, 0x60, m.cpu.r[1] as u16),
        0x02 => {
            let page = (m.cpu.r[3] >> 8) as u8;
            let row = (m.cpu.r[2] >> 8) as u8;
            let col = m.cpu.r[2] as u8;
            set_cursor(m, page, col, row);
        }
        0x03 => {
            let page = (m.cpu.r[3] >> 8) as u8;
            let (col, row) = cursor_pos(m, page);
            m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_0000) | ((row as u32) << 8) | col as u32;
            let shape = bda_w(m, 0x60);
            m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | shape as u32;
        }
        0x05 => {
            m.video_page = al & 7;
            m.ram[0x462] = m.video_page;
            set_bda_w(m, 0x4E, (m.video_page as u16) * 0x1000);
        }
        0x06 | 0x07 => {
            let lines = if ah == 0x06 { al as i32 } else { -(al as i32) };
            let attr = (m.cpu.r[3] >> 8) as u8;
            let top = (m.cpu.r[1] >> 8) as u8;
            let left = m.cpu.r[1] as u8;
            let bottom = (m.cpu.r[2] >> 8) as u8;
            let right = m.cpu.r[2] as u8;
            scroll_text(m, lines, attr, top, left, bottom, right);
        }
        0x08 => {
            let page = (m.cpu.r[3] >> 8) as u8;
            let (col, row) = cursor_pos(m, page);
            let cols = text_cols(m);
            let a = 0x20000 + page as usize * 0x1000 + (row as usize * cols + col as usize) * 2;
            let ch = m.vga_mem.get(a).copied().unwrap_or(b' ');
            let at = m.vga_mem.get(a + 1).copied().unwrap_or(0x07);
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | ((at as u32) << 8) | ch as u32;
        }
        0x09 | 0x0A => {
            let page = (m.cpu.r[3] >> 8) as u8;
            let attr = m.cpu.r[3] as u8;
            let count = m.cpu.r[1] & 0xFFFF;
            let (col, row) = cursor_pos(m, page);
            let cols = text_cols(m);
            for i in 0..count {
                let pos = row as usize * cols + col as usize + i as usize;
                let a = 0x20000 + page as usize * 0x1000 + pos * 2;
                if a + 1 < m.vga_mem.len() {
                    m.vga_mem[a] = al;
                    if ah == 0x09 { m.vga_mem[a + 1] = attr; }
                }
            }
        }
        0x0B => {} // palette/background
        0x0C => { // write pixel
            let page = (m.cpu.r[3] >> 8) as u8;
            let _ = page;
            let x = m.cpu.r[1] & 0xFFFF;
            let y = m.cpu.r[2] & 0xFFFF;
            if m.vga_mode13 && x < 320 && y < 200 {
                m.vga_mem[(y * 320 + x) as usize] = al;
            }
        }
        0x0D => {
            let x = m.cpu.r[1] & 0xFFFF;
            let y = m.cpu.r[2] & 0xFFFF;
            let v = if m.vga_mode13 && x < 320 && y < 200 {
                m.vga_mem[(y * 320 + x) as usize]
            } else { 0 };
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_FF00) | v as u32;
        }
        0x0E => {
            let page = (m.cpu.r[3] >> 8) as u8;
            let attr = m.cpu.r[3] as u8;
            teletype(m, al, page, attr);
        }
        0x0F => {
            let cols = text_cols(m) as u32;
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | (cols << 8) | m.ram[0x449] as u32;
            m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_00FF) | ((m.video_page as u32) << 8);
        }
        0x10 => {
            match al {
                0x10 => { // set one DAC register: BX=index, DH=R CH=G CL=B
                    let idx = (m.cpu.r[3] & 0xFF) as usize;
                    m.dac_pal[idx] = [
                        (m.cpu.r[2] >> 8) as u8 & 0x3F,
                        (m.cpu.r[1] >> 8) as u8 & 0x3F,
                        m.cpu.r[1] as u8 & 0x3F,
                    ];
                }
                0x12 => { // set block: BX=start CX=count ES:DX
                    let start = (m.cpu.r[3] & 0xFFFF) as usize;
                    let count = (m.cpu.r[1] & 0xFFFF) as usize;
                    let lin = m.cpu.seg[ES].base.wrapping_add(m.cpu.r[2] & 0xFFFF);
                    for i in 0..count {
                        if start + i < 256 {
                            for c in 0..3 {
                                if let Ok(v) = m.mem_read(lin.wrapping_add((i * 3 + c) as u32), 1) {
                                    m.dac_pal[start + i][c] = (v as u8) & 0x3F;
                                }
                            }
                        }
                    }
                }
                0x15 => {
                    let idx = (m.cpu.r[3] & 0xFF) as usize;
                    let [r, g, b] = m.dac_pal[idx];
                    m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_00FF) | ((r as u32) << 8);
                    m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | ((g as u32) << 8) | b as u32;
                }
                0x17 => {
                    let start = (m.cpu.r[3] & 0xFFFF) as usize;
                    let count = (m.cpu.r[1] & 0xFFFF) as usize;
                    let lin = m.cpu.seg[ES].base.wrapping_add(m.cpu.r[2] & 0xFFFF);
                    for i in 0..count {
                        if start + i < 256 {
                            for c in 0..3 {
                                let _ = m.mem_write(lin.wrapping_add((i * 3 + c) as u32), m.dac_pal[start + i][c] as u32, 1);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        0x11 => {
            // font info: return 8x16, 256 chars
            if al == 0x30 {
                m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | 16;
                m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_00FF) | (24 << 8);
            }
        }
        0x12 => {
            m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_0000) | 0x0003; // 256K VGA
        }
        0x13 => { // write string ES:BP, CX count, DH/DL pos, BL attr, AL mode
            let count = m.cpu.r[1] & 0xFFFF;
            let row = (m.cpu.r[2] >> 8) as u8;
            let col = m.cpu.r[2] as u8;
            let page = (m.cpu.r[3] >> 8) as u8;
            let attr = m.cpu.r[3] as u8;
            set_cursor(m, page, col, row);
            let lin = m.cpu.seg[ES].base.wrapping_add(m.cpu.r[5] & 0xFFFF);
            let with_attr = al & 2 != 0;
            for i in 0..count {
                let off = if with_attr { i * 2 } else { i };
                if let Ok(ch) = m.mem_read(lin.wrapping_add(off), 1) {
                    let a = if with_attr {
                        m.mem_read(lin.wrapping_add(off + 1), 1).unwrap_or(attr as u32) as u8
                    } else { attr };
                    if with_attr {
                        let (c, r) = cursor_pos(m, page);
                        let cols = text_cols(m);
                        let pos = 0x20000 + page as usize * 0x1000 + (r as usize * cols + c as usize) * 2;
                        if pos + 1 < m.vga_mem.len() {
                            m.vga_mem[pos] = ch as u8;
                            m.vga_mem[pos + 1] = a;
                        }
                        // advance
                        let mut nc = c + 1;
                        let mut nr = r;
                        if nc as usize >= cols { nc = 0; nr += 1; }
                        set_cursor(m, page, nc, nr);
                    } else {
                        teletype(m, ch as u8, page, a);
                    }
                }
            }
        }
        0x1A => {
            if al == 0 {
                m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_FF00) | 0x1A;
                m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_0000) | 0x0008; // VGA color
            }
        }
        0x4F => {
            // VESA not supported
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | 0x014F;
        }
        _ => {}
    }
}

// ---------------- disk ----------------
fn disk_geometry(m: &Machine, drive: u8) -> (u32, u32, u32, usize) {
    // cyl, heads, spt, bytes
    if drive & 0x80 != 0 {
        let total_sectors = (m.disk.len() / 512) as u32;
        let heads = 16u32;
        let spt = 63u32;
        let cyl = (total_sectors / (heads * spt)).max(1);
        (cyl, heads, spt, m.disk.len())
    } else {
        (80, 2, 18, m.floppy.len())
    }
}
fn int13(m: &mut Machine) {
    if cfg!(not(target_arch = "wasm32")) && std::env::var("EMU_DEBUG").is_ok() { let sp = m.cpu.seg[2].base.wrapping_add(m.cpu.r[4]&0xFFFF); let rip = m.phys_read_n(sp,2); let rcs = m.phys_read_n(sp.wrapping_add(2),2); eprintln!("INT13 AH={:02X} AL={:02X} CX={:04X} DX={:04X} ES:BX={:04X}:{:04X} ret={:04X}:{:04X}", (m.cpu.r[0]>>8) as u8, m.cpu.r[0] as u8, m.cpu.r[1]&0xFFFF, m.cpu.r[2]&0xFFFF, m.cpu.seg[0].sel, m.cpu.r[3]&0xFFFF, rcs, rip); }
    let ah = (m.cpu.r[0] >> 8) as u8;
    let drive = m.cpu.r[2] as u8;
    let set_status = |m: &mut Machine, status: u8| {
        m.ram[0x474] = status;
        m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | ((status as u32) << 8);
        m.cpu.set_flag(F_CF, status != 0);
    };
    match ah {
        0x00 => set_status(m, 0),
        0x01 => {
            let s = m.ram[0x474];
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | ((s as u32) << 8);
            m.cpu.set_flag(F_CF, s != 0);
        }
        0x02 | 0x03 | 0x04 => {
            let count = m.cpu.r[0] as u8 as usize;
            let cyl = ((m.cpu.r[1] >> 8) as u8 as u32) | (((m.cpu.r[1] & 0xC0) as u32) << 2);
            let sec = (m.cpu.r[1] & 0x3F) as u32;
            let head = (m.cpu.r[2] >> 8) as u8 as u32;
            let (cyls, heads, spt, _bytes) = disk_geometry(m, drive);
            let _ = cyls;
            if sec == 0 || sec > spt || head >= heads {
                set_status(m, 0x04);
                return;
            }
            let lba = ((cyl * heads + head) * spt + (sec - 1)) as usize;
            let lin = m.cpu.seg[ES].base.wrapping_add(m.cpu.r[3] & 0xFFFF);
            let img_len = if drive & 0x80 != 0 { m.disk.len() } else { m.floppy.len() };
            if (lba + count) * 512 > img_len && ah != 0x04 {
                // allow partial? report error like real BIOS
                if lba * 512 >= img_len {
                    set_status(m, 0x04);
                    return;
                }
            }
            for i in 0..count * 512 {
                let pos = lba * 512 + i;
                if ah == 0x02 {
                    let v = if drive & 0x80 != 0 {
                        m.disk.get(pos).copied().unwrap_or(0)
                    } else {
                        m.floppy.get(pos).copied().unwrap_or(0)
                    };
                    let _ = m.mem_write(lin.wrapping_add(i as u32), v as u32, 1);
                } else if ah == 0x03 {
                    if let Ok(v) = m.mem_read(lin.wrapping_add(i as u32), 1) {
                        if drive & 0x80 != 0 {
                            if pos < m.disk.len() { m.disk[pos] = v as u8; m.disk_dirty = true; }
                        } else if pos < m.floppy.len() {
                            m.floppy[pos] = v as u8;
                        }
                    }
                }
            }
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | count as u32;
            set_status(m, 0);
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | count as u32;
        }
        0x05 => set_status(m, 0), // format track: pretend ok
        0x08 => {
            if (drive & 0x80 != 0 && m.disk.is_empty()) || (drive & 0x80 == 0 && m.floppy.is_empty()) {
                set_status(m, 0x07);
                return;
            }
            let (cyl, heads, spt, _) = disk_geometry(m, drive);
            let max_cyl = cyl.saturating_sub(1).min(1023);
            let ch = (max_cyl & 0xFF) as u32;
            let cl = (spt & 0x3F) | (((max_cyl >> 2) & 0xC0) as u32);
            m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | (ch << 8) | cl;
            let n_drives = if drive & 0x80 != 0 { 1 } else { 1 };
            m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_0000) | (((heads - 1) as u32) << 8) | n_drives;
            m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_0000) | if drive & 0x80 != 0 { 47 } else { 4 }; // BL: 4=1.44M floppy
            if drive & 0x80 == 0 {
                // ES:DI parameter table is defined for floppies only;
                // DOS relies on DI surviving for hard disks.
                m.cpu.seg[ES].sel = 0xF000;
                m.cpu.seg[ES].base = 0xF0000;
                m.cpu.r[7] = (m.cpu.r[7] & 0xFFFF_0000) | 0xEFC7;
            }
            set_status(m, 0);
        }
        0x15 => {
            if (drive & 0x80 != 0 && m.disk.is_empty()) || (drive & 0x80 == 0 && m.floppy.is_empty()) {
                m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF);
                m.cpu.set_flag(F_CF, true);
                return;
            }
            let (cyl, heads, spt, _) = disk_geometry(m, drive);
            let total = cyl * heads * spt;
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | (if drive & 0x80 != 0 { 0x0300 } else { 0x0100 });
            if drive & 0x80 != 0 {
                // CX:DX = sector count is defined for hard disks only;
                // DOS relies on DL (drive) surviving for floppies.
                m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | ((total >> 16) & 0xFFFF);
                m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_0000) | (total & 0xFFFF);
            }
            m.cpu.set_flag(F_CF, false);
        }
        0x16 => { // change line status
            set_status(m, 0);
        }
        0x17 | 0x18 => set_status(m, 0),
        0x41 => { // extensions check
            if drive & 0x80 != 0 && m.disk.is_empty() {
                set_status(m, 0x01);
            } else if m.cpu.r[3] & 0xFFFF == 0x55AA {
                m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_0000) | 0xAA55;
                m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | 0x2100;
                m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | 0x0001;
                m.cpu.set_flag(F_CF, false);
            } else {
                set_status(m, 0x01);
            }
        }
        0x42 | 0x43 => { // extended read/write, DS:SI packet
            let lin = m.cpu.seg[DS].base.wrapping_add(m.cpu.r[6] & 0xFFFF);
            let count = m.mem_read(lin.wrapping_add(2), 2).unwrap_or(0) as usize;
            let buf_off = m.mem_read(lin.wrapping_add(4), 2).unwrap_or(0);
            let buf_seg = m.mem_read(lin.wrapping_add(6), 2).unwrap_or(0) as u16;
            let lba_lo = m.mem_read(lin.wrapping_add(8), 4).unwrap_or(0) as usize;
            let buf_lin = (buf_seg as u32) * 16 + buf_off;
            for i in 0..count * 512 {
                let pos = lba_lo * 512 + i;
                if ah == 0x42 {
                    let v = m.disk.get(pos).copied().unwrap_or(0);
                    let _ = m.mem_write(buf_lin.wrapping_add(i as u32), v as u32, 1);
                } else if let Ok(v) = m.mem_read(buf_lin.wrapping_add(i as u32), 1) {
                    if pos < m.disk.len() { m.disk[pos] = v as u8; m.disk_dirty = true; }
                }
            }
            set_status(m, 0);
        }
        0x48 => { // extended drive params ES:SI
            let lin = m.cpu.seg[ES].base.wrapping_add(m.cpu.r[6] & 0xFFFF);
            let (cyl, heads, spt, _) = disk_geometry(m, drive);
            let total = (cyl * heads * spt) as u64;
            let _ = m.mem_write(lin, 0x1A, 2);
            let _ = m.mem_write(lin.wrapping_add(2), 0, 2);
            let _ = m.mem_write(lin.wrapping_add(4), cyl, 4);
            let _ = m.mem_write(lin.wrapping_add(8), heads, 4);
            let _ = m.mem_write(lin.wrapping_add(12), spt, 4);
            let _ = m.mem_write(lin.wrapping_add(16), total as u32, 4);
            let _ = m.mem_write(lin.wrapping_add(20), (total >> 32) as u32, 4);
            let _ = m.mem_write(lin.wrapping_add(24), 512, 2);
            set_status(m, 0);
        }
        _ => set_status(m, 0x01),
    }
}

// ---------------- system ----------------
fn int15(m: &mut Machine) {
    let ah = (m.cpu.r[0] >> 8) as u8;
    let ax = m.cpu.r[0] & 0xFFFF;
    match ah {
        0x88 => {
            let kb = ((RAM_SIZE - 1024 * 1024) / 1024).min(0xFC00) as u32;
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | kb;
            m.cpu.set_flag(F_CF, false);
        }
        0x86 => { m.cpu.set_flag(F_CF, false); } // wait: return immediately
        0x87 => { // move block: not implemented, report error
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | 0x0100;
            m.cpu.set_flag(F_CF, true);
        }
        0xC0 => { // get configuration: ES:BX -> ROM table (do not write guest mem)
            m.cpu.seg[ES].sel = 0xF000;
            m.cpu.seg[ES].base = 0xF0000;
            m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_0000) | 0xE6F5;
            m.cpu.r[0] &= 0xFFFF_00FF;
            m.cpu.set_flag(F_CF, false);
        }
        0x24 => { // A20 control
            match m.cpu.r[0] as u8 {
                0x00 => { m.cpu.a20 = false; m.cpu.set_flag(F_CF, false); }
                0x01 => { m.cpu.a20 = true; m.cpu.set_flag(F_CF, false); }
                0x02 => {
                    m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_FF00) | if m.cpu.a20 { 1 } else { 0 };
                    m.cpu.set_flag(F_CF, false);
                }
                0x03 => {
                    m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_0000) | 0x0003;
                    m.cpu.set_flag(F_CF, false);
                }
                _ => m.cpu.set_flag(F_CF, true),
            }
            m.cpu.r[0] &= 0xFFFF_00FF;
        }
        0xE8 => {
            if ax == 0xE801 {
                let kb1 = 15 * 1024u32; // 1-16MB
                let kb2 = ((RAM_SIZE / 1024).saturating_sub(16 * 1024) / 64) as u32;
                m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_0000) | kb1;
                m.cpu.r[3] = (m.cpu.r[3] & 0xFFFF_0000) | kb2;
                m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | kb1;
                m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_0000) | kb2;
                m.cpu.set_flag(F_CF, false);
            } else if ax == 0xE820 {
                // memory map, ES:DI, EBX continuation
                let lin = m.cpu.seg[ES].base.wrapping_add(m.cpu.r[7] & 0xFFFF);
                let idx = m.cpu.r[3];
                let entries: [(u64, u64, u32); 3] = [
                    (0, 0x9FC00, 1),
                    (0x100000, (RAM_SIZE - 0x100000) as u64, 1),
                    (0xF0000, 0x10000, 2),
                ];
                if (idx as usize) < entries.len() {
                    let (base, len, typ) = entries[idx as usize];
                    let _ = m.mem_write(lin, base as u32, 4);
                    let _ = m.mem_write(lin.wrapping_add(4), (base >> 32) as u32, 4);
                    let _ = m.mem_write(lin.wrapping_add(8), len as u32, 4);
                    let _ = m.mem_write(lin.wrapping_add(12), (len >> 32) as u32, 4);
                    let _ = m.mem_write(lin.wrapping_add(16), typ, 4);
                    m.cpu.r[0] = 0x534D_4150; // SMAP
                    m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | 20;
                    m.cpu.r[3] = idx + 1;
                    if idx + 1 >= entries.len() as u32 { m.cpu.r[3] = 0; }
                    m.cpu.set_flag(F_CF, false);
                } else {
                    m.cpu.set_flag(F_CF, true);
                }
            } else {
                m.cpu.set_flag(F_CF, true);
            }
        }
        0x53 => { // APM: not present
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | 0x8600;
            m.cpu.set_flag(F_CF, true);
        }
        0x4F => { // keyboard intercept: pass through
            m.cpu.set_flag(F_CF, true);
        }
        _ => {
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | 0x8600;
            m.cpu.set_flag(F_CF, true);
        }
    }
}

fn int1a(m: &mut Machine) {
    let ah = (m.cpu.r[0] >> 8) as u8;
    match ah {
        0x00 => {
            let tick = u32::from_le_bytes([m.ram[0x46C], m.ram[0x46D], m.ram[0x46E], m.ram[0x46F]]);
            m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | ((tick >> 16) & 0xFFFF);
            m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_0000) | (tick & 0xFFFF);
            m.cpu.r[0] &= 0xFFFF_FF00;
        }
        0x01 => {
            let tick = ((m.cpu.r[1] & 0xFFFF) << 16) | (m.cpu.r[2] & 0xFFFF);
            m.ram[0x46C..0x470].copy_from_slice(&tick.to_le_bytes());
        }
        0x02 => { // RTC time BCD
            let secs = 12 * 3600 + m.time_ms / 1000;
            let bcd = |n: u64| (((n / 10) % 10) << 4 | (n % 10)) as u32;
            m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | (bcd((secs / 3600) % 24) << 8) | bcd((secs / 60) % 60);
            m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_0000) | (bcd(secs % 60) << 8);
            m.cpu.set_flag(F_CF, false);
        }
        0x04 => {
            m.cpu.r[1] = (m.cpu.r[1] & 0xFFFF_0000) | 0x2026;
            m.cpu.r[2] = (m.cpu.r[2] & 0xFFFF_0000) | 0x1229;
            m.cpu.set_flag(F_CF, false);
        }
        0xB1 => { // PCI BIOS: not present
            m.cpu.r[0] = (m.cpu.r[0] & 0xFFFF_00FF) | 0x8100;
            m.cpu.set_flag(F_CF, true);
        }
        _ => m.cpu.set_flag(F_CF, true),
    }
}

impl Machine {
    pub fn init_dac_default_pub(&mut self) {
        // re-run palette init (private fn in machine.rs is not visible)
        let base16: [[u8;3];16] = [
            [0,0,0],[0,0,42],[0,42,0],[0,42,42],[42,0,0],[42,0,42],[42,21,0],[42,42,42],
            [21,21,21],[21,21,63],[21,63,21],[21,63,63],[63,21,21],[63,21,63],[63,63,21],[63,63,63]];
        for i in 0..16 { self.dac_pal[i] = base16[i]; }
        let lv6 = [0u8, 12, 24, 36, 48, 63];
        let mut i = 16;
        for r in 0..6 { for g in 0..6 { for b in 0..6 {
            if i < 232 { self.dac_pal[i] = [lv6[r], lv6[g], lv6[b]]; i += 1; }
        }}}
        for k in 0..24 { let v = 3 + (k as u8) * 2; self.dac_pal[232 + k] = [v, v, v]; }
    }
}
