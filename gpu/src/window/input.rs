use crate::prelude::*;
use std::collections::HashSet;

#[derive(Debug, Default)]
pub struct InputState {
    held_keys:      HashSet<Key>,
    pressed_keys:   HashSet<Key>,
    released_keys:  HashSet<Key>,

    held_mouse:     HashSet<MouseButton>,
    pressed_mouse:  HashSet<MouseButton>,
    released_mouse: HashSet<MouseButton>,

    cursor_pos:     [f64; 2],
    cursor_delta:     [f64; 2],
    scroll_delta:   [f64; 2],
}

impl InputState {
    pub(crate) fn new(cursor_position: (f64, f64)) -> Self {
        let mut input = InputState::default();
        input.handle_cursor_move(cursor_position.0, cursor_position.1);
        input.begin_frame();
        input
    }

    pub(crate) fn begin_frame(&mut self) {
        self.pressed_keys.clear();
        self.released_keys.clear();
        self.pressed_mouse.clear();
        self.released_mouse.clear();
        self.cursor_delta = [0.0, 0.0];
        self.scroll_delta = [0.0, 0.0];
    }

    pub(crate) fn handle_key(&mut self, key: Key, action: ButtonAction) {
        match action {
            ButtonAction::Press => {
                self.held_keys.insert(key);
                self.pressed_keys.insert(key);
            }
            ButtonAction::Release => {
                self.held_keys.remove(&key);
                self.released_keys.insert(key);
            }
            ButtonAction::Hold => {}
        }
    }

    pub(crate) fn handle_mouse_button(&mut self, btn: MouseButton, action: ButtonAction) {
        match action {
            ButtonAction::Press => {
                self.held_mouse.insert(btn);
                self.pressed_mouse.insert(btn);
            }
            ButtonAction::Release => {
                self.held_mouse.remove(&btn);
                self.released_mouse.insert(btn);
            }
            ButtonAction::Hold => {}
        }
    }

    pub(crate) fn handle_cursor_move(&mut self, x: f64, y: f64) {
        self.cursor_delta[0] += x - self.cursor_pos[0];
        self.cursor_delta[1] += y - self.cursor_pos[1];
        self.cursor_pos = [x, y];
    }

    pub(crate) fn handle_scroll(&mut self, x: f64, y: f64) {
        self.scroll_delta[0] += x;
        self.scroll_delta[1] += y;
    }

    // Keyboard
    #[must_use]
    pub fn key_held(&self, key: Key)     -> bool { self.held_keys.contains(&key) }
    #[must_use]
    pub fn key_pressed(&self, key: Key)  -> bool { self.pressed_keys.contains(&key) }
    #[must_use]
    pub fn key_released(&self, key: Key) -> bool { self.released_keys.contains(&key) }

    #[must_use]
    pub fn any_key_held(&self, keys: &[Key]) -> bool { keys.iter().any(|k| self.held_keys.contains(k)) }
    #[must_use]
    pub fn any_key_pressed(&self, keys: &[Key]) -> bool { keys.iter().any(|k| self.pressed_keys.contains(k)) }
    #[must_use]
    pub fn any_key_released(&self, keys: &[Key]) -> bool { keys.iter().any(|k| self.released_keys.contains(k)) }

    pub fn keys_pressed(&self)  -> impl Iterator<Item = Key> + '_ { self.pressed_keys.iter().copied() }
    pub fn keys_released(&self) -> impl Iterator<Item = Key> + '_ { self.released_keys.iter().copied() }

    // Mouse
    #[must_use]
    pub fn mouse_held(&self, btn: MouseButton)     -> bool { self.held_mouse.contains(&btn) }
    #[must_use]
    pub fn mouse_pressed(&self, btn: MouseButton)  -> bool { self.pressed_mouse.contains(&btn) }
    #[must_use]
    pub fn mouse_released(&self, btn: MouseButton) -> bool { self.released_mouse.contains(&btn) }

    #[must_use]
    pub fn any_mouse_held(&self, btns: &[MouseButton]) -> bool { btns.iter().any(|k| self.held_mouse.contains(k)) }
    #[must_use]
    pub fn any_mouse_pressed(&self, btns: &[MouseButton]) -> bool { btns.iter().any(|k| self.pressed_mouse.contains(k)) }
    #[must_use]
    pub fn any_mouse_released(&self, btns: &[MouseButton]) -> bool { btns.iter().any(|k| self.released_mouse.contains(k)) }

    // Cursor
    #[must_use]
    pub fn cursor_pos(&self)    -> [f64; 2] { self.cursor_pos }
    #[must_use]
    pub fn cursor_delta(&self)    -> [f64; 2] { self.cursor_delta }
    #[must_use]
    pub fn scroll_delta(&self)  -> [f64; 2] { self.scroll_delta }
}

