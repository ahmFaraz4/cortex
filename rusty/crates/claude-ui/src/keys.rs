//! Keys and mouse → bytes for the program, the same as xterm.js sends them (the terminal of the old app).
use egui::{Key, Modifiers};
use rc_term::vt::term::TermMode;

/// What a pressed key sends; `None`: nothing (its text arrives as `Event::Text`, or the key belongs to the app).
pub fn encode(k: Key, m: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    let ctrl = m.ctrl || m.mac_cmd; let n = 1 + m.shift as u8 + 2 * m.alt as u8 + 4 * ctrl as u8; let plain = n == 1;
    let s = |s: &str| Some(s.as_bytes().to_vec());
    let cur = |c: char| if !plain { Some(format!("\x1b[1;{n}{c}").into_bytes()) } else if mode.contains(TermMode::APP_CURSOR) { Some(format!("\x1bO{c}").into_bytes()) } else { Some(format!("\x1b[{c}").into_bytes()) };
    let tilde = |c: u8| if plain { Some(format!("\x1b[{c}~").into_bytes()) } else { Some(format!("\x1b[{c};{n}~").into_bytes()) };
    let f14 = |c: char| if plain { Some(format!("\x1bO{c}").into_bytes()) } else { Some(format!("\x1b[1;{n}{c}").into_bytes()) };
    match k {
        Key::Backspace => return s(match (ctrl, m.alt) { (false, false) => "\x7f", (true, false) => "\x08", (false, true) => "\x1b\x7f", _ => "\x1b\x08" }),
        Key::Tab => return if m.shift { s("\x1b[Z") } else { s("\t") },
        Key::Enter => return if m.alt { s("\x1b\r") } else { s("\r") },
        Key::Escape => return if m.alt { s("\x1b\x1b") } else { s("\x1b") },
        Key::ArrowUp => return cur('A'), Key::ArrowDown => return cur('B'), Key::ArrowRight => return cur('C'), Key::ArrowLeft => return cur('D'), Key::Home => return cur('H'), Key::End => return cur('F'),
        Key::Insert => return if m.shift || ctrl { None } else { s("\x1b[2~") }, Key::Delete => return tilde(3),
        Key::PageUp | Key::PageDown => { let c = if k == Key::PageUp { 5 } else { 6 }; return if m.shift { None } else if ctrl { tilde(c) } else { Some(format!("\x1b[{c}~").into_bytes()) }; }
        Key::F1 => return f14('P'), Key::F2 => return f14('Q'), Key::F3 => return f14('R'), Key::F4 => return f14('S'),
        Key::F5 => return tilde(15), Key::F6 => return tilde(17), Key::F7 => return tilde(18), Key::F8 => return tilde(19), Key::F9 => return tilde(20), Key::F10 => return tilde(21), Key::F11 => return tilde(23), Key::F12 => return tilde(24),
        _ => {}
    }
    let ch = k.symbol_or_name(); let c = if ch.len() == 1 { ch.as_bytes()[0] } else { match k { Key::Space => b' ', Key::Minus => b'-', _ => 0 } };
    if ctrl && !m.shift && !m.alt {
        return match c { b'A'..=b'Z' => Some(vec![c - 64]), b' ' => Some(vec![0]), b'3'..=b'7' => Some(vec![c - b'3' + 27]), b'8' => Some(vec![127]), b'[' => Some(vec![27]), b'\\' => Some(vec![28]), b']' => Some(vec![29]), _ => None };
    }
    if ctrl && m.shift && !m.alt { return match c { b'2' => Some(vec![0]), b'-' | b'_' => Some(vec![31]), _ => None }; }
    if m.alt && c != 0 {
        if ctrl { return if c.is_ascii_uppercase() { Some(vec![27, c - 64]) } else { None }; }
        let mut c = c.to_ascii_lowercase(); if m.shift && c.is_ascii_lowercase() { c = c.to_ascii_uppercase(); }
        // other characters with Shift depend on the keyboard: their text event carries the right one
        return if m.shift && !c.is_ascii_alphabetic() { None } else { Some(vec![27, c]) };
    }
    None
}
/// Does the terminal keep this key, so that it must not be a shortcut of the app? (Ctrl+C / X / V count too.)
pub fn takes(k: Key, m: Modifiers) -> bool {
    if (m.ctrl || m.mac_cmd) && matches!(k, Key::PageUp | Key::PageDown) { return true; }
    encode(k, m, TermMode::empty()).is_some() || m.shift && matches!(k, Key::PageUp | Key::PageDown | Key::Insert)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mouse { Press(u8), Release(u8), /// with the button held, or 3 = none
    Move(u8), Wheel(bool) }
/// Mouse report for cell (`col`, `row`, from 0), if the program asked for this kind.
pub fn mouse(e: Mouse, col: usize, row: usize, m: Modifiers, mode: TermMode) -> Option<Vec<u8>> {
    if !mode.intersects(TermMode::MOUSE_MODE) { return None; }
    let (mut b, up) = match e {
        Mouse::Press(b) => (b, false), Mouse::Release(b) => (b, true), Mouse::Wheel(up) => (if up { 64 } else { 65 }, false),
        Mouse::Move(b) => { if !(mode.contains(TermMode::MOUSE_MOTION) || mode.contains(TermMode::MOUSE_DRAG) && b < 3) { return None; } (32 + b, false) }
    };
    b += 4 * m.shift as u8 + 8 * m.alt as u8 + 16 * m.ctrl as u8;
    if mode.contains(TermMode::SGR_MOUSE) { return Some(format!("\x1b[<{b};{};{}{}", col + 1, row + 1, if up { 'm' } else { 'M' }).into_bytes()); }
    if col > 222 || row > 222 { return None; }
    if up { b |= 3; }
    Some(vec![27, b'[', b'M', b + 32, col as u8 + 33, row as u8 + 33])
}
#[cfg(test)]
mod tests {
    use super::*;
    const C: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true }; const S: Modifiers = Modifiers::SHIFT; const A: Modifiers = Modifiers::ALT; const N: Modifiers = Modifiers::NONE;
    #[test]
    fn like_xterm() {
        let e = |k, m| encode(k, m, TermMode::empty()).map(|b| String::from_utf8(b).unwrap().replace('\x1b', "^")); let e = |k, m| e(k, m).unwrap_or_else(|| "-".into());
        assert_eq!([e(Key::Enter, N), e(Key::Enter, S), e(Key::Enter, A), e(Key::Tab, S), e(Key::Escape, N), e(Key::Backspace, N), e(Key::Backspace, C)], ["\r", "\r", "^\r", "^[Z", "^", "\x7f", "\x08"]);
        assert_eq!([e(Key::ArrowUp, N), e(Key::ArrowLeft, C), e(Key::ArrowDown, S), e(Key::Home, N), e(Key::End, C | S)], ["^[A", "^[1;5D", "^[1;2B", "^[H", "^[1;6F"]);
        assert_eq!([e(Key::Delete, N), e(Key::Delete, S), e(Key::PageUp, N), e(Key::PageUp, S), e(Key::PageDown, C), e(Key::F1, N), e(Key::F5, S), e(Key::F12, N)], ["^[3~", "^[3;2~", "^[5~", "-", "^[6;5~", "^OP", "^[15;2~", "^[24~"]);
        assert_eq!([e(Key::J, C), e(Key::R, C), e(Key::Space, C), e(Key::Num3, C), e(Key::Num8, C), e(Key::OpenBracket, C), e(Key::B, A), e(Key::B, A | S), e(Key::A, N)], ["\x0a", "\x12", "\0", "^", "\x7f", "^", "^b", "^B", "-"]);
        assert_eq!(encode(Key::ArrowUp, N, TermMode::APP_CURSOR).unwrap(), b"\x1bOA");
    }
    #[test]
    fn app_shortcuts() {
        for (k, m) in [(Key::J, C), (Key::T, C), (Key::W, C), (Key::Tab, C), (Key::Tab, C | S), (Key::S, C), (Key::Num5, C), (Key::Escape, N)] { assert!(takes(k, m), "{k:?}"); }
        for (k, m) in [(Key::H, C | S), (Key::R, C | S), (Key::M, C | S), (Key::G, C | S), (Key::Num1, C), (Key::Num2, C), (Key::Num9, C)] { assert!(!takes(k, m), "{k:?}"); }
    }
    #[test]
    fn reports() {
        let sgr = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
        assert_eq!(mouse(Mouse::Press(0), 4, 2, N, sgr).unwrap(), b"\x1b[<0;5;3M"); assert_eq!(mouse(Mouse::Release(0), 4, 2, N, sgr).unwrap(), b"\x1b[<0;5;3m"); assert_eq!(mouse(Mouse::Wheel(false), 0, 0, C, sgr).unwrap(), b"\x1b[<81;1;1M");
        assert_eq!(mouse(Mouse::Move(0), 0, 0, N, sgr), None); assert_eq!(mouse(Mouse::Press(0), 0, 0, N, TermMode::empty()), None); assert_eq!(mouse(Mouse::Press(2), 0, 0, N, TermMode::MOUSE_REPORT_CLICK).unwrap(), b"\x1b[M\"!!");
    }
}
