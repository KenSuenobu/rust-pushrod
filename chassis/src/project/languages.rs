// Pushrod
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! # The project's languages
//!
//! The string table holds each string's text in the project's default language.  A project may
//! add other languages, such as `fr` or `pt-BR`; each one holds a translation of some or all of
//! the strings ([`Translation`], saved in the resource file next to the string table).  A string
//! a language leaves untranslated shows its default text, and the [missing translations
//! report](missing) lists it.
//!
//! ```mermaid
//! flowchart LR
//!     table[String table: default text] --> fr[fr: translations]
//!     table --> de[de: translations]
//!     fr -->|untranslated| fallback[Default text shown]
//!     fr --> report[Missing translations report]
//!     de --> report
//! ```
//!
//! Every function here changes a [`FormFile`] in memory; the caller pushes the change onto the
//! undo stack and saves the file.  A string's translations follow it: renaming keeps them (they
//! are stored by ID), duplicating copies them, and deleting removes them.

use pushrod::form::{FormFile, MAX_LANGUAGE_TAG, Translation, is_language_tag};

use super::resources::{ResourceError, ResourceKind, id_of};

/// The most languages a project may have besides its default language.
pub const MAX_LANGUAGES: usize = 16;

/// The strings a language has no translation for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingTranslations {
    /// The language's tag, such as `fr`.
    pub language: String,
    /// The names of the untranslated strings, in ID order.
    pub strings: Vec<String>,
}

/// Returns the project's languages, besides its default language.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The language tags, in the order they were added.
pub fn languages(file: &FormFile) -> Vec<String> {
    file.resources
        .translations
        .iter()
        .map(|t| t.language.clone())
        .collect()
}

/// Checks a language tag for a new language: well formed (a language of 2 to 8 letters, then
/// subtags such as `-BR` or `-Hant`), not one the project already has (ignoring case), and not
/// more than [`MAX_LANGUAGES`].
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `tag` - The tag typed.
///
/// # Returns
///
/// `Ok(())` when the language can be added.
///
/// # Errors
///
/// A [`ResourceError`] saying why it cannot.
pub fn validate_language(file: &FormFile, tag: &str) -> Result<(), ResourceError> {
    if !is_language_tag(tag) {
        return Err(ResourceError(format!(
            "`{tag}` is not a language tag: use 2 to 8 letters, such as fr, then subtags such as -BR (at most {MAX_LANGUAGE_TAG} characters)"
        )));
    }

    if file.resources.translation(tag).is_some() {
        return Err(ResourceError(format!("The project already has {tag}")));
    }

    if file.resources.translations.len() >= MAX_LANGUAGES {
        return Err(ResourceError(format!(
            "A project can have at most {MAX_LANGUAGES} languages"
        )));
    }

    Ok(())
}

/// Adds a language with no strings translated yet.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `tag` - The language's tag, such as `fr`.
///
/// # Returns
///
/// `Ok(())` once added.
///
/// # Errors
///
/// A [`ResourceError`] if the tag is refused ([`validate_language`]).
pub fn add_language(file: &mut FormFile, tag: &str) -> Result<(), ResourceError> {
    validate_language(file, tag)?;
    file.resources.translations.push(Translation::new(tag));
    Ok(())
}

/// Removes a language and every translation into it.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `tag` - The language's tag; it matches regardless of case.
///
/// # Returns
///
/// `Ok(())` once removed.
///
/// # Errors
///
/// A [`ResourceError`] if the project has no such language.
pub fn remove_language(file: &mut FormFile, tag: &str) -> Result<(), ResourceError> {
    let before = file.resources.translations.len();

    file.resources
        .translations
        .retain(|t| !t.language.eq_ignore_ascii_case(tag));

    if file.resources.translations.len() == before {
        return Err(ResourceError(format!("The project has no language {tag}")));
    }

    Ok(())
}

/// Returns a string's translation into a language.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `language` - The language's tag.
/// * `name` - The string's name.
///
/// # Returns
///
/// The translated text, or `None` when the string is untranslated, or there is no such string
/// or language.
pub fn translation(file: &FormFile, language: &str, name: &str) -> Option<String> {
    let id = id_of(file, ResourceKind::Strings, name)?;

    file.resources
        .translation(language)?
        .strings
        .get(&id)
        .cloned()
}

/// Sets a string's translation into a language.  Empty text removes the translation, so the
/// string shows its default text and is listed as missing.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `language` - The language's tag.
/// * `name` - The string's name.
/// * `text` - The translated text.
///
/// # Returns
///
/// `Ok(())` once set.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such string or language.
pub fn set_translation(
    file: &mut FormFile,
    language: &str,
    name: &str,
    text: &str,
) -> Result<(), ResourceError> {
    let id = id_of(file, ResourceKind::Strings, name)
        .ok_or_else(|| ResourceError(format!("There is no string named {name}")))?;
    let translation = file
        .resources
        .translations
        .iter_mut()
        .find(|t| t.language.eq_ignore_ascii_case(language))
        .ok_or_else(|| ResourceError(format!("The project has no language {language}")))?;

    if text.is_empty() {
        translation.strings.remove(&id);
    } else {
        translation.strings.insert(id, text.to_string());
    }

    Ok(())
}

/// Removes every translation of a string, as deleting the string does.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `id` - The string's ID.
pub fn forget_string(file: &mut FormFile, id: u32) {
    for translation in &mut file.resources.translations {
        translation.strings.remove(&id);
    }
}

/// Gives a string the translations of another, as duplicating a string does.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `from` - The original string's ID.
/// * `to` - The copy's ID.
pub fn copy_string(file: &mut FormFile, from: u32, to: u32) {
    for translation in &mut file.resources.translations {
        if let Some(text) = translation.strings.get(&from).cloned() {
            translation.strings.insert(to, text);
        }
    }
}

/// Lists, for each language, the strings it has no translation for.  A string whose default
/// text is empty has nothing to translate, so it is never missing.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// One entry per language, in the order the languages were added; a language with every
/// string translated has an empty list.
pub fn missing(file: &FormFile) -> Vec<MissingTranslations> {
    let mut strings: Vec<_> = file
        .resources
        .strings
        .iter()
        .filter(|e| !e.value.is_empty())
        .collect();

    strings.sort_by_key(|e| e.id);

    file.resources
        .translations
        .iter()
        .map(|t| MissingTranslations {
            language: t.language.clone(),
            strings: strings
                .iter()
                .filter(|e| !t.strings.contains_key(&e.id))
                .map(|e| e.name.clone())
                .collect(),
        })
        .collect()
}

/// Returns the missing translations report as lines of text, one per language, such as
/// `fr: 2 missing: SAVE_FAILED, QUIT` or `de: every string translated`.
///
/// # Arguments
///
/// * `file` - The resource file.
///
/// # Returns
///
/// The lines; one line saying so when the project has no languages.
pub fn missing_report(file: &FormFile) -> Vec<String> {
    let missing = missing(file);

    if missing.is_empty() {
        return vec!["The project has no languages besides its default text".to_string()];
    }

    missing
        .iter()
        .map(|m| match m.strings.len() {
            0 => format!("{}: every string translated", m.language),
            n => format!("{}: {n} missing: {}", m.language, m.strings.join(", ")),
        })
        .collect()
}
