//! Mixed: the layer's own shortcuts (the settings menu, the performance
//! HUD, Neural Rendering on/off and its scale) and the one registry they
//! are read from: `mixed-keys.ini` beside the title's `settings.ini`.
//!
//! The launcher's Controls page and the menu's Controls tab write this
//! file; the engine reads it at the start and again whenever it changes
//! (its mtime, checked at most four times a second from the input polls),
//! so a change made while the game runs takes effect without a restart.
//! Last saved wins, declared in the file itself.
//!
//! Robust by construction: a value that is not a key, a reserved key, a
//! duplicated action or two actions on one chord falls back to that
//! action's default (and then to a free fallback key, if the default is
//! taken too) and is said in the log. The menu action is resolved first,
//! so there is always a key that opens the menu.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// The file's name, beside `settings.ini`.
pub const FILE_NAME: &str = "mixed-keys.ini";

/// Modifier bits of a [`Chord`].
pub const SHIFT: u8 = 1;
pub const CTRL: u8 = 2;
pub const ALT: u8 = 4;

/// One shortcut: a main key (a Windows virtual-key code) and the
/// modifiers held with it. The modifiers are a minimum, so a plain
/// `F10` still opens the menu while Shift is held sprinting; where two
/// shortcuts share a main key (`Home`, `Shift+Home`), the one with the
/// most modifiers held wins and the other does not fire ([`active`]).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Chord {
    pub mods: u8,
    pub vk: u8,
}

impl Chord {
    pub const fn new(mods: u8, vk: u8) -> Chord {
        Chord { mods, vk }
    }

    pub const fn plain(vk: u8) -> Chord {
        Chord { mods: 0, vk }
    }

    pub fn is_plain(self) -> bool {
        self.mods == 0
    }

    /// As written in the file and shown on a key cap: `F10`, `Shift+Home`.
    pub fn name(self) -> String {
        let mut out = String::new();
        if self.mods & CTRL != 0 {
            out.push_str("Ctrl+");
        }
        if self.mods & ALT != 0 {
            out.push_str("Alt+");
        }
        if self.mods & SHIFT != 0 {
            out.push_str("Shift+");
        }
        out.push_str(key_name(self.vk).unwrap_or("?"));
        out
    }

    /// `Shift+Home`, `f10`, `ctrl+pgup`: modifiers in any order, then the
    /// key. `None` for anything else (a modifier alone, Escape, a mouse
    /// button, an unknown name). A reserved chord still parses; whether
    /// it may be used is [`Chord::reserved`]'s answer.
    pub fn parse(text: &str) -> Option<Chord> {
        let mut parts = text.trim().split('+').map(str::trim);
        let mut mods = 0u8;
        let mut main = None;
        for part in &mut parts {
            let bit = match part.to_ascii_lowercase().as_str() {
                "shift" => SHIFT,
                "ctrl" | "control" => CTRL,
                "alt" => ALT,
                _ => {
                    main = Some(part);
                    break;
                }
            };
            if mods & bit != 0 {
                return None;
            }
            mods |= bit;
        }
        // Anything after the main key (`F10+Shift`) is not a chord here.
        if parts.next().is_some() {
            return None;
        }
        Some(Chord {
            mods,
            vk: key_vk(main?)?,
        })
    }

    /// Why this chord may not be a layer shortcut, where it may not: the
    /// fixed keys of the layer and the controls (F5 force on foot, F6
    /// Simple/Advanced and cursor capture, F7 first person, F8 vehicle
    /// camera, `[` and `]` look sensitivity, Alt+Enter borderless) keep
    /// their jobs, so nothing here can steal or double them.
    pub fn reserved(self) -> Option<&'static str> {
        if self.mods == ALT && self.vk == 0x0D {
            return Some("Alt+Enter");
        }
        if self.is_plain() {
            return match self.vk {
                0x74 => Some("F5"),
                0x75 => Some("F6"),
                0x76 => Some("F7"),
                0x77 => Some("F8"),
                0xDB => Some("["),
                0xDD => Some("]"),
                _ => None,
            };
        }
        None
    }
}

/// A layer action a shortcut can be given to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Menu,
    Hud,
    Nr,
    NrScale,
}

impl Action {
    pub fn index(self) -> usize {
        self as usize
    }
}

/// One registry entry: the action, its key in the file, its default.
pub struct Def {
    pub action: Action,
    pub id: &'static str,
    pub default: Chord,
}

/// The registry, in resolution order: the menu first, so it can never be
/// the one left without a key.
pub const ACTIONS: [Def; 4] = [
    Def {
        action: Action::Menu,
        id: "menu",
        default: Chord::plain(0x79),
    },
    Def {
        action: Action::Hud,
        id: "hud",
        default: Chord::plain(0x78),
    },
    Def {
        action: Action::Nr,
        id: "nr",
        default: Chord::plain(0x24),
    },
    Def {
        action: Action::NrScale,
        id: "nr_scale",
        default: Chord::new(SHIFT, 0x24),
    },
];

/// Every action at its default.
pub const fn defaults() -> [Chord; 4] {
    [
        ACTIONS[0].default,
        ACTIONS[1].default,
        ACTIONS[2].default,
        ACTIONS[3].default,
    ]
}

/// The keys a layer shortcut's main key can be, by the name the file
/// takes and the Windows virtual-key code. Escape is the capture's
/// cancel, modifiers are chord parts, and mouse buttons are the game's:
/// none of them is a main key here.
pub const KEYS: &[(&str, u8)] = &[
    ("A", 0x41),
    ("B", 0x42),
    ("C", 0x43),
    ("D", 0x44),
    ("E", 0x45),
    ("F", 0x46),
    ("G", 0x47),
    ("H", 0x48),
    ("I", 0x49),
    ("J", 0x4A),
    ("K", 0x4B),
    ("L", 0x4C),
    ("M", 0x4D),
    ("N", 0x4E),
    ("O", 0x4F),
    ("P", 0x50),
    ("Q", 0x51),
    ("R", 0x52),
    ("S", 0x53),
    ("T", 0x54),
    ("U", 0x55),
    ("V", 0x56),
    ("W", 0x57),
    ("X", 0x58),
    ("Y", 0x59),
    ("Z", 0x5A),
    ("0", 0x30),
    ("1", 0x31),
    ("2", 0x32),
    ("3", 0x33),
    ("4", 0x34),
    ("5", 0x35),
    ("6", 0x36),
    ("7", 0x37),
    ("8", 0x38),
    ("9", 0x39),
    ("F1", 0x70),
    ("F2", 0x71),
    ("F3", 0x72),
    ("F4", 0x73),
    ("F5", 0x74),
    ("F6", 0x75),
    ("F7", 0x76),
    ("F8", 0x77),
    ("F9", 0x78),
    ("F10", 0x79),
    ("F11", 0x7A),
    ("F12", 0x7B),
    ("Space", 0x20),
    ("Tab", 0x09),
    ("CapsLock", 0x14),
    ("Enter", 0x0D),
    ("Backspace", 0x08),
    ("Delete", 0x2E),
    ("Insert", 0x2D),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Pause", 0x13),
    ("Up", 0x26),
    ("Down", 0x28),
    ("Left", 0x25),
    ("Right", 0x27),
    ("Num0", 0x60),
    ("Num1", 0x61),
    ("Num2", 0x62),
    ("Num3", 0x63),
    ("Num4", 0x64),
    ("Num5", 0x65),
    ("Num6", 0x66),
    ("Num7", 0x67),
    ("Num8", 0x68),
    ("Num9", 0x69),
    ("NumMul", 0x6A),
    ("NumAdd", 0x6B),
    ("NumSub", 0x6D),
    ("NumDecimal", 0x6E),
    ("NumDiv", 0x6F),
    ("Semicolon", 0xBA),
    ("Equals", 0xBB),
    ("Comma", 0xBC),
    ("Minus", 0xBD),
    ("Period", 0xBE),
    ("Slash", 0xBF),
    ("Grave", 0xC0),
    ("LBracket", 0xDB),
    ("Backslash", 0xDC),
    ("RBracket", 0xDD),
    ("Quote", 0xDE),
];

/// A main key's name, where it is one of [`KEYS`].
pub fn key_name(vk: u8) -> Option<&'static str> {
    KEYS.iter()
        .find(|(_, code)| *code == vk)
        .map(|(name, _)| *name)
}

/// A main key by name (any case; a few aliases and the punctuation
/// itself), where it is one of [`KEYS`].
pub fn key_vk(name: &str) -> Option<u8> {
    let name = name.trim();
    if let Some((_, vk)) = KEYS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Some(*vk);
    }
    Some(match name.to_ascii_lowercase().as_str() {
        "pgup" => 0x21,
        "pgdn" => 0x22,
        "ins" => 0x2D,
        "del" => 0x2E,
        "caps" => 0x14,
        "return" => 0x0D,
        "spacebar" => 0x20,
        ";" => 0xBA,
        "=" => 0xBB,
        "," => 0xBC,
        "-" => 0xBD,
        "." => 0xBE,
        "/" => 0xBF,
        "`" => 0xC0,
        "[" => 0xDB,
        "\\" => 0xDC,
        "]" => 0xDD,
        "'" => 0xDE,
        _ => return None,
    })
}

/// The modifiers held among raw virtual keys (generic and sided codes).
pub fn mods_of(vks: &[u8]) -> u8 {
    let mut mods = 0;
    for vk in vks {
        mods |= match vk {
            0x10 | 0xA0 | 0xA1 => SHIFT,
            0x11 | 0xA2 | 0xA3 => CTRL,
            0x12 | 0xA4 | 0xA5 => ALT,
            _ => 0,
        };
    }
    mods
}

/// Whether `chord` is held among raw virtual keys: its main key down
/// and at least its modifiers down.
pub fn held(chord: Chord, vks: &[u8]) -> bool {
    vks.contains(&chord.vk) && mods_of(vks) & chord.mods == chord.mods
}

/// Which actions fire among raw virtual keys: a held chord, unless
/// another held chord on the same main key carries more modifiers
/// (`Shift+Home` over `Home`); a tie goes to the earlier action in
/// registry order (the menu first).
pub fn active(chords: [Chord; 4], vks: &[u8]) -> [bool; 4] {
    let mut out = [false; 4];
    for (i, chord) in chords.iter().enumerate() {
        if !held(*chord, vks) {
            continue;
        }
        let beaten = chords.iter().enumerate().any(|(j, other)| {
            other.vk == chord.vk
                && held(*other, vks)
                && (other.mods.count_ones() > chord.mods.count_ones()
                    || (other.mods.count_ones() == chord.mods.count_ones() && j < i))
        });
        out[i] = !beaten;
    }
    out
}

/// The file read: the chords to use (always four, always distinct, the
/// menu always among them) and what was wrong, for the log.
pub struct Parsed {
    pub chords: [Chord; 4],
    pub warnings: Vec<String>,
}

/// Keys an action falls to when its own and its default are both taken,
/// in order. None is reserved; the list is longer than the registry, so
/// one is always free.
const FALLBACKS: [Chord; 8] = [
    Chord::plain(0x79),
    Chord::plain(0x78),
    Chord::plain(0x7A),
    Chord::plain(0x7B),
    Chord::plain(0x24),
    Chord::new(SHIFT, 0x24),
    Chord::plain(0x2D),
    Chord::plain(0x23),
];

/// The file's text read into chords. A missing action is its default,
/// silently (an older file backfills); anything wrong is a warning and
/// that action's default, as the module says.
pub fn parse(text: &str) -> Parsed {
    let mut warnings = Vec::new();
    let mut wanted: [Option<Chord>; 4] = [None; 4];
    let mut seen = [false; 4];
    for (n, line) in text.trim_start_matches('\u{FEFF}').lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with([';', '#', '[']) {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            warnings.push(format!("line {}: not a `key = value` line, ignored", n + 1));
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.split([';', '#']).next().unwrap_or("").trim();
        let Some(def) = ACTIONS.iter().find(|d| d.id == key) else {
            warnings.push(format!("line {}: unknown key `{key}`, ignored", n + 1));
            continue;
        };
        let i = def.action.index();
        if seen[i] {
            warnings.push(format!(
                "line {}: `{key}` given twice, its default {} is used",
                n + 1,
                def.default.name()
            ));
            wanted[i] = None;
            continue;
        }
        seen[i] = true;
        match Chord::parse(value) {
            Some(chord) if chord.reserved().is_none() => wanted[i] = Some(chord),
            Some(chord) => warnings.push(format!(
                "line {}: `{key} = {value}` is {}, a fixed key of the layer, its default {} is used",
                n + 1,
                chord.reserved().unwrap_or("reserved"),
                def.default.name()
            )),
            None => warnings.push(format!(
                "line {}: `{key} = {value}` is not a key, its default {} is used",
                n + 1,
                def.default.name()
            )),
        }
    }
    // Resolve in registry order (menu first): a chord already taken by an
    // earlier action gives way to the default, then to a free fallback.
    let mut chords = defaults();
    let mut taken: Vec<Chord> = Vec::new();
    for def in &ACTIONS {
        let i = def.action.index();
        let mut chord = wanted[i].unwrap_or(def.default);
        if taken.contains(&chord) {
            warnings.push(format!(
                "`{} = {}` is already another shortcut, ",
                def.id,
                chord.name()
            ));
            chord = if !taken.contains(&def.default) {
                def.default
            } else {
                FALLBACKS
                    .iter()
                    .copied()
                    .find(|c| !taken.contains(c))
                    .unwrap_or(def.default)
            };
            if let Some(last) = warnings.last_mut() {
                last.push_str(&format!("{} is used instead", chord.name()));
            }
        }
        chords[i] = chord;
        taken.push(chord);
    }
    Parsed { chords, warnings }
}

/// The file as the launcher and the menu write it: every action, with
/// what the file is and its rules said in its own comments.
pub fn render(chords: [Chord; 4]) -> String {
    let mut out = String::from(
        "; Mixed: the layer's own shortcuts, beside settings.ini. The launcher's Controls\n\
         ; page and the menu's Controls tab write this file; the game reads it at the\n\
         ; start and again whenever it changes, so a change applies without a restart.\n\
         ; Last saved wins. A value that is not a key, a fixed key (F5, F6, F7, F8,\n\
         ; [ and ], Alt+Enter) or a chord another shortcut already has falls back to\n\
         ; that shortcut's default and is said in the log; the menu always keeps a key.\n\
         ; A chord is modifiers (Shift, Ctrl, Alt) and one key, as in Shift+Home, and\n\
         ; where two shortcuts share a key (Home, Shift+Home) the one with\n         ; more modifiers held wins.\n\n",
    );
    for def in &ACTIONS {
        out.push_str(&format!(
            "{} = {}\n",
            def.id,
            chords[def.action.index()].name()
        ));
    }
    out
}

/// The live registry: where the file is, the chords in use, and the
/// file's stamp as last read (`None` inside: no file there).
struct Live {
    path: Option<PathBuf>,
    chords: [Chord; 4],
    stamp: Option<Option<(SystemTime, u64)>>,
    checked: Option<Instant>,
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    path: None,
    chords: defaults(),
    stamp: None,
    checked: None,
});

fn live() -> std::sync::MutexGuard<'static, Live> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

fn stamp_of(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Reads the file at `path` into `state`, saying what was wrong. A file
/// that is not there is the defaults, said once if one was there before;
/// a file that cannot be read keeps the chords in use.
fn read_into(state: &mut Live, path: &Path) {
    state.stamp = Some(stamp_of(path));
    state.checked = Some(Instant::now());
    match std::fs::read_to_string(path) {
        Ok(text) => {
            let parsed = parse(&text);
            for warning in &parsed.warnings {
                tracing::warn!("mixed-keys: {}: {warning}", path.display());
            }
            if parsed.chords != state.chords {
                state.chords = parsed.chords;
                tracing::info!(
                    "mixed-keys: {}: menu {}, hud {}, nr {}, nr scale {}",
                    path.display(),
                    state.chords[0].name(),
                    state.chords[1].name(),
                    state.chords[2].name(),
                    state.chords[3].name()
                );
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if state.chords != defaults() {
                tracing::warn!(
                    "mixed-keys: {} is gone, the default shortcuts are used",
                    path.display()
                );
            }
            state.chords = defaults();
        }
        Err(e) => {
            tracing::warn!(
                "mixed-keys: {} not read ({e}), the shortcuts in use stay",
                path.display()
            );
        }
    }
}

/// Where the file is, from the title's settings file: beside it. Reads
/// it now; [`chords`] keeps it current after that.
pub fn init_beside(settings: &Path) {
    let path = settings.with_file_name(FILE_NAME);
    let mut state = live();
    state.path = Some(path.clone());
    state.chords = defaults();
    read_into(&mut state, &path);
}

/// The file's path, where [`init_beside`] has run.
pub fn path() -> Option<PathBuf> {
    live().path.clone()
}

/// How often the file's mtime is looked at, at most: the input polls
/// ask for the chords far oftener than a save can matter.
const RECHECK: Duration = Duration::from_millis(250);

/// The chords in use, the file re-read first where it changed since the
/// last look (mtime and size).
pub fn chords() -> [Chord; 4] {
    let mut state = live();
    if let Some(path) = state.path.clone()
        && state.checked.is_none_or(|at| at.elapsed() >= RECHECK)
    {
        state.checked = Some(Instant::now());
        if state.stamp != Some(stamp_of(&path)) {
            read_into(&mut state, &path);
        }
    }
    state.chords
}

/// One action's chord in use.
pub fn chord(action: Action) -> Chord {
    chords()[action.index()]
}

/// Every chord set at once and the file written (the menu's Controls
/// tab): refused, with why, where a chord is reserved or two actions
/// would share one, so what is written always reads back as itself.
pub fn set_all(next: [Chord; 4]) -> Result<PathBuf, String> {
    for (i, chord) in next.iter().enumerate() {
        if key_name(chord.vk).is_none() {
            return Err("that is not a key a shortcut can be".to_owned());
        }
        if let Some(fixed) = chord.reserved() {
            return Err(format!("{} is a fixed key of the layer", fixed));
        }
        if next[..i].contains(chord) {
            return Err(format!("{} is already another shortcut", chord.name()));
        }
    }
    let mut state = live();
    let Some(path) = state.path.clone() else {
        return Err("the shortcuts file is not known yet".to_owned());
    };
    let new = path.with_extension("ini.new");
    std::fs::write(&new, render(next))
        .and_then(|()| std::fs::rename(&new, &path))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    state.chords = next;
    state.stamp = Some(stamp_of(&path));
    state.checked = Some(Instant::now());
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_the_fixed_keys_of_before() {
        assert_eq!(
            defaults().map(Chord::name),
            ["F10", "F9", "Home", "Shift+Home"]
        );
        assert_eq!(parse("").chords, defaults());
        assert!(parse("").warnings.is_empty());
    }

    #[test]
    fn a_chord_parses_with_its_modifiers_in_any_order() {
        assert_eq!(Chord::parse("Shift+Home"), Some(Chord::new(SHIFT, 0x24)));
        assert_eq!(Chord::parse("home+shift"), None);
        assert_eq!(
            Chord::parse("ctrl+alt+f9"),
            Some(Chord::new(CTRL | ALT, 0x78))
        );
        assert_eq!(Chord::parse("F10"), Some(Chord::plain(0x79)));
        assert_eq!(Chord::parse("Shift"), None);
        assert_eq!(Chord::parse("Esc"), None);
        assert_eq!(Chord::parse("Mouse1"), None);
        assert_eq!(Chord::parse("Shift+Shift+Home"), None);
        assert_eq!(Chord::parse(""), None);
        assert_eq!(
            Chord::new(CTRL | ALT | SHIFT, 0x24).name(),
            "Ctrl+Alt+Shift+Home"
        );
    }

    #[test]
    fn a_plain_chord_fires_with_a_modifier_held_and_the_specific_one_wins() {
        let home = Chord::plain(0x24);
        let shifted = Chord::new(SHIFT, 0x24);
        // Sprinting (Shift held) does not stop a plain shortcut.
        assert!(held(home, &[0xA0, 0x24]));
        assert!(held(shifted, &[0xA0, 0x24]));
        assert!(!held(shifted, &[0x24]));
        assert!(!held(home, &[0x25]));
        // Home and Shift+Home share a key: only the specific one fires.
        assert_eq!(active(defaults(), &[0x24]), [false, false, true, false]);
        assert_eq!(active(defaults(), &[0xA0, 0x24]), [false, false, false, true]);
        assert_eq!(active(defaults(), &[0xA0, 0x79]), [true, false, false, false]);
    }

    #[test]
    fn an_invalid_or_reserved_value_falls_to_its_default_and_says_so() {
        let parsed = parse("menu = Banana\nhud = F6\nnr = Shift\nunknown = F1\nstray\n");
        assert_eq!(parsed.chords, defaults());
        assert_eq!(parsed.warnings.len(), 5, "{:?}", parsed.warnings);
        // The menu above all: never without a key.
        assert_eq!(parsed.chords[Action::Menu.index()], Chord::plain(0x79));
    }

    #[test]
    fn a_duplicated_action_or_chord_falls_back_and_the_menu_wins() {
        let parsed = parse("menu = F9\nhud = F9\nnr = F11\nnr = F12\n");
        // Menu keeps F9; hud's default is taken, so hud falls to a free
        // fallback; nr given twice is its default.
        assert_eq!(parsed.chords[0].name(), "F9");
        assert_eq!(parsed.chords[1].name(), "F10");
        assert_eq!(parsed.chords[2].name(), "Home");
        assert_eq!(parsed.chords[3].name(), "Shift+Home");
        assert_eq!(parsed.warnings.len(), 2, "{:?}", parsed.warnings);
        let mut distinct = parsed.chords.to_vec();
        distinct.sort_by_key(|c| (c.mods, c.vk));
        distinct.dedup();
        assert_eq!(distinct.len(), 4);
    }

    #[test]
    fn what_render_writes_reads_back_as_itself() {
        let chords = [
            Chord::plain(0x7A),
            Chord::new(CTRL, 0x78),
            Chord::plain(0x24),
            Chord::new(SHIFT, 0x24),
        ];
        let parsed = parse(&render(chords));
        assert_eq!(parsed.chords, chords);
        assert!(parsed.warnings.is_empty(), "{:?}", parsed.warnings);
    }
}
