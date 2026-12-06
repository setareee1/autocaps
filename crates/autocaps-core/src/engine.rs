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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InputLayout {
    #[default]
    Auto,
    Ru,
    En,
}

/// Infers `InputLayout` from a layout name reported by XKB/Hyprland/Windows.
pub fn layout_from_name(name: &str) -> InputLayout {
    let lower = name.trim().to_lowercase();
    if lower.is_empty() {
        return InputLayout::Auto;
    }
    if lower.contains("russian")
        || lower == "ru"
        || lower.starts_with("ru ")
        || lower.starts_with("ru(")
        || lower.contains("(ru)")
        || lower.contains("рус")
    {
        InputLayout::Ru
    } else if lower.contains("english")
        || lower == "us"
        || lower == "en"
        || lower.starts_with("en ")
        || lower.starts_with("en-")
        || lower.starts_with("us ")
        || lower.contains("(us)")
    {
        InputLayout::En
    } else {
        InputLayout::Auto
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TextReplacement {
    pub backspaces: usize,
    pub insert_text: String,
    pub suppress_current_key: bool,
    pub turn_off_caps_lock: bool,
    pub replay_key_codes: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EngineDecision {
    pub inject_shift: bool,
    pub replacement: Option<TextReplacement>,
}

impl EngineDecision {
    pub fn pass() -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct QuoteEntry {
    open_char: char,
    close_char: char,
    is_russian: bool,
}

#[derive(Debug, Clone, Copy)]
struct HistoryItem {
    ch: char,
    raw_code: u16,
    caps_lock_on: bool,
    shift_held: bool,
    prev_capitalize_next: bool,
    prev_sentence_ended: bool,
    prev_sentence_ended_ellipsis: bool,
    quote_pushed: Option<QuoteEntry>,
    quote_popped: Option<QuoteEntry>,
    is_closing_quote: bool,
    em_dash_from_double_hyphen: bool,
    em_dash_after_space_or_start: bool,
}

impl HistoryItem {
    fn simple(
        ch: char,
        raw_code: u16,
        caps_lock_on: bool,
        shift_held: bool,
        prev_capitalize_next: bool,
        prev_sentence_ended: bool,
        prev_sentence_ended_ellipsis: bool,
    ) -> Self {
        Self {
            ch,
            raw_code,
            caps_lock_on,
            shift_held,
            prev_capitalize_next,
            prev_sentence_ended,
            prev_sentence_ended_ellipsis,
            quote_pushed: None,
            quote_popped: None,
            is_closing_quote: false,
            em_dash_from_double_hyphen: false,
            em_dash_after_space_or_start: false,
        }
    }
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
    pub fix_accidental_caps_lock: bool,
    pub typographic_quotes: bool,
    pub em_dash: bool,
    pub typographic_ellipsis: bool,
    pub default_russian_layout: bool,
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
            fix_accidental_caps_lock: cfg.smart_input.fix_accidental_caps_lock,
            typographic_quotes: cfg.smart_input.typographic_quotes,
            em_dash: cfg.smart_input.em_dash,
            typographic_ellipsis: cfg.smart_input.typographic_ellipsis,
            default_russian_layout: cfg.general.language == crate::config::Language::Ru,
        }
    }
}

/// Pure, zero-I/O capitalization and smart-input state machine.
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
    input_layout: InputLayout,
    quote_stack: Vec<QuoteEntry>,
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
            input_layout: InputLayout::Auto,
            quote_stack: Vec::new(),
            history: VecDeque::with_capacity(128),
        }
    }

    pub fn set_input_layout(&mut self, layout: InputLayout) {
        self.input_layout = layout;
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
        self.quote_stack.clear();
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
        self.quote_stack.clear();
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

    /// Processes a key press event and returns whether Shift should be injected or text replaced.
    pub fn process_key(&mut self, input: KeyEventInput) -> EngineDecision {
        self.process_key_with_code(input, 0)
    }

    /// Processes a key press event with its platform hardware keycode (used for layout-safe key replay).
    pub fn process_key_with_code(&mut self, input: KeyEventInput, raw_code: u16) -> EngineDecision {
        if !self.settings.enabled {
            return EngineDecision::pass();
        }

        match input {
            KeyEventInput::SelectAll => {
                self.history.clear();
                self.quote_stack.clear();
                self.sentence_ended = false;
                self.sentence_ended_ellipsis = false;
                self.just_selected_all = true;
                self.origin = BufferOrigin::Unknown;
                self.capitalize_next = false;
                EngineDecision::pass()
            }
            KeyEventInput::Cut => {
                if self.just_selected_all {
                    self.reset_confirmed_start(self.settings.capitalize_after_sentence);
                } else {
                    self.reset_unknown();
                }
                EngineDecision::pass()
            }
            KeyEventInput::Escape => {
                if self.just_selected_all {
                    // Escape cancels Ctrl+A selection without deleting unknown underlying text.
                    self.reset_unknown();
                }
                EngineDecision::pass()
            }
            KeyEventInput::Navigation => {
                self.reset_unknown();
                EngineDecision::pass()
            }
            KeyEventInput::Delete { has_non_shift_mods } => {
                let was_select_all = self.just_selected_all;
                if was_select_all && !has_non_shift_mods {
                    self.reset_confirmed_start(self.settings.capitalize_after_sentence);
                } else {
                    self.reset_unknown();
                }
                EngineDecision::pass()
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
                } else if let Some(prev) = self.pop_history_item() {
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
                EngineDecision::pass()
            }
            KeyEventInput::Enter { has_non_shift_mods } => {
                if has_non_shift_mods {
                    self.reset_unknown();
                    return EngineDecision::pass();
                }
                let caps_fix = if self.settings.fix_accidental_caps_lock {
                    self.try_fix_accidental_caps_at_boundary()
                } else {
                    None
                };
                let ended_sentence = self.settings.capitalize_after_sentence
                    && self.should_capitalize_after_boundary();
                self.reset_confirmed_start(self.settings.capitalize_after_enter || ended_sentence);
                EngineDecision {
                    inject_shift: false,
                    replacement: caps_fix,
                }
            }
            KeyEventInput::Space { has_non_shift_mods } => {
                let was_select_all = self.just_selected_all;
                self.just_selected_all = false;
                if has_non_shift_mods {
                    self.reset_unknown();
                    return EngineDecision::pass();
                }
                if was_select_all {
                    self.reset_confirmed_start(false);
                    self.push_history_char(' ');
                    return EngineDecision::pass();
                }
                let replacement = if self.settings.fix_accidental_caps_lock {
                    self.try_fix_accidental_caps_at_boundary()
                } else {
                    None
                };

                let should_cap = if self.settings.capitalize_after_sentence && self.sentence_ended {
                    self.should_capitalize_after_boundary()
                } else {
                    // Keep capitalize_next if we're right after an opening quote/dash at sentence start
                    // like "- привет" or "— привет" -> "— Привет"
                    self.capitalize_next && self.trailing_is_sentence_prefix()
                };
                self.push_history_char(' ');
                self.sentence_ended = false;
                self.sentence_ended_ellipsis = false;
                self.capitalize_next = should_cap;
                EngineDecision {
                    inject_shift: false,
                    replacement,
                }
            }
            KeyEventInput::Tab { has_non_shift_mods } => {
                if has_non_shift_mods {
                    self.reset_unknown();
                    return EngineDecision::pass();
                }
                let caps_fix = if self.settings.fix_accidental_caps_lock {
                    self.try_fix_accidental_caps_at_boundary()
                } else {
                    None
                };
                let should_cap = self.settings.capitalize_after_sentence
                    && self.sentence_ended
                    && self.should_capitalize_after_boundary();
                self.reset_confirmed_start(should_cap);
                EngineDecision {
                    inject_shift: false,
                    replacement: caps_fix,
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
                    return EngineDecision::pass();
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
                    return EngineDecision::pass();
                };

                // 1. Typographic quotes: `"Привет"` -> `«Привет»`, `"Hello"` -> `“Hello”`
                if ch == '"' && self.settings.typographic_quotes {
                    if let Some(rep) = self.try_typographic_quote(raw_code) {
                        return EngineDecision {
                            inject_shift: false,
                            replacement: Some(rep),
                        };
                    }
                }

                // 2. Typographic ellipsis: `...` -> `…`
                if ch == '.' && !shift_held && self.settings.typographic_ellipsis {
                    if let Some(rep) = self.try_typographic_ellipsis(raw_code) {
                        return EngineDecision {
                            inject_shift: false,
                            replacement: Some(rep),
                        };
                    }
                }

                // 3. Em-dash (`--` -> `—`, and `---` revert for horizontal rules)
                if ch == '-' && !shift_held && self.settings.em_dash {
                    if let Some(rep) = self.try_em_dash_on_hyphen(raw_code) {
                        return EngineDecision {
                            inject_shift: false,
                            replacement: Some(rep),
                        };
                    }
                }

                // 4. Accidental Caps Lock correction (e.g. `пРИ` -> `При`, `hEL` -> `Hel`, or `нУ.` -> `Ну.`)
                if self.settings.fix_accidental_caps_lock {
                    if let Some(rep) =
                        self.try_fix_accidental_caps_on_char(ch, raw_code, shift_held, caps_lock)
                    {
                        return EngineDecision {
                            inject_shift: false,
                            replacement: Some(rep),
                        };
                    }
                }

                let mut replacement: Option<TextReplacement> = None;

                // Boundary punctuation may also close a 2-letter accidental-CapsLock word like `дА.`
                if is_boundary_punctuation(ch) && self.settings.fix_accidental_caps_lock {
                    replacement = self.try_fix_accidental_caps_at_boundary();
                }

                // Revert automatic `--` -> `—` back to `--` if followed by CLI flag (`--help`) or code (`i--;`, `a-->b`)
                if replacement.is_none() && self.settings.em_dash {
                    replacement = self.try_revert_em_dash_on_char(ch);
                }

                self.push_history_full(HistoryItem::simple(
                    ch,
                    raw_code,
                    caps_lock,
                    shift_held,
                    self.capitalize_next,
                    self.sentence_ended,
                    self.sentence_ended_ellipsis,
                ));

                if ch.is_alphabetic() || ch.is_ascii_digit() {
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
                } else if matches!(ch, '"' | '\'') {
                    let prev_ch = if self.history.len() >= 2 {
                        Some(self.history[self.history.len() - 2].ch)
                    } else {
                        None
                    };
                    let opens = prev_ch.is_none()
                        || prev_ch.is_some_and(|c| c.is_whitespace() || is_opening_enclosure_or_dash(c));
                    if opens {
                        self.sentence_ended = false;
                        self.sentence_ended_ellipsis = false;
                    } else {
                        self.capitalize_next = false;
                    }
                } else if is_closing_enclosure(ch) {
                    // Preserve `sentence_ended` across closing quotes/parentheses like `Привет!" Как?`
                    self.capitalize_next = false;
                } else if is_opening_enclosure_or_dash(ch) {
                    // Preserve `capitalize_next` across opening quotes/parentheses like `«Привет`
                    self.sentence_ended = false;
                    self.sentence_ended_ellipsis = false;
                } else {
                    self.capitalize_next = false;
                    self.sentence_ended = false;
                    self.sentence_ended_ellipsis = false;
                }

                EngineDecision {
                    inject_shift,
                    replacement,
                }
            }
        }
    }

    fn pop_history_item(&mut self) -> Option<HistoryItem> {
        let item = self.history.pop_back()?;
        if item.quote_pushed.is_some() {
            self.quote_stack.pop();
        }
        if let Some(restored) = item.quote_popped {
            self.quote_stack.push(restored);
        }
        Some(item)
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
            last_popped = self.pop_history_item();
        }

        // 2. Delete contiguous word characters or contiguous punctuation.
        if let Some(tail) = self.history.back() {
            let deleting_word = is_word_char(tail.ch);
            while let Some(item) = self.history.back() {
                if item.ch.is_whitespace() || is_word_char(item.ch) != deleting_word {
                    break;
                }
                last_popped = self.pop_history_item();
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

    fn push_history_char(&mut self, ch: char) {
        self.push_history_full(HistoryItem::simple(
            ch,
            0,
            false,
            false,
            self.capitalize_next,
            self.sentence_ended,
            self.sentence_ended_ellipsis,
        ));
    }

    fn push_history_full(&mut self, item: HistoryItem) {
        if self.history.len() >= MAX_HISTORY {
            self.history.pop_front();
            // Evicting the earliest character means history no longer reaches the start of text.
            self.origin = BufferOrigin::Unknown;
        }
        self.history.push_back(item);
    }

    fn current_raw_token(&self) -> String {
        let mut chars: Vec<char> = self
            .history
            .iter()
            .rev()
            .take_while(|it| !it.ch.is_whitespace())
            .map(|it| it.ch)
            .collect();
        chars.reverse();
        chars.into_iter().collect()
    }

    fn infer_russian_layout(&self) -> bool {
        if let Some(last_alpha) = self
            .history
            .iter()
            .rev()
            .map(|it| it.ch)
            .find(|c| c.is_alphabetic())
        {
            if is_cyrillic(last_alpha) {
                return true;
            }
            if last_alpha.is_ascii_alphabetic() {
                return false;
            }
        }
        self.settings.default_russian_layout
    }

    fn try_typographic_quote(&mut self, raw_code: u16) -> Option<TextReplacement> {
        let prev = self.history.back().map(|h| h.ch);
        if prev == Some('\\') {
            return None;
        }

        let token = self.current_raw_token();
        if !token.is_empty() && looks_like_url_or_shell_token(&token) {
            return None;
        }

        let is_open_ctx = match prev {
            None => true,
            Some(c) => {
                c.is_whitespace()
                    || matches!(
                        c,
                        '(' | '[' | '{' | '-' | '—' | '–' | '«' | '„' | '“' | '‘'
                    )
            }
        };

        let is_ru = match self.input_layout {
            InputLayout::Ru => true,
            InputLayout::En => false,
            InputLayout::Auto => self.infer_russian_layout(),
        };

        if is_open_ctx {
            let depth = self.quote_stack.len();
            let entry = if depth % 2 == 0 {
                if is_ru {
                    QuoteEntry {
                        open_char: '«',
                        close_char: '»',
                        is_russian: true,
                    }
                } else {
                    QuoteEntry {
                        open_char: '“',
                        close_char: '”',
                        is_russian: false,
                    }
                }
            } else {
                // Nested quote level: inherit outer style when inside an open quote
                let use_ru = self.quote_stack.last().is_some_and(|e| e.is_russian) || is_ru;
                if use_ru {
                    QuoteEntry {
                        open_char: '„',
                        close_char: '“',
                        is_russian: true,
                    }
                } else {
                    QuoteEntry {
                        open_char: '‘',
                        close_char: '’',
                        is_russian: false,
                    }
                }
            };

            self.quote_stack.push(entry);
            self.push_history_full(HistoryItem {
                ch: entry.open_char,
                quote_pushed: Some(entry),
                ..HistoryItem::simple(
                    entry.open_char,
                    raw_code,
                    false,
                    true,
                    self.capitalize_next,
                    self.sentence_ended,
                    self.sentence_ended_ellipsis,
                )
            });
            // Preserve `capitalize_next` inside opening quotes so `"привет"` -> `«Привет»`
            self.sentence_ended = false;
            self.sentence_ended_ellipsis = false;

            Some(TextReplacement {
                backspaces: 0,
                insert_text: entry.open_char.to_string(),
                suppress_current_key: true,
                turn_off_caps_lock: false,
                replay_key_codes: Vec::new(),
            })
        } else {
            // Avoid rewriting measurement inch notation like `27"` when no opening quote exists.
            if self.quote_stack.is_empty()
                && prev.is_some_and(|c| c.is_ascii_digit())
                && self.origin == BufferOrigin::ConfirmedStart
            {
                return None;
            }

            let popped = self.quote_stack.pop();
            let close_ch = popped
                .map(|e| e.close_char)
                .unwrap_or(if is_ru { '»' } else { '”' });

            self.push_history_full(HistoryItem {
                ch: close_ch,
                quote_popped: popped,
                is_closing_quote: true,
                ..HistoryItem::simple(
                    close_ch,
                    raw_code,
                    false,
                    true,
                    self.capitalize_next,
                    self.sentence_ended,
                    self.sentence_ended_ellipsis,
                )
            });
            // Preserve `sentence_ended` across closing quote like `«Привет!» Как дела?`
            self.capitalize_next = false;

            Some(TextReplacement {
                backspaces: 0,
                insert_text: close_ch.to_string(),
                suppress_current_key: true,
                turn_off_caps_lock: false,
                replay_key_codes: Vec::new(),
            })
        }
    }

    fn try_typographic_ellipsis(&mut self, raw_code: u16) -> Option<TextReplacement> {
        let len = self.history.len();
        if len < 2 {
            return None;
        }
        if self.history[len - 1].ch != '.' || self.history[len - 2].ch != '.' {
            return None;
        }
        if len >= 3 && matches!(self.history[len - 3].ch, '.' | '…') {
            return None;
        }

        // Skip URLs/file paths/code tokens like `https://...` or `foo/...`
        let token = self.current_raw_token();
        if looks_like_url_or_code_token(&token) || token.trim_matches('.').is_empty() && token.contains('/') {
            return None;
        }

        let _dot2 = self.pop_history_item()?;
        let dot1 = self.pop_history_item()?;

        self.push_history_full(HistoryItem::simple(
            '…',
            raw_code,
            false,
            false,
            dot1.prev_capitalize_next,
            dot1.prev_sentence_ended,
            dot1.prev_sentence_ended_ellipsis,
        ));

        let token_before_ellipsis = self.current_token_before_last();
        if self.settings.ignore_urls_and_emails
            && looks_like_url_or_email_prefix(&token_before_ellipsis)
        {
            self.sentence_ended = false;
            self.sentence_ended_ellipsis = false;
        } else {
            self.sentence_ended = true;
            self.sentence_ended_ellipsis = true;
        }
        self.capitalize_next = false;

        Some(TextReplacement {
            backspaces: 2,
            insert_text: "…".to_string(),
            suppress_current_key: true,
            turn_off_caps_lock: false,
            replay_key_codes: Vec::new(),
        })
    }

    fn try_em_dash_on_hyphen(&mut self, raw_code: u16) -> Option<TextReplacement> {
        let last = self.history.back().copied()?;

        // Typing a 3rd '-' after automatic '--' -> '—' reverts to horizontal rule '---'
        if last.ch == '—' && last.em_dash_from_double_hyphen {
            let em_item = self.pop_history_item()?;
            self.capitalize_next = em_item.prev_capitalize_next;
            self.sentence_ended = em_item.prev_sentence_ended;
            self.sentence_ended_ellipsis = em_item.prev_sentence_ended_ellipsis;
            for _ in 0..3 {
                self.push_history_char('-');
                self.capitalize_next = false;
                self.sentence_ended = false;
                self.sentence_ended_ellipsis = false;
            }
            return Some(TextReplacement {
                backspaces: 1,
                insert_text: "---".to_string(),
                suppress_current_key: true,
                turn_off_caps_lock: false,
                replay_key_codes: Vec::new(),
            });
        }

        if last.ch != '-' {
            return None;
        }

        let len = self.history.len();
        let before = if len >= 2 {
            Some(self.history[len - 2].ch)
        } else {
            None
        };

        // Do not convert ----, —--, or numeric ranges like 10--20
        if matches!(before, Some('-' | '—')) || before.is_some_and(|c| c.is_ascii_digit()) {
            return None;
        }

        let token = self.current_raw_token();
        if looks_like_url_or_shell_token(&token) {
            return None;
        }

        let after_space_or_start = match before {
            None => true,
            Some(c) => {
                c.is_whitespace() || matches!(c, '(' | '[' | '{' | '«' | '„' | '“' | '‘')
            }
        };

        let d1 = self.pop_history_item()?;
        self.push_history_full(HistoryItem {
            em_dash_from_double_hyphen: true,
            em_dash_after_space_or_start: after_space_or_start,
            ..HistoryItem::simple(
                '—',
                raw_code,
                false,
                false,
                d1.prev_capitalize_next,
                d1.prev_sentence_ended,
                d1.prev_sentence_ended_ellipsis,
            )
        });
        // Preserve `capitalize_next` at start/opening context (`-- привет` -> `— Привет`),
        // clear any sentence_ended state.
        self.capitalize_next = d1.prev_capitalize_next;
        self.sentence_ended = false;
        self.sentence_ended_ellipsis = false;

        Some(TextReplacement {
            backspaces: 1,
            insert_text: "—".to_string(),
            suppress_current_key: true,
            turn_off_caps_lock: false,
            replay_key_codes: Vec::new(),
        })
    }

    fn try_revert_em_dash_on_char(&mut self, ch: char) -> Option<TextReplacement> {
        let last = self.history.back().copied()?;
        if last.ch != '—' || !last.em_dash_from_double_hyphen {
            return None;
        }

        let revert_for_cli_flag =
            last.em_dash_after_space_or_start && (ch.is_ascii_alphanumeric() || ch == '_');
        let revert_for_arrow = ch == '>';
        let revert_for_code_decrement = !last.em_dash_after_space_or_start
            && matches!(ch, ';' | ')' | ']')
            && self.token_before_last_is_ascii_ident();

        if !(revert_for_cli_flag || revert_for_arrow || revert_for_code_decrement) {
            return None;
        }

        let em_item = self.pop_history_item()?;
        self.capitalize_next = em_item.prev_capitalize_next;
        self.sentence_ended = em_item.prev_sentence_ended;
        self.sentence_ended_ellipsis = em_item.prev_sentence_ended_ellipsis;
        for _ in 0..2 {
            self.push_history_char('-');
            self.capitalize_next = false;
            self.sentence_ended = false;
            self.sentence_ended_ellipsis = false;
        }

        Some(TextReplacement {
            backspaces: 1,
            insert_text: "--".to_string(),
            suppress_current_key: false,
            turn_off_caps_lock: false,
            replay_key_codes: Vec::new(),
        })
    }

    fn token_before_last_is_ascii_ident(&self) -> bool {
        if self.history.len() <= 1 {
            return false;
        }
        let mut saw_char = false;
        for item in self
            .history
            .iter()
            .rev()
            .skip(1)
            .take_while(|it| !it.ch.is_whitespace() && !matches!(it.ch, '(' | '[' | '{'))
        {
            if !(item.ch.is_ascii_alphanumeric() || item.ch == '_') {
                return false;
            }
            saw_char = true;
        }
        saw_char
    }

    fn try_fix_accidental_caps_on_char(
        &mut self,
        ch: char,
        raw_code: u16,
        shift_held: bool,
        caps_lock: bool,
    ) -> Option<TextReplacement> {
        if !caps_lock || shift_held || !ch.is_alphabetic() || !ch.is_uppercase() {
            return None;
        }
        if self.just_selected_all {
            return None;
        }

        let word_len = self
            .history
            .iter()
            .rev()
            .take_while(|it| it.ch.is_alphabetic())
            .count();
        if word_len < 2 {
            return None;
        }

        self.apply_accidental_caps_fix(word_len, Some((ch, raw_code)))
    }

    fn try_fix_accidental_caps_at_boundary(&mut self) -> Option<TextReplacement> {
        if self.just_selected_all {
            return None;
        }
        let word_len = self
            .history
            .iter()
            .rev()
            .take_while(|it| it.ch.is_alphabetic())
            .count();
        if word_len < 2 {
            return None;
        }

        self.apply_accidental_caps_fix(word_len, None)
    }

    fn apply_accidental_caps_fix(
        &mut self,
        history_word_len: usize,
        incoming: Option<(char, u16)>,
    ) -> Option<TextReplacement> {
        let start_idx = self.history.len().checked_sub(history_word_len)?;
        if start_idx > 0 {
            let before = self.history[start_idx - 1].ch;
            if before.is_ascii_digit() || before == '_' {
                return None;
            }
        }
        let token = self.current_raw_token();
        if looks_like_url_or_code_token(&token) {
            return None;
        }

        // First char must be lowercase typed via Shift while CapsLock was ON.
        let first = &self.history[start_idx];
        if !(first.ch.is_lowercase() && first.shift_held && first.caps_lock_on) {
            return None;
        }

        // All subsequent chars in the run must be uppercase typed without Shift while CapsLock was ON.
        for i in (start_idx + 1)..self.history.len() {
            let it = &self.history[i];
            if !(it.ch.is_uppercase() && !it.shift_held && it.caps_lock_on) {
                return None;
            }
        }

        let mut popped = Vec::with_capacity(history_word_len);
        for _ in 0..history_word_len {
            if let Some(it) = self.history.pop_back() {
                popped.push(it);
            }
        }
        popped.reverse();

        let first_state = popped[0];
        let mut insert_text = String::new();
        let mut replay_key_codes = Vec::with_capacity(history_word_len + usize::from(incoming.is_some()));

        for (idx, it) in popped.iter().enumerate() {
            let mapped: String = if idx == 0 {
                it.ch.to_uppercase().collect()
            } else {
                it.ch.to_lowercase().collect()
            };
            let new_ch = mapped.chars().next().unwrap_or(it.ch);
            insert_text.push_str(&mapped);
            replay_key_codes.push(it.raw_code);
            self.push_history_full(HistoryItem::simple(
                new_ch,
                it.raw_code,
                false,
                idx == 0,
                if idx == 0 {
                    first_state.prev_capitalize_next
                } else {
                    false
                },
                if idx == 0 {
                    first_state.prev_sentence_ended
                } else {
                    false
                },
                if idx == 0 {
                    first_state.prev_sentence_ended_ellipsis
                } else {
                    false
                },
            ));
        }

        if let Some((ch, raw_code)) = incoming {
            let mapped: String = ch.to_lowercase().collect();
            let new_ch = mapped.chars().next().unwrap_or(ch);
            insert_text.push_str(&mapped);
            replay_key_codes.push(raw_code);
            self.push_history_full(HistoryItem::simple(
                new_ch,
                raw_code,
                false,
                false,
                false,
                false,
                false,
            ));
        }

        self.capitalize_next = false;
        self.sentence_ended = false;
        self.sentence_ended_ellipsis = false;

        Some(TextReplacement {
            backspaces: history_word_len,
            insert_text,
            suppress_current_key: incoming.is_some(),
            turn_off_caps_lock: true,
            replay_key_codes,
        })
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

    /// Extracts the last non-whitespace token at the end of `history`, stripping trailing closing enclosures/quotes.
    fn last_token_without_closing(&self) -> String {
        let mut chars: Vec<char> = self
            .history
            .iter()
            .rev()
            .take_while(|item| !item.ch.is_whitespace())
            .skip_while(|item| item.is_closing_quote || is_closing_enclosure(item.ch))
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

        let trimmed = self.last_token_without_closing();
        if trimmed.is_empty() {
            return false;
        }

        if self.settings.ignore_urls_and_emails && looks_like_url_or_email_token(&trimmed) {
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

fn is_cyrillic(ch: char) -> bool {
    matches!(ch, 'а'..='я' | 'А'..='Я' | 'ё' | 'Ё')
}

fn is_boundary_punctuation(ch: char) -> bool {
    matches!(ch, '.' | ',' | '!' | '?' | ':' | ';' | '…' | ')')
}

fn is_sentence_terminator(ch: char) -> bool {
    matches!(ch, '.' | '!' | '?' | '…')
}

fn is_closing_enclosure(ch: char) -> bool {
    matches!(ch, '"' | '\'' | '»' | '”' | '’' | ')' | ']')
}

fn is_opening_enclosure_or_dash(ch: char) -> bool {
    matches!(
        ch,
        '"' | '\'' | '«' | '„' | '“' | '‘' | '(' | '[' | '-' | '—' | '–'
    )
}

fn looks_like_url_or_code_token(token: &str) -> bool {
    let lower = token.to_lowercase();
    lower.contains("://")
        || lower.starts_with("www.")
        || lower.starts_with("mailto:")
        || token.chars().any(|c| {
            matches!(
                c,
                '@' | '/' | '\\' | '=' | '<' | '>' | '_' | '$' | '`' | '{' | '}' | '[' | ']' | '(' | ')' | ';' | '&' | '|' | '+' | '*'
            )
        })
}

fn looks_like_url_or_shell_token(token: &str) -> bool {
    let lower = token.to_lowercase();
    lower.contains("://")
        || lower.starts_with("www.")
        || lower.starts_with("mailto:")
        || token.chars().any(|c| {
            matches!(
                c,
                '@' | '/' | '\\' | '=' | '<' | '>' | '_' | '$' | '`' | '{' | '}' | ';' | '&' | '|'
            )
        })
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

    fn apply_sim_decision(
        out: &mut String,
        d: EngineDecision,
        ch_fallback: Option<char>,
        is_alpha: bool,
    ) {
        if let Some(rep) = d.replacement {
            for _ in 0..rep.backspaces {
                out.pop();
            }
            out.push_str(&rep.insert_text);
            if !rep.suppress_current_key {
                if let Some(c) = ch_fallback {
                    out.push(c);
                }
            }
        } else if let Some(c) = ch_fallback {
            if d.inject_shift && is_alpha {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
        }
    }

    fn simulate_text(engine: &mut AutoCapsEngine, input: &str) -> String {
        let mut out = String::new();

        for ch in input.chars() {
            if ch == ' ' {
                let d = engine.process_key(KeyEventInput::Space {
                    has_non_shift_mods: false,
                });
                apply_sim_decision(&mut out, d, Some(' '), false);
            } else if ch == '\n' {
                let d = engine.process_key(KeyEventInput::Enter {
                    has_non_shift_mods: false,
                });
                apply_sim_decision(&mut out, d, Some('\n'), false);
            } else if ch == '\t' {
                let d = engine.process_key(KeyEventInput::Tab {
                    has_non_shift_mods: false,
                });
                apply_sim_decision(&mut out, d, Some('\t'), false);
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
                let d = engine.process_key(KeyEventInput::Char {
                    unshifted_char: unshifted,
                    effective_char: Some(ch),
                    can_auto_capitalize: is_alpha && is_lower,
                    shift_held: is_alpha && is_upper,
                    caps_lock: false,
                    has_non_shift_mods: false,
                });
                apply_sim_decision(&mut out, d, Some(ch), is_alpha);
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

    #[test]
    fn smart_input_is_disabled_by_default() {
        let mut engine = default_engine();
        engine.set_input_layout(InputLayout::Ru);
        assert_eq!(simulate_text(&mut engine, "\"привет\" -- мир..."), "\"Привет\" -- мир...");
    }

    #[test]
    fn typographic_quotes_russian_and_english_including_nested_and_backspace() {
        let mut cfg = Config::default();
        cfg.smart_input.typographic_quotes = true;

        // Russian quotes + auto-caps inside opening quote
        let mut ru = AutoCapsEngine::new(EngineSettings::from(&cfg));
        ru.set_input_layout(InputLayout::Ru);
        assert_eq!(simulate_text(&mut ru, "\"привет\""), "«Привет»");

        // Russian nested quotes: «Привет, „мир“!» Как?
        let mut ru_nested = AutoCapsEngine::new(EngineSettings::from(&cfg));
        ru_nested.set_input_layout(InputLayout::Ru);
        assert_eq!(
            simulate_text(&mut ru_nested, "она сказала: \"привет, \"мир\"!\" как?"),
            "Она сказала: «привет, „мир“!» Как?"
        );

        // English quotes + nested single quotes
        let mut en = AutoCapsEngine::new(EngineSettings::from(&cfg));
        en.set_input_layout(InputLayout::En);
        assert_eq!(
            simulate_text(&mut en, "she said \"hello, \"world\"!\" how?"),
            "She said “hello, ‘world’!” How?"
        );

        // Typographic quotes inside parentheses: `("привет")` -> `(«Привет»)` / `(«привет»)`
        let mut parens = AutoCapsEngine::new(EngineSettings::from(&cfg));
        parens.set_input_layout(InputLayout::Ru);
        assert_eq!(simulate_text(&mut parens, "(\"привет\")"), "(«Привет»)");

        // Backspace undoing closing quote restores stack state
        let mut bk = AutoCapsEngine::new(EngineSettings::from(&cfg));
        bk.set_input_layout(InputLayout::Ru);
        assert_eq!(simulate_text(&mut bk, "\"привет\"\x08!\""), "«Привет!»");
    }

    #[test]
    fn typographic_quotes_skip_escaped_and_urls_and_inches() {
        let mut cfg = Config::default();
        cfg.smart_input.typographic_quotes = true;
        let mut en = AutoCapsEngine::new(EngineSettings::from(&cfg));
        en.set_input_layout(InputLayout::En);

        assert_eq!(simulate_text(&mut en, "width=27\""), "Width=27\"");
        en.reset_confirmed_start(true);
        assert_eq!(simulate_text(&mut en, "\\\"hi"), "\\\"hi");
    }

    #[test]
    fn em_dash_converts_prose_without_breaking_cli_code_or_urls() {
        let mut cfg = Config::default();
        cfg.smart_input.em_dash = true;

        let mut engine = AutoCapsEngine::new(EngineSettings::from(&cfg));
        // 1. `--` at the very start of an empty field (both immediately and with Unknown origin)
        assert_eq!(simulate_text(&mut engine, "--"), "—");
        engine.reset_unknown();
        assert_eq!(simulate_text(&mut engine, "--"), "—");

        // 2. Dialogue start dash keeps capitalization after space
        engine.reset_confirmed_start(true);
        assert_eq!(simulate_text(&mut engine, "-- привет!"), "— Привет!");

        // 3. `привет -- пока` and `слово--слово` on Russian & English layouts
        engine.reset_confirmed_start(true);
        engine.set_input_layout(InputLayout::Ru);
        assert_eq!(simulate_text(&mut engine, "привет -- пока"), "Привет — пока");

        engine.reset_confirmed_start(true);
        engine.set_input_layout(InputLayout::Ru);
        assert_eq!(simulate_text(&mut engine, "слово--слово"), "Слово—слово");

        engine.reset_confirmed_start(true);
        engine.set_input_layout(InputLayout::En);
        assert_eq!(
            simulate_text(&mut engine, "hello -- world! word--word?"),
            "Hello — world! Word—word?"
        );

        // 4. Backspace deletes em-dash as a single character
        engine.reset_confirmed_start(true);
        assert_eq!(simulate_text(&mut engine, "а --\x08!"), "А !");

        // 5. CLI arguments must stay intact (including at start of field)
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "--help"), "--help");
        engine.reset_confirmed_start(false);
        assert_eq!(
            simulate_text(&mut engine, "git commit --amend --no-edit"),
            "git commit --amend --no-edit"
        );
        engine.reset_confirmed_start(false);
        assert_eq!(
            simulate_text(&mut engine, "./app --port=8080"),
            "./app --port=8080"
        );

        // 6. Code, horizontal rules, HTML comments, arrows, numbers, and URLs stay intact
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "--- "), "--- ");
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "---- "), "---- ");
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "i--;"), "i--;");
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "for (i--)"), "for (i--)");
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "a-->b"), "a-->b");
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "<!-- hi -->"), "<!-- hi -->");
        engine.reset_confirmed_start(false);
        assert_eq!(simulate_text(&mut engine, "10--20"), "10--20");
        engine.reset_confirmed_start(false);
        assert_eq!(
            simulate_text(&mut engine, "https://example.com/a--b"),
            "https://example.com/a--b"
        );
    }

    #[test]
    fn typographic_ellipsis_and_capitalization_setting() {
        let mut cfg = Config::default();
        cfg.smart_input.typographic_ellipsis = true;
        cfg.general.capitalize_after_ellipsis = false;

        let mut no_cap = AutoCapsEngine::new(EngineSettings::from(&cfg));
        assert_eq!(simulate_text(&mut no_cap, "ну... ладно."), "Ну… ладно.");

        cfg.general.capitalize_after_ellipsis = true;
        let mut cap = AutoCapsEngine::new(EngineSettings::from(&cfg));
        assert_eq!(simulate_text(&mut cap, "ну... ладно."), "Ну… Ладно.");

        // URL path or extra dots should not misbehave
        cap.reset_confirmed_start(false);
        assert_eq!(
            simulate_text(&mut cap, "https://site.test/a...b"),
            "https://site.test/a...b"
        );
    }

    fn simulate_capslock_physical(
        engine: &mut AutoCapsEngine,
        events: &[(char, bool, u16)],
        start_caps_lock: bool,
    ) -> (String, bool) {
        let mut out = String::new();
        let mut caps_lock = start_caps_lock;
        for &(base_ch, shift_held, raw_code) in events {
            let input = if base_ch == ' ' {
                KeyEventInput::Space {
                    has_non_shift_mods: false,
                }
            } else {
                let effective = if base_ch.is_alphabetic() {
                    let upper = caps_lock ^ shift_held;
                    if upper {
                        base_ch.to_uppercase().next().unwrap()
                    } else {
                        base_ch.to_lowercase().next().unwrap()
                    }
                } else {
                    base_ch
                };
                KeyEventInput::Char {
                    unshifted_char: Some(base_ch),
                    effective_char: Some(effective),
                    can_auto_capitalize: base_ch.is_alphabetic(),
                    shift_held,
                    caps_lock,
                    has_non_shift_mods: false,
                }
            };
            let d = engine.process_key_with_code(input, raw_code);
            if let Some(rep) = d.replacement {
                for _ in 0..rep.backspaces {
                    out.pop();
                }
                if rep.turn_off_caps_lock {
                    caps_lock = false;
                }
                out.push_str(&rep.insert_text);
                if !rep.suppress_current_key {
                    out.push(base_ch);
                }
            } else if base_ch == ' ' {
                out.push(' ');
            } else {
                let ch = if base_ch.is_alphabetic() {
                    let upper = (caps_lock ^ shift_held) || (d.inject_shift && !caps_lock && !shift_held);
                    if upper {
                        base_ch.to_uppercase().next().unwrap()
                    } else {
                        base_ch.to_lowercase().next().unwrap()
                    }
                } else {
                    base_ch
                };
                out.push(ch);
            }
        }
        (out, caps_lock)
    }

    #[test]
    fn accidental_caps_lock_fixes_ru_and_en_and_turns_off_caps_lock() {
        let mut cfg = Config::default();
        cfg.smart_input.fix_accidental_caps_lock = true;

        // Russian: User holds Shift on 'п' while CapsLock is ON -> types `пРИВЕТ` -> becomes `Привет` and turns CapsLock OFF
        let mut ru = AutoCapsEngine::new(EngineSettings::from(&cfg));
        let (out, caps) = simulate_capslock_physical(
            &mut ru,
            &[
                ('п', true, 34),
                ('р', false, 35),
                ('и', false, 48),
                ('в', false, 32),
                ('е', false, 20),
                ('т', false, 49),
            ],
            true,
        );
        assert_eq!(out, "Привет");
        assert!(!caps);

        // English: `hELLO` -> `Hello` and turns CapsLock OFF
        let mut en = AutoCapsEngine::new(EngineSettings::from(&cfg));
        let (out, caps) = simulate_capslock_physical(
            &mut en,
            &[
                ('h', true, 35),
                ('e', false, 18),
                ('l', false, 38),
                ('l', false, 38),
                ('o', false, 24),
            ],
            true,
        );
        assert_eq!(out, "Hello");
        assert!(!caps);

        // Two-letter word fixed on Space: `нУ ` -> `Ну `
        let mut two = AutoCapsEngine::new(EngineSettings::from(&cfg));
        let (out, caps) =
            simulate_capslock_physical(&mut two, &[('н', true, 21), ('у', false, 18), (' ', false, 57)], true);
        assert_eq!(out, "Ну ");
        assert!(!caps);
    }

    #[test]
    fn intentional_all_caps_and_abbreviations_and_camel_case_are_not_altered() {
        let mut cfg = Config::default();
        cfg.smart_input.fix_accidental_caps_lock = true;

        // Intentional ALL-CAPS (`NASA`, `ТЮЗ`) while CapsLock ON -> NOT altered
        let mut eng = AutoCapsEngine::new(EngineSettings::from(&cfg));
        let (out, caps) = simulate_capslock_physical(
            &mut eng,
            &[('n', false, 49), ('a', false, 30), ('s', false, 31), ('a', false, 30)],
            true,
        );
        assert_eq!(out, "NASA");
        assert!(caps);

        // Intentional camelCase (`iOS`, `mRNA`) while CapsLock OFF -> NOT altered
        let mut camel = AutoCapsEngine::new(EngineSettings::from(&cfg));
        camel.reset_confirmed_start(false);
        let (out2, caps2) = simulate_capslock_physical(
            &mut camel,
            &[('i', false, 23), ('o', true, 24), ('s', true, 31)],
            false,
        );
        assert_eq!(out2, "iOS");
        assert!(!caps2);
    }

    #[test]
    fn layout_switching_with_consecutive_typographic_insertions_works_end_to_end() {
        let mut cfg = Config::default();
        cfg.smart_input.typographic_quotes = true;
        cfg.smart_input.em_dash = true;
        cfg.smart_input.typographic_ellipsis = true;
        cfg.smart_input.fix_accidental_caps_lock = true;

        let mut eng = AutoCapsEngine::new(EngineSettings::from(&cfg));
        let feed_seq = |eng: &mut AutoCapsEngine, seq: &str, buf: &mut String| {
            for ch in seq.chars() {
                let input = if ch == ' ' {
                    KeyEventInput::Space {
                        has_non_shift_mods: false,
                    }
                } else {
                    KeyEventInput::Char {
                        unshifted_char: ch.to_lowercase().next(),
                        effective_char: Some(ch),
                        can_auto_capitalize: ch.is_alphabetic(),
                        shift_held: ch == '"' || ch.is_uppercase(),
                        caps_lock: false,
                        has_non_shift_mods: false,
                    }
                };
                let dec = eng.process_key(input);
                if let Some(rep) = dec.replacement {
                    for _ in 0..rep.backspaces {
                        buf.pop();
                    }
                    buf.push_str(&rep.insert_text);
                    if !rep.suppress_current_key {
                        buf.push(ch);
                    }
                } else if dec.inject_shift && ch.is_lowercase() {
                    buf.extend(ch.to_uppercase());
                } else {
                    buf.push(ch);
                }
            }
        };

        let mut buf = String::new();

        // 1. Russian layout: `"привет" -- пока.`
        eng.set_input_layout(InputLayout::Ru);
        feed_seq(&mut eng, "\"привет\" -- пока.", &mut buf);
        assert_eq!(buf, "«Привет» — пока.");

        // 2. Switch to English layout and type consecutive typographic symbols
        eng.set_input_layout(InputLayout::En);
        feed_seq(&mut eng, " \"hi\" -- ok...", &mut buf);
        assert_eq!(buf, "«Привет» — пока. “Hi” — ok…");

        // 3. Switch back to Russian layout cleanly
        eng.set_input_layout(InputLayout::Ru);
        feed_seq(&mut eng, " да -- нет.", &mut buf);
        assert_eq!(buf, "«Привет» — пока. “Hi” — ok… да — нет.");
    }
}
