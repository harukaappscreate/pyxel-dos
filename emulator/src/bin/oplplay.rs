// Events for the YM3812 -> i16 at 49716 Hz. Input: u32 samples, u32 events, then (u32 sample, u8 register, u8 value, 2 empty)
fn main() {
    let a: Vec<String> = std::env::args().collect(); let d = std::fs::read(&a[1]).unwrap(); let w = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap());
    let mut o = pyxel_dos_emu::sound::Opl::new(); let mut k = 0; let mut out = Vec::new();
    for s in 0..w(0) { while k < w(4) as usize && w(8 + 8 * k) <= s { o.select(d[12 + 8 * k]); o.write(d[13 + 8 * k]); k += 1; } out.extend((o.sample().clamp(-32768, 32767) as i16).to_le_bytes()); }
    std::fs::write(&a[2], out).unwrap();
}
