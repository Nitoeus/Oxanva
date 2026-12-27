//! Reads the first game controller through XInput, which is part of Windows.

use crate::model::GamepadButton;

/// Seconds between looking for a controller that is not connected, because
/// asking for one is slow.
#[cfg(windows)]
const SEARCH_INTERVAL: f64 = 1.0;

#[derive(Default)]
pub struct Gamepad {
    held: Vec<GamepadButton>,
    #[cfg(windows)]
    next_search: f64,
    is_connected: bool,
}

impl Gamepad {
    pub fn is_connected(&self) -> bool {
        self.is_connected
    }

    /// Buttons that went down since the last call.
    pub fn pressed(&mut self, now: f64) -> Vec<GamepadButton> {
        let held = self.read(now);
        let is_new = |button: &GamepadButton| !self.held.contains(button);
        let pressed = held.iter().copied().filter(is_new).collect();
        self.held = held;
        pressed
    }

    #[cfg(not(windows))]
    fn read(&mut self, _: f64) -> Vec<GamepadButton> {
        Vec::new()
    }

    #[cfg(windows)]
    fn read(&mut self, now: f64) -> Vec<GamepadButton> {
        if !self.is_connected && now < self.next_search {
            return Vec::new();
        }
        let mut state = xinput::State::default();
        // SAFETY: `state` is a valid, writable XINPUT_STATE for the whole call.
        let result = unsafe { xinput::XInputGetState(0, &raw mut state) };
        self.is_connected = result == 0;
        if !self.is_connected {
            self.next_search = now + SEARCH_INTERVAL;
            return Vec::new();
        }
        buttons(state.gamepad.buttons)
    }
}

#[cfg(windows)]
fn buttons(bits: u16) -> Vec<GamepadButton> {
    [
        (0x1000, GamepadButton::A),
        (0x2000, GamepadButton::B),
        (0x4000, GamepadButton::X),
        (0x8000, GamepadButton::Y),
        (0x0001, GamepadButton::Up),
        (0x0002, GamepadButton::Down),
        (0x0004, GamepadButton::Left),
        (0x0008, GamepadButton::Right),
        (0x0010, GamepadButton::Start),
        (0x0020, GamepadButton::Back),
    ]
    .into_iter()
    .filter(|(bit, _)| bits & bit != 0)
    .map(|(_, button)| button)
    .collect()
}

#[cfg(windows)]
mod xinput {
    /// XINPUT_GAMEPAD
    #[repr(C)]
    #[derive(Default)]
    pub struct Pad {
        pub buttons: u16,
        triggers: [u8; 2],
        sticks: [i16; 4],
    }

    /// XINPUT_STATE
    #[repr(C)]
    #[derive(Default)]
    pub struct State {
        packet: u32,
        pub gamepad: Pad,
    }

    #[link(name = "xinput1_4", kind = "raw-dylib")]
    unsafe extern "system" {
        pub fn XInputGetState(user: u32, state: *mut State) -> u32;
    }

    const _: () = assert!(size_of::<State>() == 16);
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn maps_buttons_and_survives_a_missing_controller() {
        assert_eq!(buttons(0x1010), [GamepadButton::A, GamepadButton::Start]);
        let mut gamepad = Gamepad::default();
        gamepad.pressed(0.0);
        gamepad.pressed(0.1);
    }
}
