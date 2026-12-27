//! Input belongs to the focused window, including when SDL is configured
//! to report background controller events. Window and device events still
//! need to reach the renderer and hotplug handling.
use sdl3::{
    event::{Event, WindowEvent},
    video::Window,
};

#[derive(Default)]
pub struct Focus {
    away: bool,
    held: [u8; 32],
}

impl Focus {
    pub fn accepts(&mut self, window: &Window, ev: &Event) -> bool {
        match ev {
            Event::Window {
                win_event: WindowEvent::FocusLost,
                ..
            } => self.away = true,
            Event::Window {
                win_event: WindowEvent::FocusGained,
                ..
            } => {
                if self.away && window.has_input_focus() {
                    self.held = keys_down(window);
                }
                self.away = false;
            }
            Event::Window { .. }
            | Event::Quit { .. }
            | Event::GamepadAdded { .. }
            | Event::GamepadRemapped { .. }
            | Event::GamepadRemoved { .. } => {}
            Event::KeyDown { .. } => return self.ready(window),
            _ => return !self.away && window.has_input_focus(),
        }
        true
    }

    pub fn ready(&mut self, window: &Window) -> bool {
        !self.away && window.has_input_focus() && !self.waiting_for_keys(window)
    }

    // The next intentional press may be the same key. Recheck while
    // idle since SDL can omit the key-up if it never saw a key-down.
    pub fn waiting_for_keys(&mut self, window: &Window) -> bool {
        if self.held == [0; 32] || self.away || !window.has_input_focus() {
            return false;
        }
        self.release(keys_down(window));
        self.held != [0; 32]
    }

    fn release(&mut self, down: [u8; 32]) {
        for (held, current) in self.held.iter_mut().zip(down) {
            *held &= current;
        }
    }
}

// On X11 SDL reconciles only modifiers on focus gain. The first repeat
// of Enter held in a different window arrives as a *new*, non-repeat A.
// Check once on return and only until those physical keys are released.
#[cfg(target_os = "linux")]
fn keys_down(window: &Window) -> [u8; 32] {
    use sdl3::sys::{
        loadso::{SDL_LoadFunction, SDL_LoadObject, SDL_UnloadObject},
        properties::SDL_GetPointerProperty,
        video::{SDL_GetWindowProperties, SDL_PROP_WINDOW_X11_DISPLAY_POINTER},
    };
    use std::ffi::{c_char, c_int, c_void};
    let mut keys = [0; 32];
    // SAFETY: the live SDL window owns this Display on the calling thread.
    // XQueryKeymap writes exactly 32 bytes. The symbol is used only while
    // libX11 is loaded. Other video drivers have no X11 display property.
    unsafe {
        let display = SDL_GetPointerProperty(
            SDL_GetWindowProperties(window.raw()),
            SDL_PROP_WINDOW_X11_DISPLAY_POINTER,
            std::ptr::null_mut(),
        );
        if !display.is_null() {
            let lib = SDL_LoadObject(c"libX11.so.6".as_ptr());
            if !lib.is_null() {
                if let Some(symbol) = SDL_LoadFunction(lib, c"XQueryKeymap".as_ptr()) {
                    let query: unsafe extern "C" fn(*mut c_void, *mut c_char) -> c_int =
                        std::mem::transmute(symbol);
                    query(display, keys.as_mut_ptr().cast());
                }
                SDL_UnloadObject(lib);
            }
        }
    }
    keys
}

#[cfg(not(target_os = "linux"))]
fn keys_down(_: &Window) -> [u8; 32] {
    [0; 32]
}

#[test]
fn only_keys_held_on_return_delay_input() {
    let mut focus = Focus::default();
    focus.held[4] = 0b101;
    let mut keys = [0; 32];
    keys[4] = 0b110;
    focus.release(keys);
    assert_eq!(focus.held[4], 0b100);
    keys[4] = 0b011;
    focus.release(keys);
    assert_eq!(focus.held, [0; 32]);
}

/// Preserve the active device when a second pad is connected. Return true
/// when the caller needs to refresh legends or clear a disconnected tap.
pub fn reconnect(
    pads: Option<&sdl3::GamepadSubsystem>,
    active: &mut Option<sdl3::gamepad::Gamepad>,
) -> bool {
    if active
        .as_ref()
        .is_some_and(sdl3::gamepad::Gamepad::connected)
    {
        return false;
    }
    *active = pads.and_then(|p| {
        p.gamepads()
            .ok()?
            .into_iter()
            .find_map(|id| p.open(id).ok())
    });
    true
}
