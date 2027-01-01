//! What the player wants, whatever they hold.

use sdl3::{
    event::Event,
    gamepad::{Axis, Button},
};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Left,
    Right,
    Up,
    Down,
    Accept,
    Back,
    /// The next version of the game.
    Version,
    /// The view to install games.
    Install,
}

/// How far the stick goes to count, of 32,767, and how near the middle it comes back to stop.
const PUSHED: u16 = 18_000;
const RELEASED: u16 = 11_000;
const FIRST: Duration = Duration::from_millis(420);
const NEXT: Duration = Duration::from_millis(150);

/// A direction that is held moves once, and after a moment again and again.
#[derive(Debug, Default)]
pub struct Held {
    direction: Option<(Action, Instant)>,
    /// Where the stick is, to the right and down.
    stick: (i16, i16),
}

impl Held {
    /// What an event of a pad asks for.
    pub fn pad(&mut self, event: &Event, now: Instant) -> Option<Action> {
        match event {
            Event::GamepadButtonDown { button, .. } => match button {
                Button::DPadLeft => self.press(Action::Left, now),
                Button::DPadRight => self.press(Action::Right, now),
                Button::DPadUp => self.press(Action::Up, now),
                Button::DPadDown => self.press(Action::Down, now),
                Button::North => Some(Action::Version),
                Button::West => Some(Action::Install),
                Button::South | Button::Start => Some(Action::Accept),
                Button::East => Some(Action::Back),
                _ => None,
            },
            Event::GamepadButtonUp {
                button: Button::DPadLeft | Button::DPadRight | Button::DPadUp | Button::DPadDown,
                ..
            } => {
                self.release();
                None
            }
            Event::GamepadAxisMotion { axis: Axis::LeftX, value, .. } => self.stick(*value, self.stick.1, now),
            Event::GamepadAxisMotion { axis: Axis::LeftY, value, .. } => self.stick(self.stick.0, *value, now),
            _ => None,
        }
    }

    pub fn press(&mut self, action: Action, now: Instant) -> Option<Action> {
        if self.direction.is_some_and(|(held, _)| held == action) {
            return None;
        }
        self.direction = Some((action, now + FIRST));
        Some(action)
    }

    pub fn release(&mut self) {
        self.direction = None;
    }

    /// The position of the stick. Only the way that it is pushed the most counts.
    pub fn stick(&mut self, x: i16, y: i16, now: Instant) -> Option<Action> {
        self.stick = (x, y);
        let across = x.unsigned_abs() >= y.unsigned_abs();
        let (far, action) = match (across, if across { x } else { y } < 0) {
            (true, true) => (x, Action::Left),
            (true, false) => (x, Action::Right),
            (false, true) => (y, Action::Up),
            (false, false) => (y, Action::Down),
        };
        if far.unsigned_abs() >= PUSHED {
            return self.press(action, now);
        }
        if far.unsigned_abs() < RELEASED {
            self.release();
        }
        None
    }

    pub fn repeat(&mut self, now: Instant) -> Option<Action> {
        let (action, when) = self.direction.as_mut()?;
        (now >= *when).then(|| {
            *when = now + NEXT;
            *action
        })
    }

    pub fn is_held(&self) -> bool {
        self.direction.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stick_moves_once_until_it_comes_back() {
        let (mut held, now) = (Held::default(), Instant::now());
        assert_eq!(held.stick(9_000, 0, now), None);
        assert_eq!(held.stick(20_000, 0, now), Some(Action::Right));
        // It trembles.
        for x in [32_767, 15_000, 20_000] {
            assert_eq!(held.stick(x, 3_000, now), None);
        }
        assert_eq!(held.stick(-32_768, 0, now), Some(Action::Left));
        assert_eq!(held.stick(0, 0, now), None);
        assert_eq!(held.stick(-20_000, 0, now), Some(Action::Left));
        assert_eq!(held.stick(-20_000, 25_000, now), Some(Action::Down));
        assert_eq!(held.stick(0, -25_000, now), Some(Action::Up));
    }

    #[test]
    fn what_is_held_repeats() {
        let (mut held, now) = (Held::default(), Instant::now());
        held.press(Action::Left, now);
        assert_eq!(held.repeat(now + FIRST / 2), None);
        assert_eq!(held.repeat(now + FIRST), Some(Action::Left));
        assert_eq!(held.repeat(now + FIRST + NEXT / 2), None);
        assert_eq!(held.repeat(now + FIRST + NEXT), Some(Action::Left));
        held.release();
        assert_eq!(held.repeat(now + FIRST * 9), None);
    }

    /// With a pad that SDL makes up, from its buttons to the actions.
    #[test]
    fn a_pad_is_understood() {
        use sdl3::sys::{
            gamepad::{
                SDL_GAMEPAD_AXIS_LEFTX, SDL_GAMEPAD_BUTTON_DPAD_DOWN, SDL_GAMEPAD_BUTTON_EAST,
                SDL_GAMEPAD_BUTTON_NORTH, SDL_GAMEPAD_BUTTON_SOUTH,
            },
            joystick::{
                SDL_AttachVirtualJoystick, SDL_CloseJoystick, SDL_DetachVirtualJoystick, SDL_JOYSTICK_TYPE_GAMEPAD,
                SDL_OpenJoystick, SDL_SetJoystickVirtualAxis, SDL_SetJoystickVirtualButton, SDL_VirtualJoystickDesc,
            },
        };
        sdl3::hint::set("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1");
        let sdl = sdl3::init().unwrap();
        let system = sdl.gamepad().unwrap();
        let mut events = sdl.event_pump().unwrap();
        // SAFETY: the description is as SDL asks, and the joystick is open until the end.
        let (id, joystick) = unsafe {
            let description = SDL_VirtualJoystickDesc {
                r#type: SDL_JOYSTICK_TYPE_GAMEPAD.0 as u16,
                naxes: 6,
                nbuttons: 15,
                ..Default::default()
            };
            let id = SDL_AttachVirtualJoystick(&description);
            (id, SDL_OpenJoystick(id))
        };
        assert!(!joystick.is_null());
        let pad = system.open(id.into()).unwrap();
        let mut held = Held::default();
        let mut then = |change: &dyn Fn()| {
            change();
            let now = Instant::now();
            let mut actions = Vec::new();
            while let Some(event) = events.poll_event() {
                actions.extend(held.pad(&event, now));
            }
            actions
        };
        // SAFETY: as before.
        let button = |button, down| unsafe { assert!(SDL_SetJoystickVirtualButton(joystick, button, down)) };
        let axis = |value| unsafe { assert!(SDL_SetJoystickVirtualAxis(joystick, SDL_GAMEPAD_AXIS_LEFTX.0, value)) };
        assert_eq!(then(&|| {}), []);
        assert_eq!(then(&|| button(SDL_GAMEPAD_BUTTON_SOUTH.0, true)), [Action::Accept]);
        assert_eq!(then(&|| button(SDL_GAMEPAD_BUTTON_SOUTH.0, false)), []);
        assert_eq!(then(&|| button(SDL_GAMEPAD_BUTTON_EAST.0, true)), [Action::Back]);
        assert_eq!(then(&|| button(SDL_GAMEPAD_BUTTON_NORTH.0, true)), [Action::Version]);
        assert_eq!(then(&|| button(SDL_GAMEPAD_BUTTON_DPAD_DOWN.0, true)), [Action::Down]);
        assert_eq!(then(&|| button(SDL_GAMEPAD_BUTTON_DPAD_DOWN.0, false)), []);
        assert_eq!(then(&|| axis(32_000)), [Action::Right]);
        assert_eq!(then(&|| axis(0)), []);
        assert_eq!(then(&|| axis(-32_000)), [Action::Left]);
        drop(pad);
        // SAFETY: nobody uses it any more.
        unsafe {
            SDL_CloseJoystick(joystick);
            SDL_DetachVirtualJoystick(id);
        }
    }
}
