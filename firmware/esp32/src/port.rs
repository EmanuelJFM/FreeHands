//! ESP-IDF ABI. All calls into a Board are serialized by the FreeRTOS lock in board.c.
use super::*;
use alloc::boxed::Box;
use core::{
    alloc::{GlobalAlloc, Layout},
    ffi::c_void,
    ptr, slice, str,
};
extern "C" {
    fn heap_caps_aligned_alloc(align: usize, len: usize, caps: u32) -> *mut u8;
    fn heap_caps_free(p: *mut u8);
    fn abort() -> !;
    fn esp_fill_random(p: *mut u8, len: usize);
    fn fh_input() -> bool;
    fn fh_output(on: bool) -> bool;
    fn fh_save(p: *const u8, n: usize) -> bool;
    fn fh_wifi(ssid: *const u8, n: usize, pass: *const u8, m: usize) -> bool;
    fn fh_address(out: *mut u8) -> usize;
}
struct Esp;
unsafe impl GlobalAlloc for Esp {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        heap_caps_aligned_alloc(l.align().max(4), l.size(), 1 << 2)
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) {
        heap_caps_free(p)
    }
}
#[global_allocator]
static HEAP: Esp = Esp;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe {
        fh_output(false);
        abort()
    }
}
impl Hardware for Esp {
    fn random(&mut self) -> String {
        let mut bytes = [0; 32];
        unsafe { esp_fill_random(bytes.as_mut_ptr(), 32) };
        hex::encode(bytes)
    }
    fn input(&self) -> bool {
        unsafe { fh_input() }
    }
    fn output(&mut self, on: bool) -> bool {
        unsafe { fh_output(on) }
    }
    fn save(&mut self, data: &[u8]) -> bool {
        unsafe { fh_save(data.as_ptr(), data.len()) }
    }
    fn wifi(&mut self, ssid: &str, password: &str) -> bool {
        unsafe { fh_wifi(ssid.as_ptr(), ssid.len(), password.as_ptr(), password.len()) }
    }
    fn address(&self) -> String {
        let mut out = [0; 16];
        let n = unsafe { fh_address(out.as_mut_ptr()) };
        str::from_utf8(&out[..n]).unwrap_or("").to_string()
    }
}
#[no_mangle]
unsafe extern "C" fn fh_init(uid: *const u8, data: *const u8, n: usize) -> *mut c_void {
    let Some(b) = Board::new(
        hex::encode(slice::from_raw_parts(uid, 8)),
        slice::from_raw_parts(data, n),
    ) else {
        return ptr::null_mut();
    };
    Box::into_raw(Box::new(b)).cast()
}
#[no_mangle]
unsafe extern "C" fn fh_step(p: *mut Board, now: u64, claim: *const u8) {
    let board = &mut *p;
    if !claim.is_null() {
        board.claim(hex::encode(slice::from_raw_parts(claim, 32)), now);
    }
    board.tick(&mut Esp, now);
}
#[no_mangle]
unsafe extern "C" fn fh_call(
    p: *mut Board,
    now: u64,
    token: *const u8,
    body: *const u8,
    n: usize,
    out: *mut u8,
    capacity: usize,
) -> i32 {
    let Ok(token) = str::from_utf8(slice::from_raw_parts(token, 64)) else {
        return -403;
    };
    match (*p).handle(&mut Esp, now, token, slice::from_raw_parts(body, n)) {
        Err(code) => -(code as i32),
        Ok(v) => {
            let Ok(bytes) = serde_json::to_vec(&v) else {
                return -500;
            };
            if bytes.len() > capacity {
                return -500;
            }
            ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
            bytes.len() as i32
        }
    }
}
