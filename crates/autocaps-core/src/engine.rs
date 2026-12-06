use crate::config::Config;
use std::collections::{HashSet, VecDeque};

const MAX_HISTORY: usize = 4096;

/// Built-in English abbreviations (lowercase, without trailing dot).
const EN_ABBREVIATIONS: &[&str] = &[
    "mr", "mrs", "ms", "dr", "prof", "sr", "jr", "st", "vs", "etc", "eg", "ie", "al", "fig",
    "vol", "no", "approx", "est", "dept", "inc", "ltd", "co", "corp", "rev", "gen", "col", "lt",
    "sgt", "capt", "jan", "feb", "mar", "apr", "aug", "sep", "sept", "oct", "nov", "dec", "mon",
    "tue", "wed", "thu", "fri", "sat", "sun", "ave", "blvd", "rd", "ln", "pp", "pg", "ch", "sec",
    "ed", "eds", "trans", "cf", "viz", "op", "cit", "et",
];

/// Built-in Russian abbreviations (lowercase, without trailing dot).
const RU_ABBREVIATIONS: &[&str] = &[
    "г", "гг", "ул", "пр", "пер", "пл", "д", "кв", "стр", "корп", "рис", "табл", "см", "ср",
    "напр", "прим", "ред", "изд", "тыс", "млн", "млрд", "руб", "коп", "кг", "мг", "мм", "км",
    "шт", "экз", "тел", "им", "обл", "пос", "дер", "в", "вв", "др", "проч", "ст", "гл", "разд",
    "п", "пп", "ч", "т", "акад", "доц", "проф", "тов", "гр",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyEventInput {
    Char {
        unshifted_char: Option<char>,
        effective_char: Option<char>,
        can_auto_capitalize: bool,
        shift_held: bool,
        caps_lock: bool,
        has_non_shift_mods: bool,
    },
    Enter {
        has_non_shift_mods: bool,
    },
    Space {
        has_non_shift_mods: bool,
    },
    Tab {
        has_non_shift_mods: bool,
    },
    Backspace {
        ctrl_word: bool,
        has_non_shift_mods: bool,
    },
    Delete {
        has_non_shift_mods: bool,
    },
    SelectAll,
    Cut,
    Escape,
    Navigation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineDecision {
    pub inject_shift: bool,
}

#[derive(Debug, Clone, Copy)]
struct HistoryItem {
    ch: char,
    prev_capitalize_next: bool,
    prev_sentence_ended: bool,
    prev_sentence_ended_ellipsis: bool,
}

/// Tracks whether the start of `history` (or empty `history`) is a known text/line start
/// or an unknown editing position (e.g. after arrow-key navigation or buffer overflow).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BufferOrigin {
    ConfirmedStart,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct EngineSettings {
    pub enabled: bool,
    pub capitalize_after_sentence: bool,
    pub capitalize_after_enter: bool,
    pub capitalize_on_focus: bool,
    pub capitalize_after_ellipsis: bool,
    pub ignore_urls_and_emails: bool,
    pub ignore_numbers: bool,
    pub custom_abbreviations: HashSet<String>,
}

impl From<&Config> for EngineSettings {
    fn from(cfg: &Config) -> Self {
        let custom_abbreviations = cfg
            .exclusions
            .custom_abbreviations
            .iter()
            .map(|s| s.trim().trim_end_matches('.').to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        Self {
            enabled: cfg.general.enabled,
            capitalize_after_sentence: cfg.general.capitalize_after_sentence,
            capitalize_after_enter: cfg.general.capitalize_after_enter,
            capitalize_on_focus: cfg.general.capitalize_on_focus,
            capitalize_after_ellipsis: cfg.general.capitalize_after_ellipsis,
            ignore_urls_and_emails: cfg.general.ignore_urls_and_emails,
            ignore_numbers: cfg.general.ignore_numbers,
            custom_abbreviations,
        }
    }
}

/// Pure, zero-I/O capitalization state machine.
/// Keeps only a bounded in-memory rolling buffer (`<= 4096` chars) that is never logged or persisted.
#[derive(Debug)]
pub struct AutoCapsEngine {
    settings: EngineSettings,
    capitalize_next: bool,
    confirmed_start_cap: bool,
    sentence_ended: bool,
    sentence_ended_ellipsis: bool,
    just_selected_all: bool,
    origin: BufferOrigin,
    history: VecDeque<HistoryItem>,
}

impl AutoCapsEngine {
    pub fn new(settings: EngineSettings) -> Self {
        let start_cap = settings.enabled && settings.capitalize_after_sentence;
        Self {
            settings,
            capitalize_next: start_cap,
            confirmed_start_cap: start_cap,
            sentence_ended: false,
            sentence_ended_ellipsis: false,
            just_selected_all: false,
            origin: if start_cap {
                BufferOrigin::ConfirmedStart
            } else {
                BufferOrigin::Unknown
            },
            history: VecDeque::with_capacity(128),
        }
    }

    pub fn update_settings(&mut self, settings: EngineSettings) {
        let was_enabled = self.settings.enabled;
        self.settings = settings;
        if !self.settings.enabled {
            self.reset_unknown();
        } else if !was_enabled {
            self.reset_confirmed_start(self.settings.capitalize_after_sentence);
        }
    }

    pub fn is_capitalize_next(&self) -> bool {
        self.capitalize_next
    }

    /// Called when the active window changes or keyboard context is reset.
    pub fn on_window_focus_changed(&mut self, is_excluded: bool) {
        if !self.settings.enabled || is_excluded {
            self.reset_unknown();
        } else {
            let cap = self.settings.capitalize_on_focus && self.settings.capitalize_after_sentence;
            self.reset_confirmed_start(cap);
        }
    }

    /// Clears rolling token buffer and resets to a confirmed start boundary.
    pub fn reset_confirmed_start(&mut self, capitalize_next: bool) {
        self.history.clear();
        self.sentence_ended = false;
        self.sentence_ended_ellipsis = false;
        self.just_selected_all = false;
        self.origin = BufferOrigin::ConfirmedStart;
        self.confirmed_start_cap = capitalize_next;
        self.capitalize_next = capitalize_next;
    }

    /// Clears rolling token buffer and marks context origin as unknown (e.g. cursor navigation).
    pub fn reset_unknown(&mut self) {
        self.history.clear();
        self.sentence_ended = false;
        self.sentence_ended_ellipsis = false;
        self.just_selected_all = false;
        self.origin = BufferOrigin::Unknown;
        self.confirmed_start_cap = false;
        self.capitalize_next = false;
    }

    /// Backwards-compatible helper: resets to confirmed start if `capitalize_next` is true, else unknown.
    pub fn reset_context(&mut self, capitalize_next: bool) {
        if capitalize_next {
            self.reset_confirmed_start(true);
        } else {
            self.reset_unknown();
        }
    }

    /// Applies `count` repeated Backspace events efficiently (e.g. compositor auto-repeat on hold).
    pub fn process_backspace_repeat(&mut self, count: usize) {
        for _ in 0..count {
            self.process_key(KeyEventInput::Backspace {
                ctrl_word: false,
                has_non_shift_mods: false,
            });
            if self.history.is_empty() {
                break;
            }
        }
    }

    /// Processes a key press event and returns whether Shift should be injected.
    pub fn process_key(&mut self, input: KeyEventInput) -> EngineDecision {
        if !self.settings.enabled {
            return EngineDecision {
                inject_shift: false,
            };
        }

        match input {
            KeyEventInput::SelectAll => {
                self.history.clear();
                self.sentence_ended = false;
                self.sentence_ended_ellipsis = false;
                self.just_selected_all = true;
                self.origin = BufferOrigin::Unknown;
                self.capitalize_next = false;
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Cut => {
                if self.just_selected_all {
                    self.reset_confirmed_start(self.settings.capitalize_after_sentence);
                } else {
                    self.reset_unknown();
                }
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Escape => {
                if self.just_selected_all {
                    // Escape cancels Ctrl+A selection without deleting unknown underlying text.
                    self.reset_unknown();
                }
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Navigation => {
                self.reset_unknown();
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Delete { has_non_shift_mods } => {
                let was_select_all = self.just_selected_all;
                if was_select_all && !has_non_shift_mods {
                    self.reset_confirmed_start(self.settings.capitalize_after_sentence);
                } else {
                    self.reset_unknown();
                }
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Backspace {
                ctrl_word,
                has_non_shift_mods,
            } => {
                let was_select_all = self.just_selected_all;
                self.just_selected_all = false;
                if was_select_all && (!has_non_shift_mods || ctrl_word) {
                    self.reset_confirmed_start(self.settings.capitalize_after_sentence);
                } else if has_non_shift_mods {
                    self.reset_unknown();
                } else if ctrl_word {
                    self.pop_word_backwards();
                } else if let Some(prev) = self.history.pop_back() {
                    if self.history.is_empty() && self.origin == BufferOrigin::ConfirmedStart {
                        self.capitalize_next = self.confirmed_start_cap;
                        self.sentence_ended = false;
                        self.sentence_ended_ellipsis = false;
                    } else {
                        self.capitalize_next = prev.prev_capitalize_next;
                        self.sentence_ended = prev.prev_sentence_ended;
                        self.sentence_ended_ellipsis = prev.prev_sentence_ended_ellipsis;
                    }
                } else {
                    // Empty history: distinguish confirmed start of field vs unknown cursor position.
                    self.sentence_ended = false;
                    self.sentence_ended_ellipsis = false;
                    self.capitalize_next = match self.origin {
                        BufferOrigin::ConfirmedStart => self.confirmed_start_cap,
                        BufferOrigin::Unknown => false,
                    };
                }
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Enter { has_non_shift_mods } => {
                if has_non_shift_mods {
                    self.reset_unknown();
                    return EngineDecision {
                        inject_shift: false,
                    };
                }
                let ended_sentence = self.settings.capitalize_after_sentence
                    && self.should_capitalize_after_boundary();
                self.reset_confirmed_start(self.settings.capitalize_after_enter || ended_sentence);
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Space { has_non_shift_mods } => {
                let was_select_all = self.just_selected_all;
                self.just_selected_all = false;
                if has_non_shift_mods {
                    self.reset_unknown();
                    return EngineDecision {
                        inject_shift: false,
                    };
                }
                if was_select_all {
                    self.reset_confirmed_start(false);
                    self.push_history(' ');
                    return EngineDecision {
                        inject_shift: false,
                    };
                }
                let should_cap = if self.settings.capitalize_after_sentence && self.sentence_ended {
                    self.should_capitalize_after_boundary()
                } else {
                    // Keep capitalize_next if we're right after an opening quote/dash at sentence start
                    // like "- привет" -> "- Привет"
                    self.capitalize_next && self.trailing_is_sentence_prefix()
                };
                self.push_history(' ');
                self.sentence_ended = false;
                self.sentence_ended_ellipsis = false;
                self.capitalize_next = should_cap;
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Tab { has_non_shift_mods } => {
                if has_non_shift_mods {
                    self.reset_unknown();
                    return EngineDecision {
                        inject_shift: false,
                    };
                }
                let should_cap = self.settings.capitalize_after_sentence
                    && self.sentence_ended
                    && self.should_capitalize_after_boundary();
                self.reset_confirmed_start(should_cap);
                EngineDecision {
                    inject_shift: false,
                }
            }
            KeyEventInput::Char {
                unshifted_char,
                effective_char,
                can_auto_capitalize,
                shift_held,
                caps_lock,
                has_non_shift_mods,
            } => {
                if has_non_shift_mods {
                    self.reset_unknown();
                    return EngineDecision {
                        inject_shift: false,
                    };
                }

                if self.just_selected_all {
                    self.reset_confirmed_start(self.settings.capitalize_after_sentence);
                }

                // Decide if we inject Shift before updating history.
                let inject_shift = self.capitalize_next
                    && can_auto_capitalize
                    && !shift_held
                    && !caps_lock;

                let recorded_char = if inject_shift {
                    unshifted_char
                        .and_then(|c| c.to_uppercase().next())
                        .or(effective_char)
                } else {
                    effective_char.or(unshifted_char)
                };

                let Some(ch) = recorded_char else {
                    // Non-character key (e.g. dead key or unknown) - don't corrupt context blindly.
                    return EngineDecision {
                        inject_shift: false,
                    };
                };

                self.push_history(ch);

                if ch.is_alphabetic() {
                    self.capitalize_next = false;
                    self.sentence_ended = false;
                    self.sentence_ended_ellipsis = false;
                } else if ch.is_ascii_digit() {
                    self.capitalize_next = false;
                    self.sentence_ended = false;
                    self.sentence_ended_ellipsis = false;
                } else if is_sentence_terminator(ch) {
                    let token = self.current_token_before_last();
                    if self.settings.ignore_urls_and_emails && looks_like_url_or_email_prefix(&token)
                    {
                        self.sentence_ended = false;
                        self.sentence_ended_ellipsis = false;
                        self.capitalize_next = false;
                    } else if ch == '…' {
                        self.sentence_ended = true;
                        self.sentence_ended_ellipsis = true;
                        self.capitalize_next = false;
                    } else if ch == '.' && self.prev_non_last_char_is('.') {
                        // Two or more dots (`..`, `...`) -> ellipsis
                        self.sentence_ended = true;
                        self.sentence_ended_ellipsis = true;
                        self.capitalize_next = false;
                    } else {
                        self.sentence_ended = true;
                        self.sentence_ended_ellipsis = false;
                        self.capitalize_next = false;
                    }
                } else if is_closing_enclosure(ch) {
                    // Preserve `sentence_ended` across closing quotes/parentheses like `Привет!" Как?`
                    self.capitalize_next = false;
                } else if is_opening_enclosure_or_dash(ch) {
                    // Preserve `capitalize_next` across opening quotes/parentheses like `"Привет`
                    self.sentence_ended = false;
                    self.sentence_ended_ellipsis = false;
                } else {
                    self.capitalize_next = false;
                    self.sentence_ended = false;
                    self.sentence_ended_ellipsis = false;
                }

                EngineDecision { inject_shift }
            }
        }
    }

    fn pop_word_backwards(&mut self) {
        if self.history.is_empty() {
            self.sentence_ended = false;
            self.sentence_ended_ellipsis = false;
            self.capitalize_next = match self.origin {
                BufferOrigin::ConfirmedStart => self.confirmed_start_cap,
                BufferOrigin::Unknown => false,
            };
            return;
        }

        let mut last_popped: Option<HistoryItem> = None;

        // 1. Delete trailing whitespace first (standard Ctrl+Backspace behavior).
        while self
            .history
            .back()
            .is_some_and(|item| item.ch.is_whitespace())
        {
            last_popped = self.history.pop_back();
        }

        // 2. Delete contiguous word characters or contiguous punctuation.
        if let Some(tail) = self.history.back() {
            let deleting_word = is_word_char(tail.ch);
            while let Some(item) = self.history.back() {
                if item.ch.is_whitespace() || is_word_char(item.ch) != deleting_word {
                    break;
                }
                last_popped = self.history.pop_back();
            }
        }

        if self.history.is_empty() && self.origin == BufferOrigin::ConfirmedStart {
            self.capitalize_next = self.confirmed_start_cap;
            self.sentence_ended = false;
            self.sentence_ended_ellipsis = false;
        } else if let Some(prev) = last_popped {
            self.capitalize_next = prev.prev_capitalize_next;
            self.sentence_ended = prev.prev_sentence_ended;
            self.sentence_ended_ellipsis = prev.prev_sentence_ended_ellipsis;
        }
    }

    fn push_history(&mut self, ch: char) {
        if self.history.len() >= MAX_HISTORY {
            self.history.pop_front();
            // Evicting the earliest character means history no longer reaches the start of text.
            self.origin = BufferOrigin::Unknown;
        }
        self.history.push_back(HistoryItem {
            ch,
            prev_capitalize_next: self.capitalize_next,
            prev_sentence_ended: self.sentence_ended,
            prev_sentence_ended_ellipsis: self.sentence_ended_ellipsis,
        });
    }

    fn prev_non_last_char_is(&self, target: char) -> bool {
        if self.history.len() < 2 {
            return false;
        }
        self.history[self.history.len() - 2].ch == target
    }

    fn trailing_is_sentence_prefix(&self) -> bool {
        matches!(
            self.history.back().map(|h| h.ch),
            Some('-' | '—' | '–' | '•' | '*')
        )
    }

    /// Extracts the current non-whitespace token excluding the just-pushed character.
    fn current_token_before_last(&self) -> String {
        if self.history.len() <= 1 {
            return String::new();
        }
        let mut chars: Vec<char> = self
            .history
            .iter()
            .rev()
            .skip(1)
            .take_while(|item| !item.ch.is_whitespace())
            .map(|item| item.ch)
            .collect();
        chars.reverse();
        chars.into_iter().collect()
    }

    /// Extracts the last non-whitespace token at the end of `history` (before Space/Enter/Tab).
    fn last_token(&self) -> String {
        let mut chars: Vec<char> = self
            .history
            .iter()
            .rev()
            .take_while(|item| !item.ch.is_whitespace())
            .map(|item| item.ch)
            .collect();
        chars.reverse();
        chars.into_iter().collect()
    }

    fn should_capitalize_after_boundary(&self) -> bool {
        if !self.sentence_ended {
            return false;
        }
        if self.sentence_ended_ellipsis && !self.settings.capitalize_after_ellipsis {
            return false;
        }

        let raw_token = self.last_token();
        let trimmed = raw_token.trim_end_matches(is_closing_enclosure);
        if trimmed.is_empty() {
            return false;
        }

        if self.settings.ignore_urls_and_emails && looks_like_url_or_email_token(trimmed) {
            return false;
        }

        if let Some(stem) = trimmed.strip_suffix('.') {
            if self.settings.ignore_numbers && looks_like_multi_dot_number(stem) {
                return false;
            }
            if self.is_abbreviation(stem) {
                return false;
            }
        }

        true
    }

    fn is_abbreviation(&self, stem_without_trailing_dot: &str) -> bool {
        let cleaned = stem_without_trailing_dot
            .trim_start_matches(is_opening_enclosure_or_dash)
            .to_lowercase();
        if cleaned.is_empty() {
            return false;
        }
        if self.settings.custom_abbreviations.contains(&cleaned) {
            return true;
        }
        if EN_ABBREVIATIONS.contains(&cleaned.as_str())
            || RU_ABBREVIATIONS.contains(&cleaned.as_str())
        {
            return true;
        }

        // Multi-part dotted abbreviations like "e.g", "i.e", "т.д", "т.п", "u.s", "ph.d"
        if cleaned.contains('.') {
            let parts: Vec<&str> = cleaned.split('.').collect();
            if parts.len() >= 2
                && parts.iter().all(|p| {
                    !p.is_empty() && p.chars().count() <= 3 && p.chars().all(|c| c.is_alphabetic())
                })
            {
                return true;
            }
        }

        false
    }
}

fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

fn is_sentence_terminator(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '…')
}

fn is_closing_enclosure(ch: char) -> bool {
    matches!(ch, '"' | '\'' | '»' | '”' | '’' | ')' | ']')
}

fn is_opening_enclosure_or_dash(ch: char) -> bool {
    matches!(ch, '"' | '\'' | '«' | '“' | '‘' | '(' | '[' | '-' | '—' | '–')
}

/// Checks if the token BEFORE a punctuation char already indicates a URL, path, or email.
fn looks_like_url_or_email_prefix(token_prefix: &str) -> bool {
    let lower = token_prefix.to_lowercase();
    lower.contains("://")
        || lower.starts_with("www.")
        || lower.starts_with("mailto:")
        || lower.contains('@')
        || lower.contains('/')
        || lower.contains('=')
        || lower.contains('&')
}

/// Checks if a completed token (with trailing punctuation) looks like a URL, file path, or email.
fn looks_like_url_or_email_token(token: &str) -> bool {
    let lower = token.to_lowercase();
    if lower.contains("://")
        || lower.starts_with("www.")
        || lower.starts_with("mailto:")
        || lower.contains('/')
        || lower.contains('=')
        || lower.contains('&')
    {
        return true;
    }
    if lower.contains('@') && lower.ends_with('?') {
        return true;
    }
    false
}

/// Checks if `stem` (without trailing `.`) is a multi-part number/version like `1.2`, `v1.2`, `192.168.1`.
fn looks_like_multi_dot_number(stem: &str) -> bool {
    if !stem.contains('.') {
        return false;
    }
    let clean = stem
        .strip_prefix('v')
        .or_else(|| stem.strip_prefix('V'))
        .unwrap_or(stem);
    clean
        .split('.')
        .all(|seg| !seg.is_empty() && seg.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_engine() -> AutoCapsEngine {
        AutoCapsEngine::new(EngineSettings::from(&Config::default()))
    }

    fn simulate_text(engine: &mut AutoCapsEngine, input: &str) -> String {
        let mut out = String::new();
        for ch in input.chars() {
            if ch == ' ' {
                engine.process_key(KeyEventInput::Space {
                    has_non_shift_mods: false,
                });
                out.push(' ');
            } else if ch == '\n' {
                engine.process_key(KeyEventInput::Enter {
                    has_non_shift_mods: false,
                });
                out.push('\n');
            } else if ch == '\t' {
                engine.process_key(KeyEventInput::Tab {
                    has_non_shift_mods: false,
                });
                out.push('\t');
            } else if ch == '\x08' {
                engine.process_key(KeyEventInput::Backspace {
                    ctrl_word: false,
                    has_non_shift_mods: false,
                });
                out.pop();
            } else {
                let is_alpha = ch.is_alphabetic();
                let is_lower = ch.is_lowercase();
                let is_upper = ch.is_uppercase();
                let unshifted = if is_alpha {
                    ch.to_lowercase().next()
                } else {
                    Some(ch)
                };
                let decision = engine.process_key(KeyEventInput::Char {
                    unshifted_char: unshifted,
                    effective_char: Some(ch),
                    can_auto_capitalize: is_alpha && is_lower,
                    shift_held: is_alpha && is_upper,
                    caps_lock: false,
                    has_non_shift_mods: false,
                });
                if decision.inject_shift && is_alpha {
                    out.extend(ch.to_uppercase());
                } else {
                    out.push(ch);
                }
            }
        }
        out
    }

    fn type_char(engine: &mut AutoCapsEngine, ch: char) -> EngineDecision {
        let is_alpha = ch.is_alphabetic();
        let is_lower = ch.is_lowercase();
        engine.process_key(KeyEventInput::Char {
            unshifted_char: Some(ch),
            effective_char: Some(ch),
            can_auto_capitalize: is_alpha && is_lower,
            shift_held: false,
            caps_lock: false,
            has_non_shift_mods: false,
        })
    }

    #[test]
    fn prompt_russian_example() {
        let mut engine = default_engine();
        let result = simulate_text(&mut engine, "привет! как дела? всё хорошо.");
        assert_eq!(result, "Привет! Как дела? Всё хорошо.");
    }

    #[test]
    fn english_sentences() {
        let mut engine = default_engine();
        let result = simulate_text(&mut engine, "hello world. how are you? great! thanks.");
        assert_eq!(result, "Hello world. How are you? Great! Thanks.");
    }

    #[test]
    fn abbreviations_do_not_capitalize() {
        let mut engine = default_engine();
        let res_ru = simulate_text(&mut engine, "привет, т.е. это тест и т.д. дальше ул. ленина.");
        assert_eq!(res_ru, "Привет, т.е. это тест и т.д. дальше ул. ленина.");

        let mut engine2 = default_engine();
        let res_en = simulate_text(&mut engine2, "meet dr. smith e.g. at 5 pm.");
        assert_eq!(res_en, "Meet dr. smith e.g. at 5 pm.");
    }

    #[test]
    fn urls_emails_and_numbers() {
        let mut engine = default_engine();
        let res = simulate_text(
            &mut engine,
            "сайт https://example.com/?q=test открыт. пиши на user@example.com число 3.14 ок.",
        );
        assert_eq!(
            res,
            "Сайт https://example.com/?q=test открыт. Пиши на user@example.com число 3.14 ок."
        );
    }

    #[test]
    fn enter_capitalization_toggle() {
        let mut engine = default_engine();
        assert_eq!(simulate_text(&mut engine, "строка 1\nстрока 2"), "Строка 1\nСтрока 2");

        let mut cfg = Config::default();
        cfg.general.capitalize_after_enter = false;
        let mut engine_no_enter = AutoCapsEngine::new(EngineSettings::from(&cfg));
        assert_eq!(
            simulate_text(&mut engine_no_enter, "строка 1\nстрока 2.\nстрока 3"),
            "Строка 1\nстрока 2.\nСтрока 3"
        );
    }

    #[test]
    fn backspace_restores_capitalization() {
        let mut engine = default_engine();
        let res_one_bs = simulate_text(&mut engine, "п\x08привет! \x08, как дела");
        assert_eq!(res_one_bs, "Привет!, как дела");

        let mut engine_two = default_engine();
        let res_two_bs = simulate_text(&mut engine_two, "п\x08привет! \x08\x08, как дела");
        assert_eq!(res_two_bs, "Привет, как дела");

        let mut engine2 = default_engine();
        let res2 = simulate_text(&mut engine2, "да. к\x08как");
        assert_eq!(res2, "Да. Как");
    }

    #[test]
    fn full_backspace_delete_and_extra_backspaces_in_empty_field() {
        let mut engine = default_engine();
        assert_eq!(simulate_text(&mut engine, "привет"), "Привет");
        // Delete all 6 characters + press Backspace 8 extra times while field is empty
        for _ in 0..14 {
            engine.process_key(KeyEventInput::Backspace {
                ctrl_word: false,
                has_non_shift_mods: false,
            });
        }
        assert!(engine.is_capitalize_next());
        assert_eq!(simulate_text(&mut engine, "заново"), "Заново");
    }

    #[test]
    fn held_backspace_repeat_recovers_confirmed_start() {
        let mut engine = default_engine();
        assert_eq!(simulate_text(&mut engine, "длинный текст для удаления"), "Длинный текст для удаления");
        // Simulate 1 initial Backspace + 40 auto-repeats while holding Backspace
        engine.process_key(KeyEventInput::Backspace {
            ctrl_word: false,
            has_non_shift_mods: false,
        });
        engine.process_backspace_repeat(40);
        assert!(engine.is_capitalize_next());
        assert_eq!(simulate_text(&mut engine, "привет"), "Привет");
    }

    #[test]
    fn ctrl_a_plus_delete_cut_and_replace_selection() {
        let mut engine = default_engine();
        simulate_text(&mut engine, "первый текст");

        // Ctrl+A + Delete
        engine.process_key(KeyEventInput::SelectAll);
        engine.process_key(KeyEventInput::Delete {
            has_non_shift_mods: false,
        });
        assert!(engine.is_capitalize_next());
        assert_eq!(simulate_text(&mut engine, "второй"), "Второй");

        // Ctrl+A + Cut (Ctrl+X)
        engine.process_key(KeyEventInput::SelectAll);
        engine.process_key(KeyEventInput::Cut);
        assert!(engine.is_capitalize_next());
        assert_eq!(simulate_text(&mut engine, "третий"), "Третий");

        // Ctrl+A + direct typing replaces whole text and capitalizes first letter
        engine.process_key(KeyEventInput::SelectAll);
        let d = type_char(&mut engine, 'ч');
        assert!(d.inject_shift);
    }

    #[test]
    fn ctrl_a_then_escape_keeps_unknown_context() {
        let mut engine = default_engine();
        simulate_text(&mut engine, "существующий текст");
        engine.process_key(KeyEventInput::SelectAll);
        engine.process_key(KeyEventInput::Escape);
        // Selection canceled without deleting text -> must NOT blindly capitalize mid-text
        assert!(!engine.is_capitalize_next());
    }

    #[test]
    fn ctrl_backspace_deletes_word_and_preserves_boundaries() {
        let mut engine = default_engine();
        assert_eq!(simulate_text(&mut engine, "привет! как"), "Привет! Как");

        // Delete "Как" via Ctrl+Backspace -> back to "Привет! "
        engine.process_key(KeyEventInput::Backspace {
            ctrl_word: true,
            has_non_shift_mods: false,
        });
        assert!(engine.is_capitalize_next());
        assert_eq!(simulate_text(&mut engine, "дела"), "Дела");

        // Delete "Дела", then delete "!" and "Привет" via Ctrl+Backspace
        engine.process_key(KeyEventInput::Backspace {
            ctrl_word: true,
            has_non_shift_mods: false,
        });
        engine.process_key(KeyEventInput::Backspace {
            ctrl_word: true,
            has_non_shift_mods: false,
        });
        engine.process_key(KeyEventInput::Backspace {
            ctrl_word: true,
            has_non_shift_mods: false,
        });
        assert!(engine.is_capitalize_next());
        assert_eq!(simulate_text(&mut engine, "начало"), "Начало");
    }

    #[test]
    fn multiple_type_and_delete_cycles_without_focus_change() {
        let mut engine = default_engine();
        for _ in 0..5 {
            assert_eq!(simulate_text(&mut engine, "привет мир"), "Привет мир");
            engine.process_backspace_repeat(15);
            assert!(engine.is_capitalize_next());
        }
        assert_eq!(simulate_text(&mut engine, "финал"), "Финал");
    }

    #[test]
    fn unknown_context_after_navigation_stays_lowercase_on_backspace() {
        let mut engine = default_engine();
        simulate_text(&mut engine, "привет мир");
        engine.process_key(KeyEventInput::Navigation);
        // Pressing Backspace after arrow navigation must NOT fabricate a ConfirmedStart
        for _ in 0..5 {
            engine.process_key(KeyEventInput::Backspace {
                ctrl_word: false,
                has_non_shift_mods: false,
            });
        }
        assert!(!engine.is_capitalize_next());
        assert!(!type_char(&mut engine, 'а').inject_shift);
    }

    #[test]
    fn max_history_overflow_marks_origin_unknown() {
        let mut engine = default_engine();
        let long_text = "a".repeat(MAX_HISTORY + 50);
        let out = simulate_text(&mut engine, &long_text);
        assert!(out.starts_with('A'));

        // Deleting all buffered history after overflow cannot prove cursor reached index 0
        engine.process_backspace_repeat(MAX_HISTORY + 50);
        assert!(!engine.is_capitalize_next());
    }

    #[test]
    fn quotes_and_parentheses() {
        let mut engine = default_engine();
        let res = simulate_text(&mut engine, "«привет!» как дела? (хорошо.) отлично.");
        assert_eq!(res, "«Привет!» Как дела? (Хорошо.) Отлично.");
    }

    #[test]
    fn manual_shift_and_capslock_do_not_inject_shift() {
        let mut engine = default_engine();
        let d = engine.process_key(KeyEventInput::Char {
            unshifted_char: Some('a'),
            effective_char: Some('A'),
            can_auto_capitalize: true,
            shift_held: false,
            caps_lock: true,
            has_non_shift_mods: false,
        });
        assert!(!d.inject_shift);

        engine.reset_confirmed_start(true);
        let d2 = engine.process_key(KeyEventInput::Char {
            unshifted_char: Some('a'),
            effective_char: Some('A'),
            can_auto_capitalize: true,
            shift_held: true,
            caps_lock: false,
            has_non_shift_mods: false,
        });
        assert!(!d2.inject_shift);
        assert!(!engine.is_capitalize_next());
    }

    #[test]
    fn navigation_resets_capitalize_next() {
        let mut engine = default_engine();
        engine.process_key(KeyEventInput::Navigation);
        assert!(!type_char(&mut engine, 'a').inject_shift);
    }

    #[test]
    fn ellipsis_respects_setting() {
        let mut engine = default_engine();
        assert_eq!(simulate_text(&mut engine, "ну... ладно."), "Ну... ладно.");

        let mut cfg = Config::default();
        cfg.general.capitalize_after_ellipsis = true;
        let mut engine_cap = AutoCapsEngine::new(EngineSettings::from(&cfg));
        assert_eq!(simulate_text(&mut engine_cap, "ну... ладно."), "Ну... Ладно.");
    }

    #[test]
    fn escape_preserves_sentence_start_and_select_all_recapitalizes() {
        let mut engine = default_engine();
        engine.process_key(KeyEventInput::Escape);
        assert!(type_char(&mut engine, 'п').inject_shift);

        engine.process_key(KeyEventInput::SelectAll);
        engine.process_key(KeyEventInput::Backspace {
            ctrl_word: false,
            has_non_shift_mods: false,
        });
        assert!(type_char(&mut engine, 'п').inject_shift);
    }
}
