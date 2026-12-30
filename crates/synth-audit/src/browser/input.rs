// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//! Pure-CDP keyboard, mouse, and touchscreen input synthesis over `Input.*`.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::browser::cdp::CdpConnection;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyDescriptor {
    pub key: String,
    pub code: String,
    pub windows_virtual_key_code: i64,
    pub text: Option<String>,
}

pub fn key_descriptor(input: &str) -> KeyDescriptor {
    match input {
        "ArrowRight" => KeyDescriptor { key: "ArrowRight".into(), code: "ArrowRight".into(), windows_virtual_key_code: 39, text: None },
        "ArrowLeft" => KeyDescriptor { key: "ArrowLeft".into(), code: "ArrowLeft".into(), windows_virtual_key_code: 37, text: None },
        "ArrowUp" => KeyDescriptor { key: "ArrowUp".into(), code: "ArrowUp".into(), windows_virtual_key_code: 38, text: None },
        "ArrowDown" => KeyDescriptor { key: "ArrowDown".into(), code: "ArrowDown".into(), windows_virtual_key_code: 40, text: None },
        "Escape" => KeyDescriptor { key: "Escape".into(), code: "Escape".into(), windows_virtual_key_code: 27, text: None },
        "Enter" => KeyDescriptor { key: "Enter".into(), code: "Enter".into(), windows_virtual_key_code: 13, text: Some("\r".into()) },
        "Space" | " " => KeyDescriptor { key: " ".into(), code: "Space".into(), windows_virtual_key_code: 32, text: Some(" ".into()) },
        "Tab" => KeyDescriptor { key: "Tab".into(), code: "Tab".into(), windows_virtual_key_code: 9, text: None },
        "Backspace" => KeyDescriptor { key: "Backspace".into(), code: "Backspace".into(), windows_virtual_key_code: 8, text: None },
        "Delete" => KeyDescriptor { key: "Delete".into(), code: "Delete".into(), windows_virtual_key_code: 46, text: None },
        "Insert" => KeyDescriptor { key: "Insert".into(), code: "Insert".into(), windows_virtual_key_code: 45, text: None },
        "Home" => KeyDescriptor { key: "Home".into(), code: "Home".into(), windows_virtual_key_code: 36, text: None },
        "End" => KeyDescriptor { key: "End".into(), code: "End".into(), windows_virtual_key_code: 35, text: None },
        "PageUp" => KeyDescriptor { key: "PageUp".into(), code: "PageUp".into(), windows_virtual_key_code: 33, text: None },
        "PageDown" => KeyDescriptor { key: "PageDown".into(), code: "PageDown".into(), windows_virtual_key_code: 34, text: None },
        "Shift" | "ShiftLeft" => KeyDescriptor { key: "Shift".into(), code: "ShiftLeft".into(), windows_virtual_key_code: 16, text: None },
        "ShiftRight" => KeyDescriptor { key: "Shift".into(), code: "ShiftRight".into(), windows_virtual_key_code: 16, text: None },
        "Control" | "ControlLeft" => KeyDescriptor { key: "Control".into(), code: "ControlLeft".into(), windows_virtual_key_code: 17, text: None },
        "ControlRight" => KeyDescriptor { key: "Control".into(), code: "ControlRight".into(), windows_virtual_key_code: 17, text: None },
        "Alt" | "AltLeft" => KeyDescriptor { key: "Alt".into(), code: "AltLeft".into(), windows_virtual_key_code: 18, text: None },
        "AltRight" => KeyDescriptor { key: "Alt".into(), code: "AltRight".into(), windows_virtual_key_code: 18, text: None },
        "Meta" | "MetaLeft" => KeyDescriptor { key: "Meta".into(), code: "MetaLeft".into(), windows_virtual_key_code: 91, text: None },
        "MetaRight" => KeyDescriptor { key: "Meta".into(), code: "MetaRight".into(), windows_virtual_key_code: 92, text: None },
        "CapsLock" => KeyDescriptor { key: "CapsLock".into(), code: "CapsLock".into(), windows_virtual_key_code: 20, text: None },
        // Function keys F1..F12
        "F1" => KeyDescriptor { key: "F1".into(), code: "F1".into(), windows_virtual_key_code: 112, text: None },
        "F2" => KeyDescriptor { key: "F2".into(), code: "F2".into(), windows_virtual_key_code: 113, text: None },
        "F3" => KeyDescriptor { key: "F3".into(), code: "F3".into(), windows_virtual_key_code: 114, text: None },
        "F4" => KeyDescriptor { key: "F4".into(), code: "F4".into(), windows_virtual_key_code: 115, text: None },
        "F5" => KeyDescriptor { key: "F5".into(), code: "F5".into(), windows_virtual_key_code: 116, text: None },
        "F6" => KeyDescriptor { key: "F6".into(), code: "F6".into(), windows_virtual_key_code: 117, text: None },
        "F7" => KeyDescriptor { key: "F7".into(), code: "F7".into(), windows_virtual_key_code: 118, text: None },
        "F8" => KeyDescriptor { key: "F8".into(), code: "F8".into(), windows_virtual_key_code: 119, text: None },
        "F9" => KeyDescriptor { key: "F9".into(), code: "F9".into(), windows_virtual_key_code: 120, text: None },
        "F10" => KeyDescriptor { key: "F10".into(), code: "F10".into(), windows_virtual_key_code: 121, text: None },
        "F11" => KeyDescriptor { key: "F11".into(), code: "F11".into(), windows_virtual_key_code: 122, text: None },
        "F12" => KeyDescriptor { key: "F12".into(), code: "F12".into(), windows_virtual_key_code: 123, text: None },
        // Numpad keys
        "Numpad0" => KeyDescriptor { key: "0".into(), code: "Numpad0".into(), windows_virtual_key_code: 96, text: Some("0".into()) },
        "Numpad1" => KeyDescriptor { key: "1".into(), code: "Numpad1".into(), windows_virtual_key_code: 97, text: Some("1".into()) },
        "Numpad2" => KeyDescriptor { key: "2".into(), code: "Numpad2".into(), windows_virtual_key_code: 98, text: Some("2".into()) },
        "Numpad3" => KeyDescriptor { key: "3".into(), code: "Numpad3".into(), windows_virtual_key_code: 99, text: Some("3".into()) },
        "Numpad4" => KeyDescriptor { key: "4".into(), code: "Numpad4".into(), windows_virtual_key_code: 100, text: Some("4".into()) },
        "Numpad5" => KeyDescriptor { key: "5".into(), code: "Numpad5".into(), windows_virtual_key_code: 101, text: Some("5".into()) },
        "Numpad6" => KeyDescriptor { key: "6".into(), code: "Numpad6".into(), windows_virtual_key_code: 102, text: Some("6".into()) },
        "Numpad7" => KeyDescriptor { key: "7".into(), code: "Numpad7".into(), windows_virtual_key_code: 103, text: Some("7".into()) },
        "Numpad8" => KeyDescriptor { key: "8".into(), code: "Numpad8".into(), windows_virtual_key_code: 104, text: Some("8".into()) },
        "Numpad9" => KeyDescriptor { key: "9".into(), code: "Numpad9".into(), windows_virtual_key_code: 105, text: Some("9".into()) },
        "NumpadMultiply" => KeyDescriptor { key: "*".into(), code: "NumpadMultiply".into(), windows_virtual_key_code: 106, text: Some("*".into()) },
        "NumpadAdd" => KeyDescriptor { key: "+".into(), code: "NumpadAdd".into(), windows_virtual_key_code: 107, text: Some("+".into()) },
        "NumpadSubtract" => KeyDescriptor { key: "-".into(), code: "NumpadSubtract".into(), windows_virtual_key_code: 109, text: Some("-".into()) },
        "NumpadDecimal" => KeyDescriptor { key: ".".into(), code: "NumpadDecimal".into(), windows_virtual_key_code: 110, text: Some(".".into()) },
        "NumpadDivide" => KeyDescriptor { key: "/".into(), code: "NumpadDivide".into(), windows_virtual_key_code: 111, text: Some("/".into()) },
        "NumpadEnter" => KeyDescriptor { key: "Enter".into(), code: "NumpadEnter".into(), windows_virtual_key_code: 13, text: Some("\r".into()) },
        // Punctuation and shifted symbols
        "-" | "Minus" => KeyDescriptor { key: "-".into(), code: "Minus".into(), windows_virtual_key_code: 189, text: Some("-".into()) },
        "_" => KeyDescriptor { key: "_".into(), code: "Minus".into(), windows_virtual_key_code: 189, text: Some("_".into()) },
        "=" | "Equal" => KeyDescriptor { key: "=".into(), code: "Equal".into(), windows_virtual_key_code: 187, text: Some("=".into()) },
        "+" => KeyDescriptor { key: "+".into(), code: "Equal".into(), windows_virtual_key_code: 187, text: Some("+".into()) },
        "/" | "Slash" => KeyDescriptor { key: "/".into(), code: "Slash".into(), windows_virtual_key_code: 191, text: Some("/".into()) },
        "?" => KeyDescriptor { key: "?".into(), code: "Slash".into(), windows_virtual_key_code: 191, text: Some("?".into()) },
        "." | "Period" => KeyDescriptor { key: ".".into(), code: "Period".into(), windows_virtual_key_code: 190, text: Some(".".into()) },
        ">" => KeyDescriptor { key: ">".into(), code: "Period".into(), windows_virtual_key_code: 190, text: Some(">".into()) },
        "," | "Comma" => KeyDescriptor { key: ",".into(), code: "Comma".into(), windows_virtual_key_code: 188, text: Some(",".into()) },
        "<" => KeyDescriptor { key: "<".into(), code: "Comma".into(), windows_virtual_key_code: 188, text: Some("<".into()) },
        ";" | "Semicolon" => KeyDescriptor { key: ";".into(), code: "Semicolon".into(), windows_virtual_key_code: 186, text: Some(";".into()) },
        ":" => KeyDescriptor { key: ":".into(), code: "Semicolon".into(), windows_virtual_key_code: 186, text: Some(":".into()) },
        "'" | "Quote" => KeyDescriptor { key: "'".into(), code: "Quote".into(), windows_virtual_key_code: 222, text: Some("'".into()) },
        "\"" => KeyDescriptor { key: "\"".into(), code: "Quote".into(), windows_virtual_key_code: 222, text: Some("\"".into()) },
        "[" | "BracketLeft" => KeyDescriptor { key: "[".into(), code: "BracketLeft".into(), windows_virtual_key_code: 219, text: Some("[".into()) },
        "{" => KeyDescriptor { key: "{".into(), code: "BracketLeft".into(), windows_virtual_key_code: 219, text: Some("{".into()) },
        "]" | "BracketRight" => KeyDescriptor { key: "]".into(), code: "BracketRight".into(), windows_virtual_key_code: 221, text: Some("]".into()) },
        "}" => KeyDescriptor { key: "}".into(), code: "BracketRight".into(), windows_virtual_key_code: 221, text: Some("}".into()) },
        "\\" | "Backslash" => KeyDescriptor { key: "\\".into(), code: "Backslash".into(), windows_virtual_key_code: 220, text: Some("\\".into()) },
        "|" => KeyDescriptor { key: "|".into(), code: "Backslash".into(), windows_virtual_key_code: 220, text: Some("|".into()) },
        "`" | "Backquote" => KeyDescriptor { key: "`".into(), code: "Backquote".into(), windows_virtual_key_code: 192, text: Some("`".into()) },
        "~" => KeyDescriptor { key: "~".into(), code: "Backquote".into(), windows_virtual_key_code: 192, text: Some("~".into()) },
        "!" => KeyDescriptor { key: "!".into(), code: "Digit1".into(), windows_virtual_key_code: 49, text: Some("!".into()) },
        "@" => KeyDescriptor { key: "@".into(), code: "Digit2".into(), windows_virtual_key_code: 50, text: Some("@".into()) },
        "#" => KeyDescriptor { key: "#".into(), code: "Digit3".into(), windows_virtual_key_code: 51, text: Some("#".into()) },
        "$" => KeyDescriptor { key: "$".into(), code: "Digit4".into(), windows_virtual_key_code: 52, text: Some("$".into()) },
        "%" => KeyDescriptor { key: "%".into(), code: "Digit5".into(), windows_virtual_key_code: 53, text: Some("%".into()) },
        "^" => KeyDescriptor { key: "^".into(), code: "Digit6".into(), windows_virtual_key_code: 54, text: Some("^".into()) },
        "&" => KeyDescriptor { key: "&".into(), code: "Digit7".into(), windows_virtual_key_code: 55, text: Some("&".into()) },
        "*" => KeyDescriptor { key: "*".into(), code: "Digit8".into(), windows_virtual_key_code: 56, text: Some("*".into()) },
        "(" => KeyDescriptor { key: "(".into(), code: "Digit9".into(), windows_virtual_key_code: 57, text: Some("(".into()) },
        ")" => KeyDescriptor { key: ")".into(), code: "Digit0".into(), windows_virtual_key_code: 48, text: Some(")".into()) },
        other => {
            if let Some(rest) = other.strip_prefix("Key") {
                if rest.len() == 1 && rest.as_bytes()[0].is_ascii_alphabetic() {
                    let ch = rest.to_ascii_lowercase();
                    let upper = rest.to_ascii_uppercase();
                    return KeyDescriptor { key: ch.clone(), code: format!("Key{upper}"), windows_virtual_key_code: upper.as_bytes()[0] as i64, text: Some(ch) };
                }
            }
            if let Some(rest) = other.strip_prefix("Digit") {
                if rest.len() == 1 && rest.as_bytes()[0].is_ascii_digit() {
                    return KeyDescriptor { key: rest.into(), code: format!("Digit{rest}"), windows_virtual_key_code: rest.as_bytes()[0] as i64, text: Some(rest.into()) };
                }
            }
            if other.len() == 1 {
                let ch = other.chars().next().unwrap();
                if ch.is_ascii_alphabetic() {
                    let upper = ch.to_ascii_uppercase();
                    return KeyDescriptor { key: other.into(), code: format!("Key{upper}"), windows_virtual_key_code: upper as i64, text: Some(other.into()) };
                }
                if ch.is_ascii_digit() {
                    return KeyDescriptor { key: other.into(), code: format!("Digit{ch}"), windows_virtual_key_code: ch as i64, text: Some(other.into()) };
                }
                return KeyDescriptor { key: other.into(), code: String::new(), windows_virtual_key_code: 0, text: Some(other.into()) };
            }
            KeyDescriptor { key: other.into(), code: other.into(), windows_virtual_key_code: 0, text: None }
        }
    }
}

/// Parse a key chord string such as `"Control+Shift+I"`, `"Meta+a"`, or `"Alt+Enter"`
/// into `(cdp_modifier_mask, key)`.
///
/// CDP modifier bits: `Alt = 1`, `Control = 2`, `Meta = 4`, `Shift = 8`.
pub fn parse_chord(chord: &str) -> Result<(u32, String)> {
    let trimmed = chord.trim();
    if trimmed.is_empty() {
        bail!("empty key chord");
    }
    if trimmed == "+" {
        return Ok((0, "+".to_string()));
    }

    let (tokens, forced_plus) = if let Some(prefix) = trimmed.strip_suffix("++") {
        (prefix.split('+').collect::<Vec<_>>(), true)
    } else {
        (trimmed.split('+').collect::<Vec<_>>(), false)
    };

    let mut modifiers: u32 = 0;
    let mut main_key: Option<String> = if forced_plus {
        Some("+".to_string())
    } else {
        None
    };

    for raw in tokens {
        let part = raw.trim();
        if part.is_empty() {
            bail!("invalid empty token in key chord '{chord}'");
        }
        match part.to_ascii_lowercase().as_str() {
            "alt" | "option" => modifiers |= 1,
            "control" | "ctrl" => modifiers |= 2,
            "meta" | "cmd" | "command" | "super" | "win" => modifiers |= 4,
            "shift" => modifiers |= 8,
            "controlormeta" => {
                if cfg!(target_os = "macos") {
                    modifiers |= 4;
                } else {
                    modifiers |= 2;
                }
            }
            _ => {
                if main_key.is_some() {
                    bail!("key chord '{chord}' specifies multiple main keys");
                }
                main_key = Some(part.to_string());
            }
        }
    }

    let Some(key) = main_key else {
        bail!("key chord '{chord}' is missing a main key");
    };
    Ok((modifiers, key))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum MouseButton {
    #[default]
    Left,
    Middle,
    Right,
}

impl MouseButton {
    pub fn as_cdp(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Middle => "middle",
            Self::Right => "right",
        }
    }

    pub fn buttons_mask(self) -> i64 {
        match self {
            Self::Left => 1,
            Self::Right => 2,
            Self::Middle => 4,
        }
    }
}

#[derive(Clone)]
pub struct Keyboard {
    cdp: Arc<CdpConnection>,
    session_id: String,
    timeout: Duration,
}

impl Keyboard {
    pub(crate) fn new(cdp: Arc<CdpConnection>, session_id: String, timeout: Duration) -> Self {
        Self { cdp, session_id, timeout }
    }

    pub fn down_with_modifiers(&self, key: &str, modifiers: i64) -> Result<()> {
        let desc = key_descriptor(key);
        let mut params = json!({
            "type": if desc.text.is_some() && modifiers == 0 { "keyDown" } else { "rawKeyDown" },
            "key": desc.key,
            "code": desc.code,
            "modifiers": modifiers,
            "windowsVirtualKeyCode": desc.windows_virtual_key_code,
            "nativeVirtualKeyCode": desc.windows_virtual_key_code,
        });
        if modifiers == 0 {
            if let Some(txt) = desc.text {
                params["text"] = json!(txt);
                params["unmodifiedText"] = json!(txt);
            }
        }
        self.cdp.send(Some(&self.session_id), "Input.dispatchKeyEvent", params, self.timeout)?;
        Ok(())
    }

    pub fn down(&self, key: &str) -> Result<()> {
        self.down_with_modifiers(key, 0)
    }

    pub fn up_with_modifiers(&self, key: &str, modifiers: i64) -> Result<()> {
        let desc = key_descriptor(key);
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchKeyEvent",
            json!({
                "type": "keyUp",
                "key": desc.key,
                "code": desc.code,
                "modifiers": modifiers,
                "windowsVirtualKeyCode": desc.windows_virtual_key_code,
                "nativeVirtualKeyCode": desc.windows_virtual_key_code,
            }),
            self.timeout,
        )?;
        Ok(())
    }

    pub fn up(&self, key: &str) -> Result<()> {
        self.up_with_modifiers(key, 0)
    }

    pub fn press(&self, key: &str) -> Result<()> {
        self.down(key)?;
        self.up(key)
    }

    /// Press a chord such as `Control+a` or `Shift+Tab` using an explicit CDP modifier mask.
    pub fn press_with_modifiers(&self, key: &str, modifiers: i64) -> Result<()> {
        self.down_with_modifiers(key, modifiers)?;
        self.up_with_modifiers(key, modifiers)
    }

    /// Parse and press a human-readable chord such as `"Control+Shift+I"`, `"Meta+a"`, or `"Alt+Enter"`.
    pub fn press_chord(&self, chord: &str) -> Result<()> {
        let (mods, key) = parse_chord(chord)?;
        if mods == 0 {
            return self.press(&key);
        }
        let ordered: &[(u32, &str)] = &[(1, "Alt"), (2, "Control"), (4, "Meta"), (8, "Shift")];
        let mut active: u32 = 0;
        let mut held: Vec<(u32, &str)> = Vec::new();
        for &(bit, name) in ordered {
            if mods & bit != 0 {
                active |= bit;
                self.down_with_modifiers(name, active as i64)?;
                held.push((bit, name));
            }
        }
        let res = self.press_with_modifiers(&key, mods as i64);
        for &(bit, name) in held.iter().rev() {
            active &= !bit;
            let _ = self.up_with_modifiers(name, active as i64);
        }
        res
    }

    pub fn type_text(&self, text: &str) -> Result<()> {
        self.cdp.send(
            Some(&self.session_id),
            "Input.insertText",
            json!({ "text": text }),
            self.timeout,
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct Mouse {
    cdp: Arc<CdpConnection>,
    session_id: String,
    timeout: Duration,
    pos: Arc<Mutex<(f64, f64)>>,
    pressed_mask: Arc<Mutex<i64>>,
}

impl Mouse {
    pub(crate) fn new(cdp: Arc<CdpConnection>, session_id: String, timeout: Duration) -> Self {
        Self {
            cdp,
            session_id,
            timeout,
            pos: Arc::new(Mutex::new((0.0, 0.0))),
            pressed_mask: Arc::new(Mutex::new(0)),
        }
    }

    pub fn move_to(&self, x: f64, y: f64, steps: u32) -> Result<()> {
        let (sx, sy) = self.pos.lock().map(|g| *g).unwrap_or((0.0, 0.0));
        let buttons = self.pressed_mask.lock().map(|g| *g).unwrap_or(0);
        let n = steps.max(1);
        for i in 1..=n {
            let t = (i as f64) / (n as f64);
            self.cdp.send(
                Some(&self.session_id),
                "Input.dispatchMouseEvent",
                json!({
                    "type": "mouseMoved",
                    "x": sx + (x - sx) * t,
                    "y": sy + (y - sy) * t,
                    "buttons": buttons,
                }),
                self.timeout,
            )?;
        }
        if let Ok(mut g) = self.pos.lock() {
            *g = (x, y);
        }
        Ok(())
    }

    pub fn down(&self, button: MouseButton) -> Result<()> {
        let (x, y) = self.pos.lock().map(|g| *g).unwrap_or((0.0, 0.0));
        let mask = {
            let mut g = self.pressed_mask.lock().unwrap_or_else(|e| e.into_inner());
            *g |= button.buttons_mask();
            *g
        };
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchMouseEvent",
            json!({
                "type": "mousePressed",
                "x": x,
                "y": y,
                "button": button.as_cdp(),
                "buttons": mask,
                "clickCount": 1,
            }),
            self.timeout,
        )?;
        Ok(())
    }

    pub fn up(&self, button: MouseButton) -> Result<()> {
        let (x, y) = self.pos.lock().map(|g| *g).unwrap_or((0.0, 0.0));
        let mask = {
            let mut g = self.pressed_mask.lock().unwrap_or_else(|e| e.into_inner());
            *g &= !button.buttons_mask();
            *g
        };
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseReleased",
                "x": x,
                "y": y,
                "button": button.as_cdp(),
                "buttons": mask,
                "clickCount": 1,
            }),
            self.timeout,
        )?;
        Ok(())
    }

    pub fn click(&self, x: f64, y: f64, button: MouseButton) -> Result<()> {
        self.move_to(x, y, 1)?;
        self.down(button)?;
        self.up(button)
    }

    pub fn dblclick(&self, x: f64, y: f64, button: MouseButton) -> Result<()> {
        self.move_to(x, y, 1)?;
        for click_count in [1_i64, 2_i64] {
            let press_mask = {
                let mut g = self.pressed_mask.lock().unwrap_or_else(|e| e.into_inner());
                *g |= button.buttons_mask();
                *g
            };
            self.cdp.send(
                Some(&self.session_id),
                "Input.dispatchMouseEvent",
                json!({
                    "type": "mousePressed",
                    "x": x,
                    "y": y,
                    "button": button.as_cdp(),
                    "buttons": press_mask,
                    "clickCount": click_count,
                }),
                self.timeout,
            )?;
            let release_mask = {
                let mut g = self.pressed_mask.lock().unwrap_or_else(|e| e.into_inner());
                *g &= !button.buttons_mask();
                *g
            };
            self.cdp.send(
                Some(&self.session_id),
                "Input.dispatchMouseEvent",
                json!({
                    "type": "mouseReleased",
                    "x": x,
                    "y": y,
                    "button": button.as_cdp(),
                    "buttons": release_mask,
                    "clickCount": click_count,
                }),
                self.timeout,
            )?;
        }
        Ok(())
    }

    pub fn hover(&self, x: f64, y: f64) -> Result<()> {
        self.move_to(x, y, 1)
    }

    pub fn drag(&self, x1: f64, y1: f64, x2: f64, y2: f64, steps: u32) -> Result<()> {
        self.move_to(x1, y1, 1)?;
        self.down(MouseButton::Left)?;
        let res = self.move_to(x2, y2, steps.max(1));
        let up_res = self.up(MouseButton::Left);
        res.and(up_res)
    }

    pub fn wheel(&self, delta_x: f64, delta_y: f64) -> Result<()> {
        let (x, y) = self.pos.lock().map(|g| *g).unwrap_or((0.0, 0.0));
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseWheel",
                "x": x,
                "y": y,
                "deltaX": delta_x,
                "deltaY": delta_y,
            }),
            self.timeout,
        )?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct Touchscreen {
    cdp: Arc<CdpConnection>,
    session_id: String,
    timeout: Duration,
}

impl Touchscreen {
    pub(crate) fn new(cdp: Arc<CdpConnection>, session_id: String, timeout: Duration) -> Self {
        Self { cdp, session_id, timeout }
    }

    pub fn tap(&self, x: f64, y: f64) -> Result<()> {
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchTouchEvent",
            json!({ "type": "touchStart", "touchPoints": [{ "x": x, "y": y }] }),
            self.timeout,
        )?;
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchTouchEvent",
            json!({ "type": "touchEnd", "touchPoints": [] }),
            self.timeout,
        )?;
        Ok(())
    }

    pub fn swipe(&self, x1: f64, y1: f64, x2: f64, y2: f64, steps: u32) -> Result<()> {
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchTouchEvent",
            json!({ "type": "touchStart", "touchPoints": [{ "id": 0, "x": x1, "y": y1 }] }),
            self.timeout,
        )?;
        let n = steps.max(1);
        for i in 1..=n {
            let t = (i as f64) / (n as f64);
            self.cdp.send(
                Some(&self.session_id),
                "Input.dispatchTouchEvent",
                json!({
                    "type": "touchMove",
                    "touchPoints": [{
                        "id": 0,
                        "x": x1 + (x2 - x1) * t,
                        "y": y1 + (y2 - y1) * t,
                    }],
                }),
                self.timeout,
            )?;
        }
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchTouchEvent",
            json!({ "type": "touchEnd", "touchPoints": [] }),
            self.timeout,
        )?;
        Ok(())
    }

    pub fn pinch(&self, cx: f64, cy: f64, start_dist: f64, end_dist: f64, steps: u32) -> Result<()> {
        let start_r = start_dist / 2.0;
        let end_r = end_dist / 2.0;
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchTouchEvent",
            json!({
                "type": "touchStart",
                "touchPoints": [
                    { "id": 0, "x": cx - start_r, "y": cy },
                    { "id": 1, "x": cx + start_r, "y": cy },
                ],
            }),
            self.timeout,
        )?;
        let n = steps.max(1);
        for i in 1..=n {
            let t = (i as f64) / (n as f64);
            let r = start_r + (end_r - start_r) * t;
            self.cdp.send(
                Some(&self.session_id),
                "Input.dispatchTouchEvent",
                json!({
                    "type": "touchMove",
                    "touchPoints": [
                        { "id": 0, "x": cx - r, "y": cy },
                        { "id": 1, "x": cx + r, "y": cy },
                    ],
                }),
                self.timeout,
            )?;
        }
        self.cdp.send(
            Some(&self.session_id),
            "Input.dispatchTouchEvent",
            json!({ "type": "touchEnd", "touchPoints": [] }),
            self.timeout,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_descriptor_maps_common_keys() {
        assert_eq!(key_descriptor("ArrowRight").windows_virtual_key_code, 39);
        assert_eq!(key_descriptor("w").code, "KeyW");
        assert_eq!(key_descriptor("KeyW").key, "w");
        assert_eq!(key_descriptor("Space").windows_virtual_key_code, 32);
        assert_eq!(key_descriptor("Digit7").key, "7");
    }

    #[test]
    fn key_descriptor_maps_function_numpad_and_punctuation_keys() {
        assert_eq!(key_descriptor("F1").windows_virtual_key_code, 112);
        assert_eq!(key_descriptor("F12").windows_virtual_key_code, 123);
        assert_eq!(key_descriptor("Numpad0").windows_virtual_key_code, 96);
        assert_eq!(key_descriptor("Numpad9").windows_virtual_key_code, 105);
        assert_eq!(key_descriptor("Numpad9").key, "9");

        for (k, code, vk) in [
            ("-", "Minus", 189),
            ("=", "Equal", 187),
            ("/", "Slash", 191),
            (".", "Period", 190),
            (",", "Comma", 188),
            (";", "Semicolon", 186),
            ("'", "Quote", 222),
            ("[", "BracketLeft", 219),
            ("]", "BracketRight", 221),
            ("\\", "Backslash", 220),
            ("`", "Backquote", 192),
            ("!", "Digit1", 49),
            ("@", "Digit2", 50),
            ("#", "Digit3", 51),
            ("$", "Digit4", 52),
            ("%", "Digit5", 53),
            ("^", "Digit6", 54),
            ("&", "Digit7", 55),
            ("*", "Digit8", 56),
            ("(", "Digit9", 57),
            (")", "Digit0", 48),
            ("?", "Slash", 191),
            ("~", "Backquote", 192),
        ] {
            let desc = key_descriptor(k);
            assert_eq!(desc.code, code, "key {k}");
            assert_eq!(desc.windows_virtual_key_code, vk, "key {k}");
            assert_eq!(desc.text.as_deref(), Some(k), "key {k}");
        }
    }

    #[test]
    fn parse_chord_handles_modifiers_and_edge_cases() {
        assert_eq!(parse_chord("Control+Shift+I").unwrap(), (2 | 8, "I".into()));
        assert_eq!(parse_chord("Meta+a").unwrap(), (4, "a".into()));
        assert_eq!(parse_chord("Alt+Enter").unwrap(), (1, "Enter".into()));
        assert_eq!(parse_chord("Ctrl+Alt+Delete").unwrap(), (1 | 2, "Delete".into()));
        assert_eq!(parse_chord("Enter").unwrap(), (0, "Enter".into()));
        assert_eq!(parse_chord("Control++").unwrap(), (2, "+".into()));
        assert_eq!(parse_chord("+").unwrap(), (0, "+".into()));
        assert!(parse_chord("").is_err());
        assert!(parse_chord("Control").is_err());
        assert!(parse_chord("Control+a+b").is_err());
    }
}
