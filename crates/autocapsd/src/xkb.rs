use autocaps_core::KeyEventInput;
use evdev::KeyCode;
use tracing::{debug, warn};
use xkbcommon::xkb;

const EVDEV_TO_XKB_OFFSET: u16 = 8;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RmlvoConfig {
    pub rules: String,
    pub model: String,
    pub layout: String,
    pub variant: String,
    pub options: String,
}

pub struct XkbMapper {
    _context: xkb::Context,
    keymap: xkb::Keymap,
    rmlvo: RmlvoConfig,
    active_layout: u32,
}

impl XkbMapper {
    pub fn new(rmlvo: RmlvoConfig) -> anyhow::Result<Self> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = compile_keymap(&context, &rmlvo)?;
        Ok(Self {
            _context: context,
            keymap,
            rmlvo,
            active_layout: 0,
        })
    }

    pub fn update_rmlvo(&mut self, rmlvo: RmlvoConfig) {
        if self.rmlvo == rmlvo {
            return;
        }
        match compile_keymap(&self._context, &rmlvo) {
            Ok(km) => {
                self.keymap = km;
                self.rmlvo = rmlvo;
                let num = self.keymap.num_layouts();
                if num > 0 && self.active_layout >= num {
                    self.active_layout = 0;
                }
                debug!(
                    "Updated XKB keymap: layout='{}', active_index={}",
                    self.rmlvo.layout, self.active_layout
                );
            }
            Err(e) => {
                warn!("Failed to recompile XKB keymap: {e}");
            }
        }
    }

    pub fn set_layout_index(&mut self, index: u32) {
        let num = self.keymap.num_layouts();
        if num > 0 && index < num {
            self.active_layout = index;
        } else if num > 0 {
            self.active_layout = index % num;
        }
    }

    pub fn set_layout_by_name(&mut self, name: &str) -> Option<u32> {
        let target = name.trim();
        let num = self.keymap.num_layouts();
        for idx in 0..num {
            let layout_name = self.keymap.layout_get_name(idx);
            if layout_name.eq_ignore_ascii_case(target) {
                self.active_layout = idx;
                return Some(idx);
            }
        }
        None
    }

    pub fn active_layout_index(&self) -> u32 {
        self.active_layout
    }

    pub fn active_layout_name(&self) -> String {
        let num = self.keymap.num_layouts();
        if num == 0 {
            return "Unknown".to_string();
        }
        let idx = self.active_layout.min(num - 1);
        self.keymap.layout_get_name(idx).to_string()
    }

    /// Returns true if the given evdev key resolves to `Caps_Lock` in the active keymap.
    pub fn is_caps_lock_key(&self, evdev_code: u16) -> bool {
        let kc: xkb::Keycode = (evdev_code + EVDEV_TO_XKB_OFFSET).into();
        let syms = self
            .keymap
            .key_get_syms_by_level(kc, self.active_layout, 0);
        syms.iter()
            .any(|s| s.raw() == xkb::keysyms::KEY_Caps_Lock)
    }

    /// Classifies an evdev key press into `KeyEventInput` using the active XKB layout.
    pub fn classify_key(
        &self,
        key: KeyCode,
        shift_held: bool,
        ctrl_only: bool,
        altgr_held: bool,
        caps_lock: bool,
        has_non_shift_mods: bool,
    ) -> KeyEventInput {
        if ctrl_only && key == KeyCode::KEY_A && !shift_held {
            return KeyEventInput::SelectAll;
        }
        if ctrl_only && key == KeyCode::KEY_X && !shift_held {
            return KeyEventInput::Cut;
        }
        match key {
            KeyCode::KEY_ENTER | KeyCode::KEY_KPENTER => KeyEventInput::Enter { has_non_shift_mods },
            KeyCode::KEY_SPACE => KeyEventInput::Space { has_non_shift_mods },
            KeyCode::KEY_TAB => KeyEventInput::Tab { has_non_shift_mods },
            KeyCode::KEY_BACKSPACE => KeyEventInput::Backspace {
                ctrl_word: ctrl_only && !shift_held,
                has_non_shift_mods: has_non_shift_mods && !(ctrl_only && !shift_held),
            },
            KeyCode::KEY_DELETE => KeyEventInput::Delete { has_non_shift_mods },
            KeyCode::KEY_ESC => KeyEventInput::Escape,
            KeyCode::KEY_LEFT
            | KeyCode::KEY_RIGHT
            | KeyCode::KEY_UP
            | KeyCode::KEY_DOWN
            | KeyCode::KEY_HOME
            | KeyCode::KEY_END
            | KeyCode::KEY_PAGEUP
            | KeyCode::KEY_PAGEDOWN => KeyEventInput::Navigation,
            _ => {
                let xkb_kc: xkb::Keycode = (key.code() + EVDEV_TO_XKB_OFFSET).into();
                let unshifted = self.char_at_level(xkb_kc, 0);
                let shifted = self.char_at_level(xkb_kc, 1);

                let can_auto_capitalize = matches!(
                    (unshifted, shifted),
                    (Some(u), Some(s)) if u.is_alphabetic() && u.is_lowercase() && s.is_uppercase()
                );

                let effective_level = if altgr_held {
                    if shift_held { 3 } else { 2 }
                } else {
                    let cap_shift = if caps_lock && can_auto_capitalize {
                        !shift_held
                    } else {
                        shift_held
                    };
                    if cap_shift { 1 } else { 0 }
                };

                let effective = self.char_at_level(xkb_kc, effective_level);

                KeyEventInput::Char {
                    unshifted_char: unshifted,
                    effective_char: effective,
                    can_auto_capitalize,
                    shift_held,
                    caps_lock,
                    has_non_shift_mods,
                }
            }
        }
    }

    fn char_at_level(&self, kc: xkb::Keycode, level: u32) -> Option<char> {
        let syms = self
            .keymap
            .key_get_syms_by_level(kc, self.active_layout, level);
        let sym = syms.first().copied()?;
        let cp = xkb::keysym_to_utf32(sym);
        if cp == 0 {
            return None;
        }
        let ch = char::from_u32(cp)?;
        if ch.is_control() {
            None
        } else {
            Some(ch)
        }
    }
}

fn compile_keymap(context: &xkb::Context, rmlvo: &RmlvoConfig) -> anyhow::Result<xkb::Keymap> {
    let layout = if rmlvo.layout.trim().is_empty() {
        "us,ru"
    } else {
        rmlvo.layout.as_str()
    };
    let options = if rmlvo.options.trim().is_empty() {
        None
    } else {
        Some(rmlvo.options.clone())
    };
    if let Some(km) = xkb::Keymap::new_from_names(
        context,
        rmlvo.rules.as_str(),
        rmlvo.model.as_str(),
        layout,
        rmlvo.variant.as_str(),
        options,
        xkb::COMPILE_NO_FLAGS,
    ) {
        return Ok(km);
    }

    // Fallback to standard us,ru if custom RMLVO failed
    xkb::Keymap::new_from_names(
        context,
        "",
        "pc105",
        "us,ru",
        "",
        None,
        xkb::COMPILE_NO_FLAGS,
    )
    .ok_or_else(|| anyhow::anyhow!("failed to compile fallback XKB keymap"))
}

pub fn is_modifier_key(key: KeyCode) -> bool {
    matches!(
        key,
        KeyCode::KEY_LEFTSHIFT
            | KeyCode::KEY_RIGHTSHIFT
            | KeyCode::KEY_LEFTCTRL
            | KeyCode::KEY_RIGHTCTRL
            | KeyCode::KEY_LEFTALT
            | KeyCode::KEY_RIGHTALT
            | KeyCode::KEY_LEFTMETA
            | KeyCode::KEY_RIGHTMETA
            | KeyCode::KEY_CAPSLOCK
            | KeyCode::KEY_NUMLOCK
            | KeyCode::KEY_SCROLLLOCK
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xkb_resolves_us_and_ru_layouts() {
        let mut mapper = XkbMapper::new(RmlvoConfig {
            rules: String::new(),
            model: "pc105".to_string(),
            layout: "us,ru".to_string(),
            variant: String::new(),
            options: String::new(),
        })
        .expect("xkb keymap");

        // Layout 0: English (US)
        mapper.set_layout_index(0);
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_A, false, false, false, false, false),
            KeyEventInput::Char {
                unshifted_char: Some('a'),
                effective_char: Some('a'),
                can_auto_capitalize: true,
                shift_held: false,
                caps_lock: false,
                has_non_shift_mods: false,
            }
        );
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_DOT, false, false, false, false, false),
            KeyEventInput::Char {
                unshifted_char: Some('.'),
                effective_char: Some('.'),
                can_auto_capitalize: false,
                shift_held: false,
                caps_lock: false,
                has_non_shift_mods: false,
            }
        );

        // Layout 1: Russian
        mapper.set_layout_index(1);
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_DOT, false, false, false, false, false),
            KeyEventInput::Char {
                unshifted_char: Some('ю'),
                effective_char: Some('ю'),
                can_auto_capitalize: true,
                shift_held: false,
                caps_lock: false,
                has_non_shift_mods: false,
            }
        );
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_SLASH, false, false, false, false, false),
            KeyEventInput::Char {
                unshifted_char: Some('.'),
                effective_char: Some('.'),
                can_auto_capitalize: false,
                shift_held: false,
                caps_lock: false,
                has_non_shift_mods: false,
            }
        );
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_7, true, false, false, false, false),
            KeyEventInput::Char {
                unshifted_char: Some('7'),
                effective_char: Some('?'),
                can_auto_capitalize: false,
                shift_held: true,
                caps_lock: false,
                has_non_shift_mods: false,
            }
        );
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_BACKSPACE, false, true, false, false, true),
            KeyEventInput::Backspace {
                ctrl_word: true,
                has_non_shift_mods: false,
            }
        );
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_A, false, true, false, false, true),
            KeyEventInput::SelectAll
        );
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_X, false, true, false, false, true),
            KeyEventInput::Cut
        );
        assert_eq!(
            mapper.classify_key(KeyCode::KEY_DELETE, false, false, false, false, false),
            KeyEventInput::Delete {
                has_non_shift_mods: false,
            }
        );
    }

    #[test]
    fn xkb_detects_double_quotes_in_both_us_and_ru_layouts() {
        let mut mapper = XkbMapper::new(RmlvoConfig {
            model: "pc105".into(),
            layout: "us, ru".into(),
            options: "grp:alt_shift_toggle".into(),
            ..Default::default()
        })
        .expect("keymap compiles with space after comma");

        // Layout 0 (US): Shift + KEY_APOSTROPHE -> '"'
        mapper.set_layout_index(0);
        if let KeyEventInput::Char { effective_char, .. } =
            mapper.classify_key(KeyCode::KEY_APOSTROPHE, true, false, false, false, false)
        {
            assert_eq!(effective_char, Some('"'));
        } else {
            panic!("expected Char for US quote");
        }

        // Layout 1 (RU): Shift + KEY_2 -> '"'
        mapper.set_layout_index(1);
        assert!(mapper.active_layout_name().to_lowercase().contains("rus"));
        if let KeyEventInput::Char { effective_char, .. } =
            mapper.classify_key(KeyCode::KEY_2, true, false, false, false, false)
        {
            assert_eq!(effective_char, Some('"'));
        } else {
            panic!("expected Char for RU quote");
        }
    }
}
