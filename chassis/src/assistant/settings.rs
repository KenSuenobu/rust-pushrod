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

//! # Assistant settings
//!
//! What the person chose about AI assistants: who may connect, what waits for review, what asks
//! first, which tools are offered, and how far they reach.  They are per user, kept with
//! Chassis's own [settings](crate::settings), never in a project, and edited on the
//! **Assistant** page of [the settings dialog](super::settings_dialog).
//!
//! [`AssistantSettings::default`] holds the safe values, and **Restore Defaults** returns to
//! them ([`AssistantSettings::restored`]).  A setting that is lowered from its default is a
//! [`Protection`] switched off: the page marks it, and lowering it asks first
//! ([`Protection::question`]).
//!
//! No check reads these fields itself: they are combined with the open project's own rules into
//! one [`AssistantPolicy`](super::policy::AssistantPolicy), and that is what the server, the
//! tools, and review mode consult.

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;

use serde_json::{Value, json};

/// The address Chassis listens on by default: this computer only.
pub const DEFAULT_ADDRESS: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

/// How many calls that can change something a turn may make by default.
pub const DEFAULT_MAX_CALLS: u32 = 200;

/// The fewest and the most calls a turn can be limited to.
pub const MAX_CALLS_RANGE: (u32, u32) = (1, 10_000);

/// The longest side of a picture by default, in pixels.
pub const DEFAULT_MAX_PICTURE: u32 = 1024;

/// The smallest and the largest limit on a picture's longest side, in pixels.
pub const MAX_PICTURE_RANGE: (u32, u32) = (16, 4096);

/// Makes a setting with named choices: the enum, the word each choice has in the settings file
/// and in `assistant.toml`, and the label the settings page shows.
macro_rules! choices {
    (
        $(#[$meta:meta])*
        $name:ident {
            $( $(#[$variant_meta:meta])* $variant:ident => $word:literal, $label:literal; )+
        }
    ) => {
        $(#[$meta])*
        ///
        /// [`ALL`](Self::ALL) lists the choices.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $( $(#[$variant_meta])* $variant, )+
        }

        impl $name {
            /// Every choice, in the order the settings page lists them.
            pub const ALL: &'static [$name] = &[$( $name::$variant, )+];

            /// Returns the choice's word in the settings file and in `assistant.toml`.
            ///
            /// # Returns
            ///
            /// The word, in lower case.
            pub fn word(self) -> &'static str {
                match self {
                    $( $name::$variant => $word, )+
                }
            }

            /// Returns the choice's label on the settings page.
            ///
            /// # Returns
            ///
            /// The label.
            pub fn label(self) -> &'static str {
                match self {
                    $( $name::$variant => $label, )+
                }
            }

            /// Finds a choice by its word.
            ///
            /// # Arguments
            ///
            /// * `word` - The word, as [`word`](Self::word) writes it.
            ///
            /// # Returns
            ///
            /// The choice; `None` for any other word.
            pub fn from_word(word: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|choice| choice.word() == word)
            }
        }
    };
}

choices! {
    /// Which of an assistant's changes wait for the person to apply or discard them.
    ReviewChanges {
        /// Every change waits.
        On => "on", "On";
        /// Changes apply as they arrive.
        Off => "off", "Off";
        /// Form and resource changes wait; handler code is written as it arrives.
        FormsOnly => "forms", "Forms only";
        /// Handler code waits; form and resource changes apply as they arrive.
        CodeOnly => "code", "Code only";
    }
}

impl ReviewChanges {
    /// Returns the choice that reviews the given kinds of change.
    ///
    /// # Arguments
    ///
    /// * `forms` - Form and resource changes wait.
    /// * `code` - Handler code waits.
    ///
    /// # Returns
    ///
    /// The choice.
    pub fn of(forms: bool, code: bool) -> Self {
        match (forms, code) {
            (true, true) => Self::On,
            (false, false) => Self::Off,
            (true, false) => Self::FormsOnly,
            (false, true) => Self::CodeOnly,
        }
    }

    /// Returns whether form and resource changes wait for review.
    ///
    /// # Returns
    ///
    /// `true` when they wait.
    pub fn forms(self) -> bool {
        matches!(self, Self::On | Self::FormsOnly)
    }

    /// Returns whether handler code waits for review.
    ///
    /// # Returns
    ///
    /// `true` when it waits.
    pub fn code(self) -> bool {
        matches!(self, Self::On | Self::CodeOnly)
    }
}

choices! {
    /// When deleting a form, a widget tree, or a resource asks the person first.  A later choice
    /// protects less.
    ConfirmDestructive {
        /// Every time.
        Always => "always", "Always";
        /// Only when the change would not wait for review anyway.
        OutsideReview => "outside-review", "Only outside review";
        /// Never.
        Never => "never", "Never";
    }
}

choices! {
    /// What happens to a widget type or property the widget registry does not have.
    Validation {
        /// It is refused.
        Strict => "strict", "Strict";
        /// It is accepted, and the tool's result marks it as unknown.
        Lenient => "lenient", "Lenient";
    }
}

choices! {
    /// How long the Assistant panel's list of turns and calls is kept.
    KeepLog {
        /// The panel lists nothing.
        Off => "off", "Off";
        /// Until Chassis closes.
        Session => "session", "This session";
        /// With the rest of what Chassis remembers about the project.
        Workspace => "workspace", "Saved with the workspace";
    }
}

choices! {
    /// A group of tools the person offers or withholds as one.
    ToolGroup {
        /// Looking at the project.
        Read => "read", "Read";
        /// Adding, changing, and deleting forms and widgets.
        EditForms => "edit-forms", "Edit forms";
        /// Adding, changing, and deleting strings, images, and other resources.
        EditResources => "edit-resources", "Edit resources";
        /// Writing handler code.
        EditCode => "edit-code", "Edit code";
        /// Building the project.
        Build => "build", "Build";
        /// Drawing the form as a picture.
        Picture => "picture", "Picture";
    }
}

/// The [tool groups](ToolGroup) offered to assistants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolGroups([bool; ToolGroup::ALL.len()]);

impl Default for ToolGroups {
    /// Offers every group.
    ///
    /// # Returns
    ///
    /// The groups.
    fn default() -> Self {
        Self([true; ToolGroup::ALL.len()])
    }
}

impl ToolGroups {
    /// Offers some groups only.
    ///
    /// # Arguments
    ///
    /// * `groups` - The groups to offer.
    ///
    /// # Returns
    ///
    /// The groups.
    pub fn of(groups: &[ToolGroup]) -> Self {
        Self(std::array::from_fn(|index| {
            groups.contains(&ToolGroup::ALL[index])
        }))
    }

    /// Returns whether a group is offered.
    ///
    /// # Arguments
    ///
    /// * `group` - The group.
    ///
    /// # Returns
    ///
    /// `true` when its tools may be called.
    pub fn has(self, group: ToolGroup) -> bool {
        self.0[group as usize]
    }

    /// Offers or withholds a group.
    ///
    /// # Arguments
    ///
    /// * `group` - The group.
    /// * `offered` - `true` to offer it.
    pub fn set(&mut self, group: ToolGroup, offered: bool) {
        self.0[group as usize] = offered;
    }

    /// Returns the groups offered both here and by another choice.
    ///
    /// # Arguments
    ///
    /// * `other` - The other choice.
    ///
    /// # Returns
    ///
    /// The groups in both.
    pub fn both(self, other: Self) -> Self {
        Self(std::array::from_fn(|index| self.0[index] && other.0[index]))
    }

    /// Returns the words of the groups offered.
    ///
    /// # Returns
    ///
    /// The words, in the groups' order.
    pub fn words(self) -> Vec<&'static str> {
        ToolGroup::ALL
            .iter()
            .filter(|&&group| self.has(group))
            .map(|group| group.word())
            .collect()
    }
}

/// The person's assistant settings.  They are kept with Chassis's own
/// [settings](crate::settings::Settings), never in a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantSettings {
    /// Chassis listens for MCP clients: **Tools ▸ Assistant ▸ Allow Connections** is checked.
    /// Off by default.
    pub allow_connections: bool,
    /// The address to listen on; [`DEFAULT_ADDRESS`] (this computer only) by default.
    pub address: IpAddr,
    /// The port to listen on; 0, the default, takes a free one.
    pub port: u16,
    /// Requests must carry the token.  On by default.
    pub require_token: bool,
    /// The token requests carry, as `Authorization: Bearer <token>`; made the first time it is
    /// needed and kept, so a client's setup goes on working.
    pub token: Option<String>,
    /// The free port taken last time, tried first next time so the address stays the same;
    /// used only when [`port`](AssistantSettings::port) is 0.
    pub last_port: Option<u16>,
    /// Which of an assistant's changes wait for the person to apply or discard them
    /// ([review mode](super::review)).  All of them by default.
    pub review_changes: ReviewChanges,
    /// When deleting a form, a widget tree, or a resource asks first.  Always, by default.
    pub confirm_destructive: ConfirmDestructive,
    /// The changes of one turn are one undo step.  On by default.
    pub group_turns: bool,
    /// The tools offered.  All of them by default.
    pub tool_groups: ToolGroups,
    /// What happens to an unknown widget type or property.  It is refused by default.
    pub validation: Validation,
    /// Folders the tools can read besides the project's own; none by default.
    pub folders: Vec<PathBuf>,
    /// Commands the `build` tool may run besides the project's build; none by default.
    pub commands: Vec<String>,
    /// The status bar says when an assistant is connected.  On by default.
    pub show_indicator: bool,
    /// How long the list of turns and calls is kept.  For this session by default.
    pub keep_log: KeepLog,
    /// How many calls that can change something a turn may make; [`DEFAULT_MAX_CALLS`] by
    /// default.  Calls that only look are not counted.
    pub max_calls: u32,
    /// The longest side of a picture, in pixels; [`DEFAULT_MAX_PICTURE`] by default.
    pub max_picture: u32,
}

impl Default for AssistantSettings {
    /// Returns the safe defaults: off, on this computer only, with a token, every change
    /// reviewed, every deletion confirmed, and nothing outside the project reachable.
    ///
    /// # Returns
    ///
    /// The defaults.
    fn default() -> Self {
        Self {
            allow_connections: false,
            address: DEFAULT_ADDRESS,
            port: 0,
            require_token: true,
            token: None,
            last_port: None,
            review_changes: ReviewChanges::On,
            confirm_destructive: ConfirmDestructive::Always,
            group_turns: true,
            tool_groups: ToolGroups::default(),
            validation: Validation::Strict,
            folders: Vec::new(),
            commands: Vec::new(),
            show_indicator: true,
            keep_log: KeepLog::Session,
            max_calls: DEFAULT_MAX_CALLS,
            max_picture: DEFAULT_MAX_PICTURE,
        }
    }
}

impl AssistantSettings {
    /// Reads the settings from the `assistant` object of the settings file.
    ///
    /// # Arguments
    ///
    /// * `value` - The `assistant` object; `None` when the file has none.
    ///
    /// # Returns
    ///
    /// The settings.  A field that is missing or of the wrong type gets its default.  An older
    /// file's `review_changes`, `true` or `false`, reads as on or off.
    pub fn from_json(value: Option<&Value>) -> Self {
        let defaults = Self::default();
        let Some(value) = value else {
            return defaults;
        };
        let flag =
            |name: &str, default: bool| value.get(name).and_then(Value::as_bool).unwrap_or(default);
        let word = |name: &str| value.get(name).and_then(Value::as_str);
        let port = |name: &str| {
            value
                .get(name)
                .and_then(Value::as_u64)
                .and_then(|n| u16::try_from(n).ok())
        };
        let number = |name: &str, (min, max): (u32, u32), default: u32| {
            value
                .get(name)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .filter(|n| (min..=max).contains(n))
                .unwrap_or(default)
        };
        let words = |name: &str| -> Option<Vec<&str>> {
            value
                .get(name)?
                .as_array()
                .map(|list| list.iter().filter_map(Value::as_str).collect())
        };
        let review_changes = match value.get("review_changes") {
            Some(Value::Bool(false)) => ReviewChanges::Off,
            Some(Value::String(word)) => {
                ReviewChanges::from_word(word).unwrap_or(defaults.review_changes)
            }
            _ => defaults.review_changes,
        };

        Self {
            allow_connections: flag("allow_connections", defaults.allow_connections),
            address: word("address")
                .and_then(|text| text.parse().ok())
                .unwrap_or(defaults.address),
            port: port("port").unwrap_or(defaults.port),
            require_token: flag("require_token", defaults.require_token),
            token: word("token")
                .filter(|token| !token.is_empty())
                .map(str::to_string),
            last_port: port("last_port").filter(|&port| port != 0),
            review_changes,
            confirm_destructive: word("confirm_destructive")
                .and_then(ConfirmDestructive::from_word)
                .unwrap_or(defaults.confirm_destructive),
            group_turns: flag("group_turns", defaults.group_turns),
            tool_groups: words("tools").map_or(defaults.tool_groups, |words| {
                let groups: Vec<ToolGroup> =
                    words.into_iter().filter_map(ToolGroup::from_word).collect();

                ToolGroups::of(&groups)
            }),
            validation: word("validation")
                .and_then(Validation::from_word)
                .unwrap_or(defaults.validation),
            folders: words("folders")
                .unwrap_or_default()
                .into_iter()
                .map(PathBuf::from)
                .filter(|folder| folder.is_absolute())
                .collect(),
            commands: words("commands")
                .unwrap_or_default()
                .into_iter()
                .filter(|command| !command.trim().is_empty())
                .map(str::to_string)
                .collect(),
            show_indicator: flag("show_indicator", defaults.show_indicator),
            keep_log: word("keep_log")
                .and_then(KeepLog::from_word)
                .unwrap_or(defaults.keep_log),
            max_calls: number("max_calls", MAX_CALLS_RANGE, defaults.max_calls),
            max_picture: number("max_picture", MAX_PICTURE_RANGE, defaults.max_picture),
        }
    }

    /// Writes the settings as the `assistant` object of the settings file.
    ///
    /// # Returns
    ///
    /// The JSON object.
    pub fn to_json(&self) -> Value {
        let folders: Vec<_> = self.folders.iter().map(|f| f.to_string_lossy()).collect();
        let mut value = json!({
            "allow_connections": self.allow_connections,
            "address": self.address.to_string(),
            "port": self.port,
            "require_token": self.require_token,
            "review_changes": self.review_changes.word(),
            "confirm_destructive": self.confirm_destructive.word(),
            "group_turns": self.group_turns,
            "tools": self.tool_groups.words(),
            "validation": self.validation.word(),
            "folders": folders,
            "commands": self.commands,
            "show_indicator": self.show_indicator,
            "keep_log": self.keep_log.word(),
            "max_calls": self.max_calls,
            "max_picture": self.max_picture,
        });

        if let Some(token) = &self.token {
            value["token"] = json!(token);
        }

        if let Some(port) = self.last_port {
            value["last_port"] = json!(port);
        }

        value
    }

    /// Returns the defaults, as **Restore Defaults** sets them.  The token and the port taken
    /// last are kept: they are not choices, and a client's setup goes on working.
    ///
    /// # Returns
    ///
    /// The settings.
    pub fn restored(&self) -> Self {
        Self {
            token: self.token.clone(),
            last_port: self.last_port,
            ..Self::default()
        }
    }
}

/// A setting that protects the person or the project, and can be lowered.  The settings page
/// marks one that is lower than its default, and asks before lowering it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// Changes wait for review.
    Review,
    /// Deleting asks first.
    Confirm,
    /// The tools reach the project's folder only.
    Folders,
    /// The `build` tool runs the project's build only.
    Commands,
    /// Only this computer can connect.
    Address,
    /// Requests carry the token.
    Token,
    /// The status bar says when an assistant is connected.
    Indicator,
}

/// What the alert says before a [`Protection`] is lowered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Question {
    /// The title, such as `Turn off review?`.
    pub title: &'static str,
    /// What becomes possible.
    pub message: &'static str,
    /// The button that lowers it; the other one is **Cancel**.
    pub button: &'static str,
}

impl Protection {
    /// Every protection, in the order the settings page lists them.
    pub const ALL: [Protection; 7] = [
        Protection::Review,
        Protection::Confirm,
        Protection::Folders,
        Protection::Commands,
        Protection::Address,
        Protection::Token,
        Protection::Indicator,
    ];

    /// Returns whether one choice of settings protects less than another here.
    ///
    /// # Arguments
    ///
    /// * `before` - The settings to compare with.
    /// * `after` - The settings chosen.
    ///
    /// # Returns
    ///
    /// `true` when `after` allows something `before` does not.
    pub fn lowered(self, before: &AssistantSettings, after: &AssistantSettings) -> bool {
        match self {
            Protection::Review => {
                let (old, new) = (before.review_changes, after.review_changes);

                (old.forms() && !new.forms()) || (old.code() && !new.code())
            }
            Protection::Confirm => {
                after.confirm_destructive as u8 > before.confirm_destructive as u8
            }
            Protection::Folders => after.folders.iter().any(|f| !before.folders.contains(f)),
            Protection::Commands => after.commands.iter().any(|c| !before.commands.contains(c)),
            Protection::Address => !after.address.is_loopback() && after.address != before.address,
            Protection::Token => before.require_token && !after.require_token,
            Protection::Indicator => before.show_indicator && !after.show_indicator,
        }
    }

    /// Returns what the alert says before settings that lower this protection are chosen.
    ///
    /// # Arguments
    ///
    /// * `after` - The settings about to be chosen.
    ///
    /// # Returns
    ///
    /// The title, what becomes possible, and the button's label.
    pub fn question(self, after: &AssistantSettings) -> Question {
        let (title, message, button) = match self {
            Protection::Review => match after.review_changes {
                ReviewChanges::FormsOnly => (
                    "Review forms only?",
                    "The assistant's handler code will be written as it arrives. You can still undo it in the Code tab.",
                    "Forms Only",
                ),
                ReviewChanges::CodeOnly => (
                    "Review code only?",
                    "The assistant's changes will be applied to your forms as they arrive. You can still undo each turn.",
                    "Code Only",
                ),
                _ => (
                    "Turn off review?",
                    "The assistant's changes will be applied to your forms and code as they arrive. You can still undo each turn.",
                    "Turn Off",
                ),
            },
            Protection::Confirm => match after.confirm_destructive {
                ConfirmDestructive::Never => (
                    "Never confirm deletions?",
                    "The assistant can delete forms, widgets with others inside, and resources without asking you.",
                    "Never Ask",
                ),
                _ => (
                    "Confirm only outside review?",
                    "A deletion that waits for review won't ask you first. You will see it in the review list.",
                    "Allow",
                ),
            },
            Protection::Folders => (
                "Let the tools reach more folders?",
                "The assistant can read every file in the folders you listed, and send what it reads to its model.",
                "Allow",
            ),
            Protection::Commands => (
                "Let the build tool run more commands?",
                "The assistant can run the commands you listed, as you, whenever it wants, without asking.",
                "Allow",
            ),
            Protection::Address => (
                "Listen beyond this computer?",
                "Other computers on the network can connect and change your project if they have the token.",
                "Listen",
            ),
            Protection::Token => (
                "Stop requiring the token?",
                "Any program that can reach the address can read and change your project without a token.",
                "Turn Off",
            ),
            Protection::Indicator => (
                "Hide the connected indicator?",
                "The status bar won't say when an assistant is connected to your project.",
                "Hide",
            ),
        };

        Question {
            title,
            message,
            button,
        }
    }
}

/// What the alert says each time connections are switched on beyond this computer without a
/// token.
pub const EXPOSED: Question = Question {
    title: "Listen without a token?",
    message: "Anyone on the network can connect, without a token, and read and change your project.",
    button: "Listen",
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings with every field changed from its default.
    fn changed() -> AssistantSettings {
        let folder = std::env::temp_dir();

        AssistantSettings {
            allow_connections: true,
            address: "::1".parse().unwrap(),
            port: 47821,
            require_token: false,
            token: Some("abc123".into()),
            last_port: Some(50000),
            review_changes: ReviewChanges::CodeOnly,
            confirm_destructive: ConfirmDestructive::OutsideReview,
            group_turns: false,
            tool_groups: ToolGroups::of(&[ToolGroup::Read, ToolGroup::Picture]),
            validation: Validation::Lenient,
            folders: vec![folder],
            commands: vec!["cargo test".into()],
            show_indicator: false,
            keep_log: KeepLog::Workspace,
            max_calls: 50,
            max_picture: 512,
        }
    }

    #[test]
    fn the_defaults_are_the_safe_values() {
        let settings = AssistantSettings::default();

        assert!(!settings.allow_connections);
        assert_eq!(settings.address, IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)));
        assert_eq!(settings.port, 0);
        assert!(settings.require_token);
        assert_eq!(settings.review_changes, ReviewChanges::On);
        assert_eq!(settings.confirm_destructive, ConfirmDestructive::Always);
        assert!(settings.group_turns);
        assert!(
            ToolGroup::ALL
                .iter()
                .all(|&group| settings.tool_groups.has(group))
        );
        assert_eq!(settings.validation, Validation::Strict);
        assert!(settings.folders.is_empty() && settings.commands.is_empty());
        assert!(settings.show_indicator);
        assert_eq!(settings.keep_log, KeepLog::Session);
        assert_eq!((settings.max_calls, settings.max_picture), (200, 1024));
        assert_eq!(AssistantSettings::from_json(None), settings);
        assert_eq!(AssistantSettings::from_json(Some(&json!({}))), settings);
    }

    #[test]
    fn settings_survive_a_round_trip() {
        let settings = changed();

        assert_eq!(
            AssistantSettings::from_json(Some(&settings.to_json())),
            settings
        );
    }

    #[test]
    fn an_older_files_review_flag_still_reads() {
        let read = |value: Value| {
            AssistantSettings::from_json(Some(&json!({ "review_changes": value }))).review_changes
        };

        assert_eq!(read(json!(true)), ReviewChanges::On);
        assert_eq!(read(json!(false)), ReviewChanges::Off);
        assert_eq!(read(json!("forms")), ReviewChanges::FormsOnly);
    }

    #[test]
    fn wrong_fields_get_their_defaults() {
        let settings = AssistantSettings::from_json(Some(&json!({
            "allow_connections": "yes",
            "address": "not an address",
            "port": 70000,
            "require_token": 1,
            "token": "",
            "last_port": 0,
            "review_changes": "no",
            "confirm_destructive": false,
            "group_turns": "on",
            "tools": "read",
            "validation": "loose",
            "folders": ["relative/folder", 7],
            "commands": ["  "],
            "show_indicator": 0,
            "keep_log": true,
            "max_calls": 0,
            "max_picture": 100_000,
        })));

        assert_eq!(settings, AssistantSettings::default());
    }

    #[test]
    fn restoring_keeps_only_the_token_and_the_port() {
        let restored = changed().restored();

        assert_eq!(
            restored,
            AssistantSettings {
                token: Some("abc123".into()),
                last_port: Some(50000),
                ..AssistantSettings::default()
            }
        );
    }

    #[test]
    fn lowering_is_told_from_raising() {
        let safe = AssistantSettings::default();
        let low = AssistantSettings {
            address: "0.0.0.0".parse().unwrap(),
            ..changed()
        };

        for protection in Protection::ALL {
            assert!(protection.lowered(&safe, &low), "{protection:?}");
            assert!(!protection.lowered(&low, &safe), "{protection:?}");
            assert!(!protection.lowered(&low, &low), "{protection:?}");

            let question = protection.question(&low);

            assert!(question.title.ends_with('?'), "{protection:?}");
            assert!(!question.message.is_empty(), "{protection:?}");
        }
    }

    #[test]
    fn from_forms_only_to_code_only_lowers_review() {
        let of = |review_changes| AssistantSettings {
            review_changes,
            ..AssistantSettings::default()
        };

        assert!(
            Protection::Review.lowered(&of(ReviewChanges::FormsOnly), &of(ReviewChanges::CodeOnly))
        );
        assert!(!Protection::Review.lowered(&of(ReviewChanges::FormsOnly), &of(ReviewChanges::On)));
    }
}
