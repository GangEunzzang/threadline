//! Key names as agents write them (`Enter`, `Shift+Tab`, `Meta+a`) to DevTools key events.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub key: String,
    pub code: String,
    pub key_code: u32,
    /// What the key types, if anything.
    pub text: Option<String>,
    /// DevTools modifier bits: Alt 1, Control 2, Meta 4, Shift 8.
    pub modifiers: u32,
}

fn named(name: &str) -> Option<(&'static str, &'static str, u32, Option<&'static str>)> {
    Some(match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => ("Enter", "Enter", 13, Some("\r")),
        "tab" => ("Tab", "Tab", 9, None),
        "escape" | "esc" => ("Escape", "Escape", 27, None),
        "backspace" => ("Backspace", "Backspace", 8, None),
        "delete" | "del" => ("Delete", "Delete", 46, None),
        "space" => (" ", "Space", 32, Some(" ")),
        "arrowup" | "up" => ("ArrowUp", "ArrowUp", 38, None),
        "arrowdown" | "down" => ("ArrowDown", "ArrowDown", 40, None),
        "arrowleft" | "left" => ("ArrowLeft", "ArrowLeft", 37, None),
        "arrowright" | "right" => ("ArrowRight", "ArrowRight", 39, None),
        "home" => ("Home", "Home", 36, None),
        "end" => ("End", "End", 35, None),
        "pageup" => ("PageUp", "PageUp", 33, None),
        "pagedown" => ("PageDown", "PageDown", 34, None),
        _ => return None,
    })
}

pub fn parse(spec: &str) -> Result<Key, String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Err("Name a key, like Enter, Tab or Meta+a.".into());
    }
    let (mods, last) = match spec.rsplit_once('+') {
        Some((m, "")) => (m.strip_suffix('+').unwrap_or(m), "+"),
        Some((m, k)) => (m, k),
        None => ("", spec),
    };
    let mut modifiers = 0;
    for m in mods.split('+').filter(|m| !m.is_empty()) {
        modifiers |= match m.to_ascii_lowercase().as_str() {
            "alt" | "option" => 1,
            "control" | "ctrl" => 2,
            "meta" | "cmd" | "command" => 4,
            "shift" => 8,
            other => return Err(format!("{other} isn't a modifier; use Alt, Control, Meta or Shift.")),
        };
    }
    if let Some((key, code, key_code, text)) = named(last) {
        let text = text.filter(|_| modifiers & 7 == 0).map(str::to_string);
        return Ok(Key { key: key.into(), code: code.into(), key_code, text, modifiers });
    }
    if let Some(n) = last.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=12).contains(n)) {
        return Ok(Key { key: format!("F{n}"), code: format!("F{n}"), key_code: 111 + n, text: None, modifiers });
    }
    let mut chars = last.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        return Err(format!("{last} isn't a key I know. Use one character or a name like Enter, Tab, Escape, Backspace, ArrowDown."));
    };
    let shifted = modifiers & 8 != 0;
    let ch = if shifted && c.is_ascii_alphabetic() { c.to_ascii_uppercase() } else { c };
    let upper = c.to_ascii_uppercase();
    let (code, key_code) = if c.is_ascii_alphabetic() {
        (format!("Key{upper}"), upper as u32)
    } else if c.is_ascii_digit() {
        (format!("Digit{c}"), c as u32)
    } else {
        (String::new(), 0)
    };
    let text = if modifiers & 7 == 0 { Some(ch.to_string()) } else { None };
    Ok(Key { key: ch.to_string(), code, key_code, text, modifiers })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_named_keys_chords_and_characters() {
        let enter = parse("Enter").expect("enter");
        assert_eq!((enter.key.as_str(), enter.key_code, enter.text.as_deref()), ("Enter", 13, Some("\r")));
        let back_tab = parse("Shift+Tab").expect("shift tab");
        assert_eq!((back_tab.key.as_str(), back_tab.modifiers), ("Tab", 8));
        let select_all = parse("Meta+a").expect("meta a");
        assert_eq!((select_all.code.as_str(), select_all.modifiers, select_all.text), ("KeyA", 4, None));
        let shout = parse("Shift+a").expect("shift a");
        assert_eq!((shout.key.as_str(), shout.text.as_deref()), ("A", Some("A")));
        assert_eq!(parse("ctrl+shift+k").map(|k| k.modifiers), Ok(10));
        assert_eq!(parse("Control++").map(|k| (k.key, k.modifiers)), Ok(("+".into(), 2)));
        assert_eq!(parse("F5").map(|k| k.key_code), Ok(116));
        assert_eq!(parse("down").map(|k| k.key), Ok("ArrowDown".into()));
        assert!(parse("Hyper+a").is_err());
        assert!(parse("Banana").is_err());
        assert!(parse("").is_err());
    }
}
