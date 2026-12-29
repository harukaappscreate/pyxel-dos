// Speed and a fingerprint of the whole machine: bench <disk.img> <millions> ; types DOOM after 12 million instructions.
use pyxel_dos_emu::Machine;
fn hash(m: &Machine) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    let mut eat = |b: &[u8]| for c in b.chunks(8) { let mut x = [0u8; 8]; x[..c.len()].copy_from_slice(c); h = (h ^ u64::from_le_bytes(x)).wrapping_mul(0x100000001b3).rotate_left(23); };
    eat(&m.ram); eat(&m.vga_mem);
    for r in m.cpu.r { eat(&r.to_le_bytes()); }
    eat(&m.cpu.eip.to_le_bytes()); eat(&m.cpu.eflags.to_le_bytes()); h
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let mut m = Machine::new(); m.disk = std::fs::read(&a[1]).unwrap(); let total: u64 = a[2].parse().unwrap(); let quiet = a.len() > 3;
    let keys = [0x20u8, 0x18, 0x18, 0x32, 0x1C]; let mut done = 0u64; let t0 = std::time::Instant::now(); let mut last = (t0, 0u64);
    while done < total * 1_000_000 {
        match m.step() { Ok(()) => {} Err(f) => m.deliver_fault(f) }
        done += 1;
        if done % 8192 == 0 { m.tick(400); }
        if done >= 12_000_000 && done % 1_000_000 == 0 && (done - 12_000_000) / 1_000_000 < 10 { let k = (done - 12_000_000) / 1_000_000; m.push_scancode(keys[k as usize / 2] | if k & 1 == 1 { 0x80 } else { 0 }); }
        if done % 25_000_000 == 0 { let n = std::time::Instant::now(); println!("{:5} million  {:016x}  mode {:02x}  {:.1} MIPS", done / 1_000_000, if quiet { 0 } else { hash(&m) }, m.ram[0x449], (done - last.1) as f64 / 1e6 / (n - last.0).as_secs_f64()); last = (std::time::Instant::now(), done); }
    }
}
