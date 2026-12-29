// Runs tests recorded from a real 386 (https://github.com/SingleStepTests/80386): sst 80386.csv file.MOO ...
use pyxel_dos_emu::Machine;
fn u32at(d: &[u8], i: usize) -> u32 { u32::from_le_bytes(d[i..i + 4].try_into().unwrap()) }
fn chunks(d: &[u8]) -> Vec<(&[u8], &[u8])> { let mut v = vec![]; let mut i = 0; while i + 8 <= d.len() { let n = u32at(d, i + 4) as usize; v.push((&d[i..i + 4], &d[i + 8..i + 8 + n])); i += 8 + n; } v }
fn regs(d: &[u8]) -> Vec<Option<u32>> { let m = u32at(d, 0); let mut i = 4; (0..20).map(|k| if m >> k & 1 != 0 { let v = u32at(d, i); i += 4; Some(v) } else { None }).collect() }
fn ram(d: &[u8]) -> Vec<(u32, u8)> { (0..u32at(d, 0) as usize).map(|k| (u32at(d, 4 + 5 * k), d[8 + 5 * k])).collect() }
const R: [(usize, usize); 8] = [(2, 0), (3, 3), (4, 1), (5, 2), (6, 6), (7, 7), (8, 5), (9, 4)]; // place in the file, register
const S: [(usize, usize); 6] = [(10, 1), (11, 3), (12, 0), (13, 4), (14, 5), (15, 2)];
fn main() {
    let mut m = Machine::new(); m.vga_mode13 = false; let (mut all, mut wrong_all, mut left) = (0, 0, 0);
    // Flags that Intel calls undefined: the column f_umask of 80386.csv. For shifts by CL those of the shifts by a number count, too
    let csv = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap(); let rows: Vec<Vec<&str>> = csv.lines().map(|l| l.split(',').collect()).collect();
    let place = |n: &str| rows[0].iter().position(|x| *x == n).unwrap(); let (op_, ex_, um_) = (place("op"), place("ex"), place("f_umask"));
    let mut masks = std::collections::HashMap::new();
    for r in &rows[1..] { let m = u32::from_str_radix(r[um_].trim().trim_start_matches("0x"), 16).map_or(u32::MAX, |x| x | 0xFFFF_0000); masks.insert(if r[ex_].is_empty() { r[op_].to_string() } else { format!("{}.{}", r[op_], r[ex_]) }, m); }
    for k in 0..8 { let c = *masks.get(&format!("C0.{k}")).unwrap_or(&u32::MAX); for o in ["D2", "D3"] { if let Some(m) = masks.get_mut(&format!("{o}.{k}")) { *m &= c; } } }
    for f in std::env::args().skip(2) {
        let mut op = f.rsplit('/').next().unwrap().trim_end_matches(".MOO").to_string(); while op.len() > 2 && (op.starts_with("66") || op.starts_with("67")) { op = op[2..].to_string(); }
        let d = std::fs::read(&f).unwrap(); let mut mask = vec![u32::MAX; 20]; mask[17] = *masks.get(&op).unwrap_or(&u32::MAX); let (mut n, mut wrong) = (0, 0); let mut first = String::new();
        for (id, t) in chunks(&d) {
            if id == b"RM32" { for (k, v) in regs(t).iter().enumerate() { if let Some(v) = v { mask[k] &= *v; } } }
            if id != b"TEST" { continue; }
            let (mut a, mut b, mut ra, mut rb) = (vec![], vec![], vec![], vec![]); let mut mk = mask.clone(); let mut name = String::new(); let mut exc: Option<(u8, u32)> = None;
            for (id, c) in chunks(&t[4..]) { match id {
                b"NAME" => name = String::from_utf8_lossy(&c[4..]).to_string(),
                b"INIT" => for (i, x) in chunks(c) { if i == b"RG32" { a = regs(x); } if i == b"RAM " { ra = ram(x); } },
                b"FINA" => for (i, x) in chunks(c) { if i == b"RG32" { b = regs(x); } if i == b"RAM " { rb = ram(x); } if i == b"RM32" { for (k, v) in regs(x).iter().enumerate() { if let Some(v) = v { mk[k] &= *v; } } } },
                b"EXCP" => exc = Some((c[0], u32at(c, 1))),
                _ => {} } }
            if ra.iter().chain(rb.iter()).any(|x| (0xA0000..0x100000).contains(&x.0) || x.0 >= 0xFFFFF0) { left += 1; continue; } // no plain memory in a PC
            if matches!(exc, Some((6 | 12 | 13, _))) { left += 1; continue; } // wrong LOCK prefixes and segment limits are not looked at by this emulator
            for (x, v) in &ra { m.ram[*x as usize] = *v; }
            m.cpu.cr[0] = 0x6000_0010; m.cpu.a20 = true; m.cpu.halted = false; m.cpu.cpl = 0; m.cpu.intr_shadow = false; m.flush_tlb(); m.cpu.idtr_base = 0; m.cpu.idtr_limit = 0x3FF;
            for (k, r) in R { m.cpu.r[r] = a[k].unwrap(); }
            for (k, s) in S { let v = a[k].unwrap() as u16; let g = &mut m.cpu.seg[s]; g.sel = v; g.base = (v as u32) << 4; g.limit = 0xFFFF; g.big = false; g.access = if s == 1 { 0x9B } else { 0x93 }; }
            m.cpu.eip = a[16].unwrap(); m.cpu.eflags = a[17].unwrap() & 0x3FFFF;
            for _ in 0..200_000 { if let Err(f) = m.step() { m.deliver_fault(f); } if m.cpu.halted { break; } }
            let mut bad = vec![];
            for (k, r) in R { let w = b[k].or(a[k]).unwrap(); if (m.cpu.r[r] ^ w) & mk[k] != 0 { bad.push(format!("reg {} {:08x} not {:08x}", r, m.cpu.r[r], w)); } }
            for (k, s) in S { let w = b[k].or(a[k]).unwrap() as u16; if m.cpu.seg[s].sel != w { bad.push(format!("seg {} {:04x} not {:04x}", s, m.cpu.seg[s].sel, w)); } }
            let w = b[16].or(a[16]).unwrap(); if m.cpu.eip != w { bad.push(format!("eip {:08x} not {:08x}", m.cpu.eip, w)); }
            let w = b[17].or(a[17]).unwrap(); let e = m.cpu.eflags; if (e ^ w) & mk[17] & 0x3FFFF != 0 { bad.push(format!("flags {:05x} not {:05x}", e & 0x3FFFF, w)); }
            for (x, v) in &rb { let got = m.ram[*x as usize]; if got != *v && !matches!(exc, Some((_, p)) if (p..p + 2).contains(x)) { bad.push(format!("memory {:06x} {:02x} not {:02x}", x, got, v)); } }
            for (x, _) in ra.iter().chain(rb.iter()) { m.ram[*x as usize] = 0; }
            n += 1; if !bad.is_empty() { wrong += 1; if first.is_empty() { first = format!("{} | exception {:?} | {}", name, exc, bad.join(", ")); } }
        }
        all += n; wrong_all += wrong; if wrong > 0 { println!("{:14} {:5} of {:5} wrong: {}", f.rsplit('/').next().unwrap(), wrong, n, &first[..first.len().min(230)]); }
    }
    println!("{} tests, {} wrong, {} left out", all, wrong_all, left);
}
