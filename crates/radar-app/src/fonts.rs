//! Custom font family selection for UI text and numeric figures: DirectWrite system font enumeration,
//! `Copy`-friendly interned family names, `ui.json` serialization, and numeric-text classification.
use crate::lang::Lang;
use serde::{Deserialize, Deserializer, Serializer};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};
use windows::Win32::Graphics::DirectWrite::{DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory5, IDWriteLocalizedStrings};
use windows::core::w;

/// Maximum unique font family names interned per process so malformed files cannot leak unboundedly.
const MAX_INTERNED: usize = 2048;
/// Maximum byte length of an accepted font family name.
const MAX_FAMILY_BYTES: usize = 128;

static INTERNED: LazyLock<Mutex<HashSet<&'static str>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Interns a non-empty font family name into a `'static` string so `Prefs` and `View` remain `Copy`.
pub fn intern(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_FAMILY_BYTES {
        return None;
    }
    let mut set = INTERNED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&existing) = set.get(trimmed) {
        return Some(existing);
    }
    if set.len() >= MAX_INTERNED {
        return None;
    }
    let leaked: &'static str = Box::leak(trimmed.to_owned().into_boxed_str());
    set.insert(leaked);
    Some(leaked)
}

/// `Copy`-friendly optional interned font family name whose `Deserialize` does not impose `'de: 'static`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct FontFamily(pub Option<&'static str>);

impl FontFamily {
    pub const fn as_str(self) -> Option<&'static str> {
        self.0
    }
    pub const fn is_some(self) -> bool {
        self.0.is_some()
    }
    pub const fn is_none_ref(&self) -> bool {
        self.0.is_none()
    }
}

impl serde::Serialize for FontFamily {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Some(s) => serializer.serialize_some(s),
            None => serializer.serialize_none(),
        }
    }
}

impl<'de> Deserialize<'de> for FontFamily {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Option::<String>::deserialize(deserializer)?;
        Ok(Self(raw.as_deref().and_then(intern)))
    }
}

/// Which text role a font preference controls.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum FontSlot {
    Ui,
    Num,
}

/// A selectable font entry: canonical DirectWrite family name (`family`, stored in `ui.json`) and localized display name (`label`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontEntry {
    pub family: &'static str,
    pub label: String,
}

/// Looks up the localized display name for `family` in `list`, falling back to `family` itself.
pub fn display_name<'a>(family: Option<&'a str>, list: &'a [FontEntry]) -> &'a str {
    let Some(fam) = family else { return "默认" };
    list.iter().find(|e| e.family == fam).map_or(fam, |e| e.label.as_str())
}

unsafe fn dwrite_string(names: &IDWriteLocalizedStrings, index: u32) -> Option<String> {
    let len = unsafe { names.GetStringLength(index).ok()? };
    if len == 0 || len > 256 {
        return None;
    }
    let mut buf = vec![0u16; len as usize + 1];
    unsafe { names.GetString(index, &mut buf).ok()? };
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16(&buf[..end]).ok()
}

unsafe fn find_locale(names: &IDWriteLocalizedStrings, locale: windows::core::PCWSTR) -> Option<String> {
    let mut index = 0u32;
    let mut exists = windows::core::BOOL(0);
    unsafe { names.FindLocaleName(locale, &mut index, &mut exists).ok()? };
    if exists.as_bool() { unsafe { dwrite_string(names, index) } } else { None }
}

/// Enumerates DirectWrite system font families plus built-in faces (`Barlow`, `Inter Num`, loaded `MiSans`),
/// prioritizing localized CJK faces in CJK UIs so common fonts appear near the top.
pub fn system_fonts(lang: Lang) -> Vec<FontEntry> {
    let mut out: Vec<FontEntry> = Vec::new();
    let mut seen: HashSet<&'static str> = HashSet::new();

    for (builtin, label) in [("Barlow", "Barlow"), ("Inter Num", "Inter Num")] {
        if let Some(fam) = intern(builtin)
            && seen.insert(fam)
        {
            out.push(FontEntry { family: fam, label: label.to_string() });
        }
    }
    if let Some(mi) = crate::misans::family()
        && let Some(fam) = intern(mi)
        && seen.insert(fam)
    {
        out.push(FontEntry { family: fam, label: mi.to_string() });
    }

    // SAFETY: Read-only DirectWrite enumeration on local factory/collection interfaces.
    let _ = unsafe {
        (|| -> windows::core::Result<()> {
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let mut coll = None;
            dw.GetSystemFontCollection(false, &mut coll, false)?;
            let Some(coll) = coll else { return Ok(()) };
            let count = coll.GetFontFamilyCount();
            let pref_locale = match lang {
                Lang::Zh => w!("zh-cn"),
                Lang::Tw => w!("zh-tw"),
                Lang::Ja => w!("ja-jp"),
                Lang::En => w!("en-us"),
            };
            for i in 0..count {
                let Ok(fam) = coll.GetFontFamily(i) else { continue };
                let Ok(names) = fam.GetFamilyNames() else { continue };
                let canonical = find_locale(&names, w!("en-us")).or_else(|| dwrite_string(&names, 0));
                let Some(canonical) = canonical else { continue };
                if canonical.starts_with('@') {
                    continue;
                }
                let Some(interned) = intern(&canonical) else { continue };
                if !seen.insert(interned) {
                    continue;
                }
                let label = find_locale(&names, pref_locale).unwrap_or(canonical);
                out.push(FontEntry { family: interned, label });
            }
            Ok(())
        })()
    };

    let cjk_first = lang != Lang::En;
    out.sort_by(|a, b| {
        let rank = |e: &FontEntry| -> u8 {
            if cjk_first && e.label.chars().any(|c| c >= '\u{2e80}') {
                0
            } else {
                1
            }
        };
        rank(a)
            .cmp(&rank(b))
            .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
            .then_with(|| a.family.cmp(b.family))
    });
    out
}

/// Returns true when `text` is a standalone numeric figure (`56%`, `+24`, `−1.5%`, `1,520`, `8.5万`, `13.4w`,
/// `123k`, `约1520`, `12:34`, `3/12`, `999%+`, `120场`, `2026-12-11`), excluding ship names (`Z-52`, `I-56`),
/// player names (`Player_007`), versions (`v0.1.20`), and prose containing numbers (`近7天战绩`).
pub fn is_numeric(text: &str) -> bool {
    let s = text.trim();
    if s.is_empty() {
        return false;
    }
    let mut s = s;
    for prefix in ["约", "約", "~", "≈"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim_start();
            break;
        }
    }
    if s.is_empty() {
        return false;
    }
    let mut rest = s;
    for suffix in ["pts", "pt", "%+", "万", "萬", "亿", "億", "场", "場", "戦", "局", "秒", "分", "天", "人", "次", "k", "K", "w", "W", "m", "M", "s", "d", "h", "x", "×", "%"] {
        if let Some(head) = rest.strip_suffix(suffix)
            && head.trim_end().chars().last().is_some_and(|c| c.is_ascii_digit() || matches!(c, ')' | '%'))
        {
            rest = head.trim_end();
            break;
        }
    }
    let mut has_digit = false;
    let mut prev_digit = false;
    for c in rest.chars() {
        if c.is_ascii_digit() {
            has_digit = true;
            prev_digit = true;
        } else if (matches!(c, '万' | '萬' | 'k' | 'K' | 'w' | 'W') && prev_digit)
            || matches!(c, '.' | ',' | '+' | '-' | '−' | '%' | ':' | '/' | '×' | '~' | '≈' | '#' | ' ' | '(' | ')')
        {
            prev_digit = false;
        } else {
            return false;
        }
    }
    has_digit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_classification_covers_figures_and_excludes_names_and_prose() {
        for yes in [
            "56%", "54.2%", "+24", "−24", "-12.5", "1,520", "89,420", "0", "8.5万", "8.5萬", "13.4w", "7.8W", "123k", "12.3K", "约1520", "≈8.4万", "12:34", "2026-12-11", "999%+", "1.5×", "3 / 12", "120场", "80%", "110%",
        ] {
            assert!(is_numeric(yes), "expected numeric: {yes:?}");
        }
        for no in [
            "", "–", "—", "-", "+", "Z-52", "I-56", "U-2501", "Player_007", "v0.1.20", "近7天战绩", "五五开至少打 8.5万", "实时胜率", "俾斯麦", "12v12", "TOP 1", "k1", "w2",
        ] {
            assert!(!is_numeric(no), "expected non-numeric: {no:?}");
        }
    }

    #[test]
    fn directwrite_system_fonts_lists_builtins_and_unique_families() {
        let list = system_fonts(Lang::Zh);
        assert!(list.iter().any(|e| e.family == "Barlow"));
        assert!(list.iter().any(|e| e.family == "Inter Num"));
        assert!(list.len() > 2);
        let mut seen = HashSet::new();
        for entry in &list {
            assert!(!entry.family.is_empty() && !entry.label.is_empty());
            assert!(!entry.family.starts_with('@'));
            assert!(seen.insert(entry.family), "duplicate {}", entry.family);
        }
    }
}
