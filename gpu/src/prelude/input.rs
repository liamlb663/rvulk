#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    // Letters
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,

    // Digits
    Num0, Num1, Num2, Num3, Num4,
    Num5, Num6, Num7, Num8, Num9,

    // Symbols
    Apostrophe,     // '
    Comma,          // ,
    Minus,          // -
    Period,         // .
    Slash,          // /
    Semicolon,      // ;
    Equal,          // =
    LeftBracket,    // [
    Backslash,      // \
    RightBracket,   // ]
    GraveAccent,    // `

    // Fn Keys
    F1,  F2,  F3,  F4,  F5,  F6,
    F7,  F8,  F9,  F10, F11, F12,
    F13, F14, F15, F16, F17, F18,
    F19, F20, F21, F22, F23, F24, F25,

    // Navigation
    Up, Down, Left, Right,
    Home, End,
    PageUp, PageDown,
    Insert, Delete,

    // Whitespace
    Space,
    Enter,
    Backspace,
    Tab,

    // System
    Escape,
    PrintScreen,
    Pause,
    Menu,

    // Mods
    LeftShift,  RightShift,
    LeftCtrl,   RightCtrl,
    LeftAlt,    RightAlt,
    LeftSuper,  RightSuper,

    // Numpad
    Kp0, Kp1, Kp2, Kp3, Kp4,
    Kp5, Kp6, Kp7, Kp8, Kp9,
    KpDecimal,
    KpDivide,
    KpMultiply,
    KpSubtract,
    KpAdd,
    KpEnter,
    KpEqual,

    // Lock keys
    CapsLock,
    NumLock,
    ScrollLock,

    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Button1,
    Button2,
    Button3,
    Button4,
    Button5,
    Button6,
    Button7,
    Button8,
    Unknown,
}

impl MouseButton {
    pub const LEFT:   MouseButton = MouseButton::Button1;
    pub const RIGHT:  MouseButton = MouseButton::Button2;
    pub const MIDDLE: MouseButton = MouseButton::Button3;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ButtonAction {
    Press,
    Release,
    Hold,
}

impl From<glfw::Key> for Key {
    fn from(k: glfw::Key) -> Self {
        use glfw::Key as G;
        match k {
            G::A => Key::A,  G::B => Key::B,  G::C => Key::C,
            G::D => Key::D,  G::E => Key::E,  G::F => Key::F,
            G::G => Key::G,  G::H => Key::H,  G::I => Key::I,
            G::J => Key::J,  G::K => Key::K,  G::L => Key::L,
            G::M => Key::M,  G::N => Key::N,  G::O => Key::O,
            G::P => Key::P,  G::Q => Key::Q,  G::R => Key::R,
            G::S => Key::S,  G::T => Key::T,  G::U => Key::U,
            G::V => Key::V,  G::W => Key::W,  G::X => Key::X,
            G::Y => Key::Y,  G::Z => Key::Z,

            G::Num0 => Key::Num0, G::Num1 => Key::Num1,
            G::Num2 => Key::Num2, G::Num3 => Key::Num3,
            G::Num4 => Key::Num4, G::Num5 => Key::Num5,
            G::Num6 => Key::Num6, G::Num7 => Key::Num7,
            G::Num8 => Key::Num8, G::Num9 => Key::Num9,

            G::Space        => Key::Space,
            G::Apostrophe   => Key::Apostrophe,
            G::Comma        => Key::Comma,
            G::Minus        => Key::Minus,
            G::Period       => Key::Period,
            G::Slash        => Key::Slash,
            G::Semicolon    => Key::Semicolon,
            G::Equal        => Key::Equal,
            G::LeftBracket  => Key::LeftBracket,
            G::Backslash    => Key::Backslash,
            G::RightBracket => Key::RightBracket,
            G::GraveAccent  => Key::GraveAccent,

            G::F1  => Key::F1,  G::F2  => Key::F2,  G::F3  => Key::F3,
            G::F4  => Key::F4,  G::F5  => Key::F5,  G::F6  => Key::F6,
            G::F7  => Key::F7,  G::F8  => Key::F8,  G::F9  => Key::F9,
            G::F10 => Key::F10, G::F11 => Key::F11, G::F12 => Key::F12,
            G::F13 => Key::F13, G::F14 => Key::F14, G::F15 => Key::F15,
            G::F16 => Key::F16, G::F17 => Key::F17, G::F18 => Key::F18,
            G::F19 => Key::F19, G::F20 => Key::F20, G::F21 => Key::F21,
            G::F22 => Key::F22, G::F23 => Key::F23, G::F24 => Key::F24,
            G::F25 => Key::F25,

            G::Up    => Key::Up,    G::Down  => Key::Down,
            G::Left  => Key::Left,  G::Right => Key::Right,
            G::Home  => Key::Home,  G::End   => Key::End,
            G::PageUp   => Key::PageUp,
            G::PageDown => Key::PageDown,
            G::Insert   => Key::Insert,
            G::Delete   => Key::Delete,

            G::Enter     => Key::Enter,
            G::Backspace => Key::Backspace,
            G::Tab       => Key::Tab,

            G::Escape      => Key::Escape,
            G::PrintScreen => Key::PrintScreen,
            G::ScrollLock  => Key::ScrollLock,
            G::Pause       => Key::Pause,
            G::Menu        => Key::Menu,

            G::LeftShift    => Key::LeftShift,   G::RightShift    => Key::RightShift,
            G::LeftControl  => Key::LeftCtrl,    G::RightControl  => Key::RightCtrl,
            G::LeftAlt      => Key::LeftAlt,     G::RightAlt      => Key::RightAlt,
            G::LeftSuper    => Key::LeftSuper,   G::RightSuper    => Key::RightSuper,

            G::Kp0        => Key::Kp0,      G::Kp1     => Key::Kp1,
            G::Kp2        => Key::Kp2,      G::Kp3     => Key::Kp3,
            G::Kp4        => Key::Kp4,      G::Kp5     => Key::Kp5,
            G::Kp6        => Key::Kp6,      G::Kp7     => Key::Kp7,
            G::Kp8        => Key::Kp8,      G::Kp9     => Key::Kp9,
            G::KpDecimal  => Key::KpDecimal,
            G::KpDivide   => Key::KpDivide,
            G::KpMultiply => Key::KpMultiply,
            G::KpSubtract => Key::KpSubtract,
            G::KpAdd      => Key::KpAdd,
            G::KpEnter    => Key::KpEnter,
            G::KpEqual    => Key::KpEqual,
            G::NumLock    => Key::NumLock,

            G::CapsLock => Key::CapsLock,

            _ => Key::Unknown,
        }
    }
}

#[cfg(feature = "imgui")]
impl TryFrom<Key> for imgui::Key {
    type Error = ();

    fn try_from(k: Key) -> Result<Self, ()> {
        use imgui::Key as I;
        Ok(match k {
            Key::A => I::A,  Key::B => I::B,  Key::C => I::C,
            Key::D => I::D,  Key::E => I::E,  Key::F => I::F,
            Key::G => I::G,  Key::H => I::H,  Key::I => I::I,
            Key::J => I::J,  Key::K => I::K,  Key::L => I::L,
            Key::M => I::M,  Key::N => I::N,  Key::O => I::O,
            Key::P => I::P,  Key::Q => I::Q,  Key::R => I::R,
            Key::S => I::S,  Key::T => I::T,  Key::U => I::U,
            Key::V => I::V,  Key::W => I::W,  Key::X => I::X,
            Key::Y => I::Y,  Key::Z => I::Z,

            Key::Num0 => I::Alpha0, Key::Num1 => I::Alpha1,
            Key::Num2 => I::Alpha2, Key::Num3 => I::Alpha3,
            Key::Num4 => I::Alpha4, Key::Num5 => I::Alpha5,
            Key::Num6 => I::Alpha6, Key::Num7 => I::Alpha7,
            Key::Num8 => I::Alpha8, Key::Num9 => I::Alpha9,

            Key::Apostrophe   => I::Apostrophe,
            Key::Comma        => I::Comma,
            Key::Minus        => I::Minus,
            Key::Period       => I::Period,
            Key::Slash        => I::Slash,
            Key::Semicolon    => I::Semicolon,
            Key::Equal        => I::Equal,
            Key::LeftBracket  => I::LeftBracket,
            Key::Backslash    => I::Backslash,
            Key::RightBracket => I::RightBracket,
            Key::GraveAccent  => I::GraveAccent,

            Key::F1  => I::F1,  Key::F2  => I::F2,  Key::F3  => I::F3,
            Key::F4  => I::F4,  Key::F5  => I::F5,  Key::F6  => I::F6,
            Key::F7  => I::F7,  Key::F8  => I::F8,  Key::F9  => I::F9,
            Key::F10 => I::F10, Key::F11 => I::F11, Key::F12 => I::F12,

            Key::Up    => I::UpArrow,   Key::Down  => I::DownArrow,
            Key::Left  => I::LeftArrow, Key::Right => I::RightArrow,
            Key::Home  => I::Home,      Key::End   => I::End,
            Key::PageUp   => I::PageUp,
            Key::PageDown => I::PageDown,
            Key::Insert   => I::Insert,
            Key::Delete   => I::Delete,

            Key::Space     => I::Space,
            Key::Enter     => I::Enter,
            Key::Backspace => I::Backspace,
            Key::Tab       => I::Tab,

            Key::Escape      => I::Escape,
            Key::PrintScreen => I::PrintScreen,
            Key::Pause       => I::Pause,
            Key::Menu        => I::Menu,

            Key::LeftShift => I::LeftShift, Key::RightShift => I::RightShift,
            Key::LeftCtrl  => I::LeftCtrl,  Key::RightCtrl  => I::RightCtrl,
            Key::LeftAlt   => I::LeftAlt,   Key::RightAlt   => I::RightAlt,
            Key::LeftSuper => I::LeftSuper, Key::RightSuper => I::RightSuper,

            Key::Kp0 => I::Keypad0, Key::Kp1 => I::Keypad1,
            Key::Kp2 => I::Keypad2, Key::Kp3 => I::Keypad3,
            Key::Kp4 => I::Keypad4, Key::Kp5 => I::Keypad5,
            Key::Kp6 => I::Keypad6, Key::Kp7 => I::Keypad7,
            Key::Kp8 => I::Keypad8, Key::Kp9 => I::Keypad9,
            Key::KpDecimal  => I::KeypadDecimal,
            Key::KpDivide   => I::KeypadDivide,
            Key::KpMultiply => I::KeypadMultiply,
            Key::KpSubtract => I::KeypadSubtract,
            Key::KpAdd      => I::KeypadAdd,
            Key::KpEnter    => I::KeypadEnter,
            Key::KpEqual    => I::KeypadEqual,

            Key::CapsLock   => I::CapsLock,
            Key::NumLock    => I::NumLock,
            Key::ScrollLock => I::ScrollLock,

            Key::F13 | Key::F14 | Key::F15 | Key::F16 | Key::F17 | Key::F18
            | Key::F19 | Key::F20 | Key::F21 | Key::F22 | Key::F23 | Key::F24 | Key::F25
            | Key::Unknown => return Err(()),
        })
    }
}

impl From<glfw::MouseButton> for MouseButton {
    fn from(b: glfw::MouseButton) -> Self {
        use glfw::MouseButton as G;
        match b {
            G::Button1 => MouseButton::Button1,
            G::Button2 => MouseButton::Button2,
            G::Button3 => MouseButton::Button3,
            G::Button4 => MouseButton::Button4,
            G::Button5 => MouseButton::Button5,
            G::Button6 => MouseButton::Button6,
            G::Button7 => MouseButton::Button7,
            G::Button8 => MouseButton::Button8,
        }
    }
}

impl From<glfw::Action> for ButtonAction {
    fn from(a: glfw::Action) -> Self {
        match a {
            glfw::Action::Press   => ButtonAction::Press,
            glfw::Action::Release => ButtonAction::Release,
            glfw::Action::Repeat  => ButtonAction::Hold,
        }
    }
}

