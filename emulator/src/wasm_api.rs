// WASM / C ABI used by the web page and the native test harness.
use crate::machine::Machine;
use std::sync::Mutex;

static MACHINE: Mutex<Option<Box<Machine>>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Machine) -> R) -> R {
    let mut guard = MACHINE.lock().unwrap();
    if guard.is_none() {
        *guard = Some(Box::new(Machine::new()));
    }
    f(guard.as_mut().unwrap())
}

#[no_mangle]
pub extern "C" fn emu_reset() {
    let mut guard = MACHINE.lock().unwrap();
    *guard = Some(Box::new(Machine::new()));
}
#[no_mangle]
pub extern "C" fn emu_load_disk(ptr: *const u8, len: usize) {
    let data = unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec();
    with(|m| m.disk = data);
}
#[no_mangle]
pub extern "C" fn emu_load_floppy(ptr: *const u8, len: usize) {
    let data = unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec();
    with(|m| m.floppy = data);
}
/// Run up to `max_instr` instructions; returns instructions executed.
/// Guest time advances at an assumed 33 MHz for timer purposes.
#[no_mangle]
pub extern "C" fn emu_run(max_instr: u32) -> u32 {
    with(|m| {
        let mut done = 0u32;
        while done < max_instr {
            match m.step() {
                Ok(()) => done += 1,
                Err(f) => {
                    m.deliver_fault(f);
                    done += 1;
                }
            }
            if m.reboot_requested {
                m.reboot_requested = false;
                let disk = std::mem::take(&mut m.disk);
                let floppy = std::mem::take(&mut m.floppy);
                let disk2 = std::mem::take(&mut m.disk2);
                *m = Machine::new();
                m.disk = disk;
                m.disk2 = disk2;
                m.floppy = floppy;
            }
            if done % 8192 == 0 {
                // 8192 instr at ~33MHz = 248us
                m.tick(248);
            }
        }
        done
    })
}
/// Run with wall-clock guest time: tick timers by elapsed_us in slices.
#[no_mangle]
pub extern "C" fn emu_run_timed(max_instr: u32, elapsed_us: u32) -> u32 {
    with(|m| {
        let mut done = 0u32;
        let slices = (max_instr / 8192).max(1);
        let us_per_slice = (elapsed_us as u64) / (slices as u64);
        while done < max_instr {
            match m.step() {
                Ok(()) => done += 1,
                Err(f) => { m.deliver_fault(f); done += 1; }
            }
            if m.reboot_requested {
                m.reboot_requested = false;
                let disk = std::mem::take(&mut m.disk);
                let floppy = std::mem::take(&mut m.floppy);
                let disk2 = std::mem::take(&mut m.disk2);
                *m = Machine::new();
                m.disk = disk;
                m.disk2 = disk2;
                m.floppy = floppy;
            }
            if done % 8192 == 0 { m.tick(us_per_slice); }
        }
        done
    })
}
#[no_mangle]
pub extern "C" fn emu_key(scancode: u8) {
    with(|m| m.push_scancode(scancode));
}
/// The mouse moved: steps for programs that count them, and ten-thousandths of the width and height of the picture for the arrow
#[no_mangle]
pub extern "C" fn emu_mouse(right: i32, down: i32, x: i32, y: i32) {
    with(|m| { let h = m.mouse_height(); m.mouse.step(right, down, x * 640, y * h); });
}
/// Buttons that are down: 1 the left, 2 the right
#[no_mangle]
pub extern "C" fn emu_buttons(now: u32) { with(|m| m.mouse.press(now)); }
/// What the page has to know: 1 graphics, 2 a game played with W A S D runs, 4 a program uses the mouse
#[no_mangle]
pub extern "C" fn emu_state() -> u32 { with(|m| !m.vga_text as u32 | (m.play_keys as u32) << 1 | (m.mouse.asked as u32) << 2) }
/// The second hard disk, D:
#[no_mangle]
pub extern "C" fn emu_load_disk2(ptr: *const u8, len: usize) {
    let data = unsafe { std::slice::from_raw_parts(ptr, len) }.to_vec();
    with(|m| m.disk2 = data);
}
#[no_mangle]
pub extern "C" fn emu_video_mode() -> u8 {
    with(|m| m.ram[0x449])
}
/// Draws the screen, one byte for each dot, into 800 x 480 bytes. Returns the width and, above it, the height
#[no_mangle]
pub extern "C" fn emu_picture(ptr: *mut u8) -> u32 {
    with(|m| { let (w, h) = m.vga_picture(unsafe { std::slice::from_raw_parts_mut(ptr, 800 * 480) }); w as u32 | (h as u32) << 16 })
}
/// The 64000 bytes of the mode with 320 x 200 dots and 256 colours
#[no_mangle]
pub extern "C" fn emu_framebuffer(ptr: *mut u8) {
    with(|m| unsafe { std::slice::from_raw_parts_mut(ptr, 320 * 200) }.copy_from_slice(&m.vga_mem[..320 * 200]))
}
#[no_mangle]
pub extern "C" fn emu_palette(ptr: *mut u8) {
    with(|m| {
        let out = unsafe { std::slice::from_raw_parts_mut(ptr, 256 * 3) };
        for i in 0..256 {
            for c in 0..3 {
                out[i * 3 + c] = (m.dac_pal[i][c] << 2) | (m.dac_pal[i][c] >> 4);
            }
        }
    })
}
/// Text screen: 80x25 chars+attrs into ptr (4000 bytes), cursor packed.
#[no_mangle]
pub extern "C" fn emu_text(ptr: *mut u8) -> u32 {
    with(|m| {
        let out = unsafe { std::slice::from_raw_parts_mut(ptr, 80 * 25 * 2) };
        let start = ((m.crtc[0x0C] as usize) << 8 | m.crtc[0x0D] as usize) * 2;
        for (i, o) in out.iter_mut().enumerate() { *o = m.vga_mem[crate::vga::TEXT + (start + i & 0x7FFF)]; }
        (m.text_cursor.0 as u32) | ((m.text_cursor.1 as u32) << 8)
    })
}
/// Moves up to `max` samples (i16, mono, 49716 Hz) to ptr; returns how many.
#[no_mangle]
pub extern "C" fn emu_sound(ptr: *mut i16, max: usize) -> usize {
    with(|m| {
        let n = m.sound.out.len().min(max);
        unsafe { std::slice::from_raw_parts_mut(ptr, n) }.copy_from_slice(&m.sound.out[..n]);
        m.sound.out.drain(..n);
        n
    })
}
#[no_mangle]
pub extern "C" fn emu_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::with_capacity(len);
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    ptr
}
#[no_mangle]
pub extern "C" fn emu_free(ptr: *mut u8, len: usize) {
    unsafe {
        let _ = Vec::from_raw_parts(ptr, 0, len);
    }
}
