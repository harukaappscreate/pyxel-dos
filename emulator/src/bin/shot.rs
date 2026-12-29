// shot <disk> <millions> <mips> <out prefix> [at:code ...]  runs at a given speed; keys are sent at millions of instructions; writes the last picture and all sound
use pyxel_dos_emu::Machine;
fn main() {
    let a: Vec<String> = std::env::args().collect(); let mut m = Machine::new(); m.disk = std::fs::read(&a[1]).unwrap(); let total = (a[2].parse::<f64>().unwrap() * 1e6) as u64; let mips: f64 = a[3].parse().unwrap(); let us = (8192. / mips) as u64;
    let mut keys: Vec<(u64, u8)> = vec![]; for (i, k) in [0x20u8, 0x18, 0x18, 0x32, 0x1C].iter().enumerate() { keys.push((12_000_000 + i as u64 * 2_000_000, *k)); keys.push((13_000_000 + i as u64 * 2_000_000, k | 0x80)); }
    for x in &a[5..] { let (t, c) = x.split_once(':').unwrap(); let t = (t.parse::<f64>().unwrap() * 1e6) as u64; for (i, h) in c.split('+').enumerate() { keys.push((t + i as u64 * 10, u8::from_str_radix(h, 16).unwrap())); } }
    keys.sort(); let mut k = 0; let mut done = 0u64; let mut snd: Vec<i16> = vec![]; let t0 = std::time::Instant::now();
    while done < total {
        match m.step() { Ok(()) => {} Err(f) => m.deliver_fault(f) } done += 1;
        if done % 8192 == 0 { m.tick(us); snd.append(&mut m.sound.out); while k < keys.len() && keys[k].0 <= done { m.push_scancode(keys[k].1); k += 1; } }
    }
    println!("{:.1} MIPS, {:.1} s of sound, mode {:02x}", done as f64 / 1e6 / t0.elapsed().as_secs_f64(), snd.len() as f64 / 49716., m.ram[0x449]);
    std::fs::write(format!("{}.raw", a[4]), snd.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>()).unwrap();
    if m.vga_mode13 { let mut o = b"P6 320 200 255\n".to_vec(); for i in 0..64000 { let c = m.dac_pal[m.vga_mem[i] as usize]; for x in c { o.push(x << 2 | x >> 4); } } std::fs::write(format!("{}.ppm", a[4]), o).unwrap(); }
    for r in 0..25 { let s: String = (0..80).map(|c| { let b = m.vga_mem[0x20000 + m.video_page as usize * 4096 + (r * 80 + c) * 2]; if b > 31 && b < 127 { b as char } else { ' ' } }).collect(); if !s.trim().is_empty() { println!("{}", s.trim_end()); } }
}
