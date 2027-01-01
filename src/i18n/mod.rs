// src/i18n/mod.rs
//
// Fluent-based internationalisation for the client.
//
// The translation catalogues live in `client/locales/<lang>/main.ftl` and are
// embedded into the binary at compile time by `fluent-templates`. English
// (`en`) is the source locale and the fallback: any key missing from `sk`/`cs`
// resolves to its English value, so the UI never shows a raw key.
//
// Usage from UI code:
//
//     use crate::tr;
//     block.title(tr!("login-title"));                 // simple lookup
//     let msg = tr!("import-rows", "count" => n);       // with arguments
//
// The active language is a process-global set once at startup from
// `[i18n] language` in `config.toml` (see `i18n::set_language`).

use fluent_templates::{LanguageIdentifier, Loader, static_loader};
use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::RwLock;

use crate::config::binds::config::Language;

static_loader! {
    static LOCALES = {
        locales: "./locales",
        fallback_language: "en",
        // Strip Fluent's default bidi isolation marks; a TUI renders raw cells
        // and the U+2068/U+2069 markers would show up as stray glyphs.
        customise: |bundle| bundle.set_use_isolating(false),
    };
}

fn en() -> LanguageIdentifier {
    "en".parse().expect("en is a valid language identifier")
}

/// The process-wide active locale. Defaults to English until `set_language`
/// is called during startup.
static CURRENT: RwLock<Option<LanguageIdentifier>> = RwLock::new(None);

/// Sets the active UI language for the whole process. Called once at startup
/// from the loaded [`Config`](crate::config::binds::config::Config).
pub fn set_language(language: Language) {
    let langid: LanguageIdentifier = language.langid_str().parse().unwrap_or_else(|_| en());
    *CURRENT.write().expect("i18n locale lock poisoned") = Some(langid);
}

fn current() -> LanguageIdentifier {
    CURRENT
        .read()
        .expect("i18n locale lock poisoned")
        .clone()
        .unwrap_or_else(en)
}

/// Looks up `key` in the active locale, falling back to English. Returns the
/// key itself (in debug-visible form) if it is missing everywhere, so a typo
/// is obvious on screen rather than silently empty.
pub fn lookup(key: &str) -> String {
    LOCALES
        .try_lookup(&current(), key)
        .unwrap_or_else(|| format!("⟪{key}⟫"))
}

/// Like [`lookup`] but interpolates `{ $name }` placeholders from `args`.
pub fn lookup_args(
    key: &str,
    args: &HashMap<Cow<'static, str>, fluent_templates::fluent_bundle::FluentValue<'_>>,
) -> String {
    LOCALES
        .try_lookup_with_args(&current(), key, args)
        .unwrap_or_else(|| format!("⟪{key}⟫"))
}

/// Translate a Fluent key to a `String` in the active locale.
///
/// ```ignore
/// tr!("login-title")                       // -> "Login"
/// tr!("import-rows", "count" => count)      // with named arguments
/// ```
#[macro_export]
macro_rules! tr {
    ($key:expr) => {
        $crate::i18n::lookup($key)
    };
    ($key:expr, $($name:expr => $value:expr),+ $(,)?) => {{
        let mut args: std::collections::HashMap<
            std::borrow::Cow<'static, str>,
            $crate::i18n::fluent_value::FluentValue,
        > = std::collections::HashMap::new();
        $(
            args.insert(std::borrow::Cow::Borrowed($name), $value.into());
        )+
        $crate::i18n::lookup_args($key, &args)
    }};
}

/// Re-export so the `tr!` macro can name the argument value type without callers
/// having to depend on `fluent-templates` directly.
pub mod fluent_value {
    pub use fluent_templates::fluent_bundle::FluentValue;
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Collects the message identifiers (the `key` in `key = value`) declared in
    /// a `.ftl` file. Ignores comments, blank lines, and continuation lines.
    fn keys_in(path: &Path) -> BTreeSet<String> {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
        text.lines()
            .filter_map(|line| {
                let line = line.trim_start();
                if line.starts_with('#') {
                    return None;
                }
                // A message line starts at column 0 with `identifier =`.
                let (key, _) = line.split_once('=')?;
                let key = key.trim();
                if !key.is_empty()
                    && key
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                {
                    Some(key.to_string())
                } else {
                    None
                }
            })
            .collect()
    }

    /// The embedded catalogue resolves a known key and falls back to English
    /// for an unset locale, and an unknown key is rendered visibly rather than
    /// silently empty.
    #[test]
    fn lookup_resolves_and_falls_back() {
        // Default (no language set) resolves against English.
        assert_eq!(super::lookup("login-title"), "Login");
        // Slovak currently mirrors English placeholders, so it still resolves.
        super::set_language(crate::config::binds::config::Language::Slovak);
        assert!(!super::lookup("login-title").is_empty());
        // Unknown keys are made obvious on screen.
        assert!(super::lookup("does-not-exist").contains("does-not-exist"));
        super::set_language(crate::config::binds::config::Language::English);
    }

    /// Asks the catalogue directly, because `set_language` changes the whole
    /// process and tests run side by side.
    #[test]
    fn a_region_uses_its_language_and_an_unknown_language_uses_english() {
        use fluent_templates::Loader;

        let lookup = |language: &str, key: &str| {
            super::LOCALES.try_lookup(&language.parse().unwrap(), key)
        };
        assert_eq!(lookup("sk", "login-title").as_deref(), Some("Prihlásenie"));
        assert_eq!(lookup("sk-SK", "login-title").as_deref(), Some("Prihlásenie"));
        assert_eq!(lookup("cs", "login-title").as_deref(), Some("Přihlášení"));
        assert_eq!(lookup("de", "login-title").as_deref(), Some("Login"));
        assert_eq!(lookup("de", "does-not-exist"), None);
    }

    #[test]
    fn arguments_are_inserted_without_isolation_marks() {
        use fluent_templates::Loader;

        let args = std::collections::HashMap::from([(
            std::borrow::Cow::Borrowed("endpoint"),
            super::fluent_value::FluentValue::from("localhost"),
        )]);
        assert_eq!(
            super::LOCALES
                .try_lookup_with_args(&super::en(), "login-server-status", &args)
                .as_deref(),
            Some("Server: localhost · connected")
        );
    }

    /// Every locale must declare exactly the same set of keys as the English
    /// source. A failure here means a translator added/removed/renamed a key, or
    /// a developer added a key to `en` without seeding `sk`/`cs`.
    #[test]
    fn all_locales_have_identical_keys() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("locales");
        let en = keys_in(&root.join("en").join("main.ftl"));
        assert!(!en.is_empty(), "en/main.ftl declared no keys");

        for locale in ["sk", "cs"] {
            let other = keys_in(&root.join(locale).join("main.ftl"));
            let missing: Vec<_> = en.difference(&other).collect();
            let extra: Vec<_> = other.difference(&en).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "locale `{locale}` keys diverge from en — missing: {missing:?}, extra: {extra:?}",
            );
        }
    }
}
