//! One SDK handle per process, held across game and renderer restarts.
//! This module links only into games which ship Recomp Achievements.
use std::ffi::{c_char, c_int, c_void, CStr};
type Reader = unsafe extern "C" fn(u32, *mut u8, u32, *mut c_void) -> u32;
unsafe extern "C" {
    fn rl_ach_set_info(id: *const c_char, version: *const c_char);
    fn rl_ach_init(console: *const c_char, reader: Option<Reader>, data: *mut c_void) -> c_int;
    fn rl_ach_frame();
    fn rl_ach_save_loaded();
    fn rl_ach_event(name: *const c_char);
    fn rl_ach_casual(reason: *const c_char);
    fn rl_ach_shutdown();
}

pub struct Channel {
    modified: bool,
    _main_thread: std::marker::PhantomData<std::rc::Rc<()>>,
}

fn eligible(launcher: bool, test: bool, simulated: bool) -> bool {
    if launcher {
        !simulated
    } else {
        test
    }
}

impl Channel {
    pub fn start(id: &'static CStr, simulated: bool, debug: bool) -> Option<Self> {
        let set = |key| std::env::var_os(key).is_some_and(|s| !s.is_empty());
        if !eligible(set("RL_SESSION"), set("RL_ACH_TEST"), simulated) {
            return None;
        }
        let version = concat!(env!("CARGO_PKG_VERSION"), "\0");
        // SAFETY: The main loop owns the SDK. Identifiers have static
        // storage and the SDK receives no memory reader or callback.
        unsafe {
            rl_ach_set_info(id.as_ptr(), version.as_ptr().cast());
            rl_ach_init(c"".as_ptr(), None, std::ptr::null_mut());
            if cfg!(debug_assertions) || debug || simulated {
                rl_ach_casual(c"debug".as_ptr());
            }
        }
        Some(Self {
            modified: false,
            _main_thread: Default::default(),
        })
    }
    pub fn mods(&mut self, modified: bool) {
        if modified && !self.modified {
            unsafe { rl_ach_casual(c"mods".as_ptr()) }
            self.modified = true;
        }
    }
    pub fn frame(&mut self) {
        unsafe { rl_ach_frame() }
    }
    pub fn loaded(&mut self) {
        unsafe { rl_ach_save_loaded() }
    }
    pub fn event(&mut self, name: &'static CStr) {
        unsafe { rl_ach_event(name.as_ptr()) }
    }
}
impl Drop for Channel {
    fn drop(&mut self) {
        unsafe { rl_ach_shutdown() }
    }
}
#[test]
fn simulated_play_cannot_write_a_launcher_profile() {
    assert!(!eligible(true, true, true));
    assert!(!eligible(true, false, true));
    assert!(eligible(false, true, true));
    assert!(eligible(true, false, false));
    assert!(!eligible(false, false, false));
}
