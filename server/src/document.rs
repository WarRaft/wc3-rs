//! An open document: the editor's current text of a file, kept in sync
//! through incremental edits, and the position math between the editor's
//! UTF-16 `(line, character)` and the parsers' 1-based codepoint columns.

use std::sync::{Arc, OnceLock};
use std::path::{Path, PathBuf};

use parser_rs::ColumnEncoding;

/// An editor position: 0-based line and 0-based UTF-16 character, as
/// VS Code counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

impl Position {
    pub fn new(line: u32, character: u32) -> Position {
        Position { line, character }
    }
}

/// An editor range, end-exclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Range {
    pub start: Position,
    pub end: Position,
}

impl Range {
    pub fn new(start: Position, end: Position) -> Range {
        Range { start, end }
    }
}

/// A language this server analyzes, from the editor's `languageId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Jass,
    Zinc,
    Lua,
    AngelScript,
    Bni,
    /// SYLK tables (`.slk`), via `slk-rs`.
    Slk,
    /// Map string tables (`war3map.wts`), via `wts-rs`.
    Wts,
    /// txt2, XGM's markup (`.txt2`), via `txt2-rs`.
    Txt2,
    /// Frame definitions (`UI\\FrameDef\\*.fdf`), via `fdf-rs`.
    Fdf,
    /// Lists of frame definition files (`.toc`), via `fdf_rs::toc`.
    Toc,
    /// A model's text form (`.mdl`; a `.mdx` shown as it: see `models`),
    /// via `mdx_rs::mdl`.
    Mdl,
}

/// How a BNI file at `path` is read: a `.txt` (or `.ini`) as the game
/// reads its tables (the game's own files, a map's `war3mapSkin.txt` ...,
/// the editor's `TriggerData.txt` and its patches); anything else is one of
/// our text forms (`wc3.bni`, `.bni`, the object data's text ...).
pub fn bni_reading(path: Option<&Path>) -> bni_rs::Reading {
    let game = path.and_then(|p| p.extension()).and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("txt") || e.eq_ignore_ascii_case("ini"));
    if game { bni_rs::Reading::Game } else { bni_rs::Reading::Text }
}

impl Language {
    pub fn from_id(id: &str) -> Option<Language> {
        Some(match id {
            "jass" => Language::Jass,
            "zinc" => Language::Zinc,
            "lua" => Language::Lua,
            "angelscript" => Language::AngelScript,
            "bni" => Language::Bni,
            "slk" => Language::Slk,
            "wts" => Language::Wts,
            "txt2" => Language::Txt2,
            "fdf" => Language::Fdf,
            "wc3-toc" => Language::Toc,
            // A model: a `.mdl`, or a `.mdx` in its text form.
            "mdl" | "mdx" => Language::Mdl,
            // Object data, which the editor shows in its BNI text form
            // (see `objects`).
            "w3a" | "w3b" | "w3d" | "w3h" | "w3q" | "w3t" | "w3u" => Language::Bni,
            // Cameras, in their BNI text form too (see `cameras`).
            "w3c" | "w3e" | "w3i" | "w3r" | "w3s" | "wai" | "imp" | "mmp" | "w3g" | "doo" | "wc3-units" | "wtg" | "w3o" | "wpm" => Language::Bni,
            // A trigger of its own (see `triggers`).
            "trg" => Language::Bni,
            // A map's custom script: code (see `customtext`), Lua in a Lua
            // map, which `Workspace::open` sees to.
            "wct" => Language::Jass,
            _ => return None,
        })
    }

    /// The editor's id for the language (also a Markdown code-fence tag).
    pub fn id(self) -> &'static str {
        match self {
            Language::Jass => "jass",
            Language::Zinc => "zinc",
            Language::Lua => "lua",
            Language::AngelScript => "angelscript",
            Language::Bni => "bni",
            Language::Slk => "slk",
            Language::Wts => "wts",
            Language::Txt2 => "txt2",
            Language::Fdf => "fdf",
            Language::Toc => "wc3-toc",
            Language::Mdl => "mdl",
        }
    }

    /// The language of a file on disk, by its extension, the same mapping
    /// as the extension's (`package.json`; a BNI `.txt` by name in any
    /// case: `bni-names.js`). BNI is `.bni`, and of `.txt`
    /// files, too common to claim, only the game's BNI ones by name
    /// ([`BNI_FILES`]) and a map's `war3map*.txt` (`war3mapSkin.txt` ...),
    /// and the patches to those (`TriggerData.patch.txt`).
    pub fn from_path(path: &Path) -> Option<Language> {
        let name = path.file_name()?.to_str()?.to_ascii_lowercase();
        // A patch to one of them (`TriggerData.patch.txt`, changing
        // `TriggerData.txt` by meaning: `game::Game::read_patched`) is
        // BNI as well.
        let patched = name.strip_suffix(".patch.txt").map(|base| format!("{base}.txt"));
        let name = patched.as_deref().unwrap_or(&name);
        if BNI_FILES.contains(&name) || (name.starts_with("war3map") && name.ends_with(".txt")) {
            return Some(Language::Bni);
        }
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Some(match ext.as_str() {
            "j" | "pld" | "ai" => Language::Jass,
            // A map's custom script, in its text form (see `customtext`):
            // Lua in a Lua map, which `customtext::document` sees to.
            "wct" => Language::Jass,
            "zn" => Language::Zinc,
            "lua" => Language::Lua,
            "as" | "angelscript" => Language::AngelScript,
            "bni" => Language::Bni,
            "slk" => Language::Slk,
            "wts" => Language::Wts,
            "txt2" => Language::Txt2,
            "fdf" => Language::Fdf,
            "toc" => Language::Toc,
            "mdl" => Language::Mdl,
            // A trigger of its own, as text (see `triggers`).
            "trg" => Language::Bni,
            // Not object data (`.w3a` ...): the files are binary. Only
            // their text form, which the editor opens under its own
            // scheme with the file's language id, is BNI (`from_id`).
            _ => return None,
        })
    }
}

/// The game's `.txt` files that are BNI, lowercase: `Units\\*Func.txt`,
/// `Units\\*Strings.txt`, `UI\\WorldEditStrings.txt`, `UI\\TriggerData.txt`
/// ... (checked: each parses without errors, but `ItemStrings.txt`'s one
/// line without a key). Not the ones that aren't BNI: `HelpStrings.txt`,
/// `StartupStrings.txt`, `UI\\Captions\\*`, the chat icon lists, the
/// licenses. Not `config.txt` either, a name too common to claim. The
/// same list as the extension's `bni-names.js` (any case, as here).
pub const BNI_FILES: &[&str] = &[
    "aieditordata.txt",
    "campaignabilityfunc.txt",
    "campaignabilitystrings.txt",
    "campaignstrings.txt",
    "campaignstrings_exp.txt",
    "campaignunitfunc.txt",
    "campaignunitstrings.txt",
    "campaignupgradefunc.txt",
    "campaignupgradestrings.txt",
    "commandfunc.txt",
    "commandstrings.txt",
    "commonabilityfunc.txt",
    "commonabilitystrings.txt",
    "humanabilityfunc.txt",
    "humanabilitystrings.txt",
    "humanunitfunc.txt",
    "humanunitstrings.txt",
    "humanupgradefunc.txt",
    "humanupgradestrings.txt",
    "itemabilityfunc.txt",
    "itemabilitystrings.txt",
    "itemfunc.txt",
    "itemstrings.txt",
    "macstrings.txt",
    "macworldeditstrings.txt",
    "miscdata.txt",
    "miscgame.txt",
    "miscui.txt",
    "neutralabilityfunc.txt",
    "neutralabilitystrings.txt",
    "neutralunitfunc.txt",
    "neutralunitstrings.txt",
    "neutralupgradefunc.txt",
    "neutralupgradestrings.txt",
    "nightelfabilityfunc.txt",
    "nightelfabilitystrings.txt",
    "nightelfunitfunc.txt",
    "nightelfunitstrings.txt",
    "nightelfupgradefunc.txt",
    "nightelfupgradestrings.txt",
    "orcabilityfunc.txt",
    "orcabilitystrings.txt",
    "orcunitfunc.txt",
    "orcunitstrings.txt",
    "orcupgradefunc.txt",
    "orcupgradestrings.txt",
    "telemetry.txt",
    "tipstrings.txt",
    "triggerdata.txt",
    "triggerstrings.txt",
    "undeadabilityfunc.txt",
    "undeadabilitystrings.txt",
    "undeadunitfunc.txt",
    "undeadunitstrings.txt",
    "undeadupgradefunc.txt",
    "undeadupgradestrings.txt",
    "uniteditordata.txt",
    "unitglobalstrings.txt",
    "war3skins.txt",
    "worldeditdata.txt",
    "worldeditgamestrings.txt",
    "worldeditlayout.txt",
    "worldeditstrings.txt",
];

/// A file's text as the server keeps it: UTF-8, invalid bytes replaced,
/// without a leading byte-order mark. The editor holds the text without
/// it too, so positions agree; `war3map.wts` and other World Editor files
/// start with one.
pub fn decode(bytes: Vec<u8>) -> String {
    let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    match text.strip_prefix('\u{FEFF}') {
        Some(rest) => rest.to_string(),
        None => text,
    }
}

/// A document: its text written only through [`Document::apply`] (made
/// with [`Document::new`]), so its lines ([`Document::lines`]) are found
/// once a version, not again a query.
#[derive(Debug, Clone)]
pub struct Document {
    pub language: Language,
    pub version: i32,
    pub text: String,
    /// The file on disk, used to find the document's project. `None` for
    /// an unsaved or non-file document.
    pub path: Option<PathBuf>,
    /// `text`'s lines, found when first asked for.
    lines: LinesOnce,
    /// What `text` parses to, each reading found when first asked for.
    parsed: Parsed,
    /// Which text it is: a number no other document's text has had,
    /// new with every change ([`Document::revision`]).
    revision: u64,
}

/// A revision no text has had yet.
fn next_revision() -> u64 {
    static REVISIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    REVISIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// A text's readings, each made once a version when first asked for: the
/// analysis and every query of the version read the same (a text form's
/// hints, hover, colors, the trigger editor's views).
#[derive(Debug, Default)]
struct Parsed {
    bni: OnceLock<Arc<bni_rs::Document>>,
    trigger: OnceLock<Arc<wtg_rs::text::ParsedTrigger>>,
    triggers: OnceLock<Arc<wtg_rs::text::Parsed>>,
    slk: OnceLock<Arc<slk_rs::Document>>,
    txt2: OnceLock<Arc<txt2_rs::Document>>,
    /// A trigger's problems checked against the editor's data, by which
    /// reading of it (`Names::triggers_id`).
    checked: std::sync::Mutex<Option<(u64, Arc<Vec<parser_rs::ParseError>>)>>,
}

impl Clone for Parsed {
    fn clone(&self) -> Parsed {
        let checked = self.checked.lock().map(|c| c.clone()).unwrap_or_default();
        Parsed {
            bni: self.bni.clone(),
            trigger: self.trigger.clone(),
            triggers: self.triggers.clone(),
            slk: self.slk.clone(),
            txt2: self.txt2.clone(),
            checked: std::sync::Mutex::new(checked),
        }
    }
}

impl Document {
    pub fn new(language: Language, version: i32, text: String, path: Option<PathBuf>) -> Document {
        Document { language, version, text, path, lines: LinesOnce::default(), parsed: Parsed::default(), revision: next_revision() }
    }

    /// Which text it is: two documents of the same revision have the same
    /// text (a copy of one), a changed text a new one. What's worked out
    /// of several documents is kept by their revisions.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// The text read as BNI, as the server reads its file: triggers'
    /// text forms, a trigger's own and an AI file's each value the rest of
    /// its line, calls with their own syntax (`wtg_rs::text::parse_bni`);
    /// a game's `.txt` / `.ini` as the game ([`bni_reading`]); the rest as
    /// text forms (`bni_rs::parse_text`).
    pub fn bni(&self) -> &bni_rs::Document {
        self.parsed.bni.get_or_init(|| {
            let path = self.path.as_deref();
            let calls = path.is_some_and(|p| crate::triggers::has_call_values(p) || crate::ai::is_ai_file(p));
            Arc::new(if calls { wtg_rs::text::parse_bni(&self.text) } else { bni_rs::Parser::parse_as(&self.text, bni_reading(path), &|_| false) })
        })
    }

    /// The text read as one trigger's (`.trg`; `wtg_rs::text::trigger_from_text`,
    /// without the editor's data).
    pub fn trigger(&self) -> &wtg_rs::text::ParsedTrigger {
        self.parsed.trigger.get_or_init(|| Arc::new(wtg_rs::text::trigger_from_text(&self.text, None)))
    }

    /// The text read as a map's triggers (`.wtg`; `wtg_rs::text::from_text`:
    /// `from_bni` of [`Document::bni`], a `.wtg`'s read as triggers read
    /// it), without the editor's data.
    pub fn triggers(&self) -> &wtg_rs::text::Parsed {
        self.parsed.triggers.get_or_init(|| Arc::new(wtg_rs::text::from_bni(self.bni(), &self.text, None)))
    }

    /// The problems of the text read as one trigger's, checked against
    /// the editor's data `data` too (`trigger_from_text` with it): kept
    /// for the reading `id` of the data (`Names::triggers_id`; 0 isn't).
    pub fn trigger_checked(&self, data: &wtg_rs::TriggerData, id: u64) -> Arc<Vec<parser_rs::ParseError>> {
        let read = || Arc::new(wtg_rs::text::trigger_from_text(&self.text, Some(data)).errors);
        if id == 0 {
            return read();
        }
        let Ok(mut kept) = self.parsed.checked.lock() else { return read() };
        match kept.as_ref() {
            Some((k, errors)) if *k == id => errors.clone(),
            _ => {
                let errors = read();
                *kept = Some((id, errors.clone()));
                errors
            }
        }
    }

    /// The text read as SYLK (`slk_rs::parse`).
    pub fn slk(&self) -> &slk_rs::Document {
        self.parsed.slk.get_or_init(|| Arc::new(slk_rs::parse(&self.text)))
    }

    /// The text read as txt2 (`txt2_rs::parse`).
    pub fn txt2(&self) -> &txt2_rs::Document {
        self.parsed.txt2.get_or_init(|| Arc::new(txt2_rs::parse(&self.text)))
    }

    /// Where each line of the text starts: found once for the text as it
    /// is (every query of a version reads the same).
    pub fn lines(&self) -> &LineIndex {
        self.lines.of(&self.text)
    }

    /// Replaces `range` with `new_text`.
    pub fn apply(&mut self, range: Range, new_text: &str) {
        let lines = self.lines();
        let start = lines.offset(&self.text, range.start);
        let end = lines.offset(&self.text, range.end).max(start);
        self.text.replace_range(start..end, new_text);
        self.lines = LinesOnce::default();
        self.parsed = Parsed::default();
        self.revision = next_revision();
    }
}

/// [`LineIndex`] of a text, made when first asked for; no part of what
/// it's in (two are equal, whether made or not).
#[derive(Debug, Clone, Default)]
pub struct LinesOnce(std::sync::OnceLock<LineIndex>);

impl PartialEq for LinesOnce {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl LinesOnce {
    pub fn of(&self, text: &str) -> &LineIndex {
        self.0.get_or_init(|| LineIndex::new(text))
    }
}

/// The byte offset where each line starts, so a position converts without
/// rescanning the file.
#[derive(Debug, Clone)]
pub struct LineIndex {
    starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(text: &str) -> LineIndex {
        // Every line break, as the editor and the parsers count them:
        // `\r\n`, `\n`, a lone `\r` (`parser_rs::lines`).
        LineIndex { starts: parser_rs::lines::line_starts(text) }
    }

    /// The text of 0-based `line`, without its line break. Empty past the
    /// end.
    pub fn line<'a>(&self, text: &'a str, line: usize) -> &'a str {
        let Some(&start) = self.starts.get(line) else {
            return "";
        };
        let end = self.starts.get(line + 1).copied().unwrap_or(text.len());
        let text = &text[start..end];
        let text = text.strip_suffix('\n').unwrap_or(text);
        text.strip_suffix('\r').unwrap_or(text)
    }

    /// The byte offset of an editor position. A character past the line's
    /// end is clamped to it, and a line past the end to the end of text.
    pub fn offset(&self, text: &str, pos: Position) -> usize {
        let Some(&start) = self.starts.get(pos.line as usize) else {
            return text.len();
        };
        let line = self.line(text, pos.line as usize);
        let mut units = 0;
        for (i, c) in line.char_indices() {
            if units >= pos.character as usize {
                return start + i;
            }
            units += c.len_utf16();
        }
        start + line.len()
    }

    /// The 1-based codepoint column of an editor position (the parsers'
    /// convention), clamped to the line's end.
    pub fn column(&self, text: &str, pos: Position) -> usize {
        let line = self.line(text, pos.line as usize);
        let mut units = 0;
        let mut col = 1;
        for c in line.chars() {
            if units >= pos.character as usize {
                break;
            }
            units += c.len_utf16();
            col += 1;
        }
        col
    }

    /// The editor range of 1-based `line`, codepoint columns
    /// `col..end_col` (end-exclusive), as every parser reports them.
    pub fn range(&self, text: &str, line: usize, col: usize, end_col: usize) -> Range {
        let line0 = line.saturating_sub(1);
        let line_text = self.line(text, line0);
        let utf16 = |c: usize| ColumnEncoding::Utf16.from_codepoints(line_text, c).saturating_sub(1) as u32;
        Range::new(
            Position::new(line0 as u32, utf16(col)),
            Position::new(line0 as u32, utf16(end_col)),
        )
    }

    /// The editor range of a parser span, which may cross lines (1-based
    /// lines, codepoint columns; column 1 of a line is its start).
    pub fn span(&self, text: &str, span: parser_rs::Span) -> Range {
        let pos = |line: usize, col: usize| {
            let line0 = line.saturating_sub(1);
            let line_text = self.line(text, line0);
            Position::new(line0 as u32, ColumnEncoding::Utf16.from_codepoints(line_text, col).saturating_sub(1) as u32)
        };
        Range::new(pos(span.start_line, span.start_col), pos(span.end_line, span.end_col))
    }

    /// The editor range covering 1-based `line` as a whole.
    pub fn whole_line(&self, text: &str, line: usize) -> Range {
        let line0 = line.saturating_sub(1);
        let len = self.line(text, line0).encode_utf16().count() as u32;
        Range::new(Position::new(line0 as u32, 0), Position::new(line0 as u32, len))
    }
}

#[cfg(test)]
#[path = "document.test.rs"]
mod tests;
