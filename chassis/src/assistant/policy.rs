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

//! # The assistant policy
//!
//! One [`AssistantPolicy`] decides what an assistant may do.  The server, the tools, the
//! activity log, and review mode ask it ([`of`]); none of them checks a rule on its own.  It is
//! the person's [settings](super::settings), tightened by the open project's
//! [rules](ProjectRules).
//!
//! A project can carry its rules in [`RULES_FILE`], at its top.  They only ever tighten: a rule
//! that would allow more than the person's settings has no effect, so opening someone else's
//! project can't switch a check off.  A file Chassis can't read counts as the safe defaults,
//! and the status bar says what is wrong with it.
//!
//! ```toml
//! # assistant.toml: every line is optional.
//! allow_connections = false          # no connections while this project is open
//! review_changes = "on"              # "on", "forms", or "code" must wait for review
//! confirm_destructive = "always"     # or "outside-review"
//! tools = ["read", "picture"]        # only these groups
//! validation = "strict"
//! folders = []                       # only these of the person's extra folders
//! commands = []                      # only these of the person's extra commands
//! local_only = true                  # listen on this computer only
//! require_token = true
//! show_indicator = true
//! max_calls = 100
//! max_picture = 512
//! ```
//!
//! ```mermaid
//! flowchart LR
//!     user[The person's settings] --> policy[AssistantPolicy]
//!     project[The project's assistant.toml] -->|only tightens| policy
//!     policy --> server[Server: address, token, tools listed]
//!     policy --> tools[Tools: groups, folders, commands, validation, limits]
//!     policy --> review[Review, confirmations, undo steps]
//!     policy --> panel[Panel: indicator, log, the policy in one line]
//! ```

use std::net::IpAddr;
use std::path::{Component, Path, PathBuf};

use toml_edit::{DocumentMut, Item};

use super::safety;
use super::settings::{
    AssistantSettings, ConfirmDestructive, DEFAULT_ADDRESS, KeepLog, MAX_CALLS_RANGE,
    MAX_PICTURE_RANGE, ReviewChanges, ToolGroup, ToolGroups, Validation,
};
use super::{tools_code, tools_read, tools_view, tools_write};
use crate::app::{ChassisState, Command};
use crate::commands::catalog::{
    ADD_RESOURCE, ADD_WIDGET, CREATE_FORM, DELETE_WIDGET, MOVE_WIDGET, OPEN_FORM, RENAME_WIDGET,
    SET_LAYOUT, SET_PROPERTY, SET_STRING, name_of,
};
use crate::project::resources::ResourceKind;
use crate::project::storage::ProjectStorage;

/// The project's own rules for assistants, at the top of its folder.
pub const RULES_FILE: &str = "assistant.toml";

/// What an open project's [`RULES_FILE`] asks for.  A rule it leaves out is `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectRules {
    /// Connections are off while the project is open.
    no_connections: bool,
    /// The changes that must wait for review.
    review_changes: Option<ReviewChanges>,
    /// The least confirmation.
    confirm_destructive: Option<ConfirmDestructive>,
    /// The only groups offered.
    tools: Option<ToolGroups>,
    /// Unknown types and properties are refused.
    strict: bool,
    /// The only extra folders reached.
    folders: Option<Vec<PathBuf>>,
    /// The only extra commands run.
    commands: Option<Vec<String>>,
    /// Only this computer can connect.
    local_only: bool,
    /// Requests must carry the token.
    require_token: bool,
    /// The indicator must show.
    show_indicator: bool,
    /// The most calls that can change something a turn makes.
    max_calls: Option<u32>,
    /// The longest side of a picture, in pixels.
    max_picture: Option<u32>,
}

impl ProjectRules {
    /// Returns the rules a file that can't be read counts as: the safe defaults of every
    /// setting that protects something.
    ///
    /// # Returns
    ///
    /// The rules.
    pub fn safest() -> Self {
        let safe = AssistantSettings::default();

        Self {
            no_connections: false,
            review_changes: Some(safe.review_changes),
            confirm_destructive: Some(safe.confirm_destructive),
            tools: None,
            strict: true,
            folders: Some(Vec::new()),
            commands: Some(Vec::new()),
            local_only: true,
            require_token: true,
            show_indicator: true,
            max_calls: Some(safe.max_calls),
            max_picture: Some(safe.max_picture),
        }
    }

    /// Returns whether the project keeps assistants out while it is open, however they connect.
    /// The person's own setting is only about the server, so this asks the project's rule alone.
    ///
    /// # Returns
    ///
    /// `true` for `allow_connections = false`.
    pub(crate) fn forbids_connections(&self) -> bool {
        self.no_connections
    }

    /// Reads a project's rules.
    ///
    /// # Arguments
    ///
    /// * `storage` - The project's files.
    ///
    /// # Returns
    ///
    /// The rules, none when the project has no [`RULES_FILE`]; and, when the file is there but
    /// can't be read, [`safest`](ProjectRules::safest) with a message saying what is wrong.
    pub fn load(storage: &dyn ProjectStorage) -> (Self, Option<String>) {
        let read = match storage.read_to_string(Path::new(RULES_FILE)) {
            Ok(text) => Self::parse(&text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return (Self::default(), None);
            }
            Err(error) => Err(error.to_string()),
        };

        match read {
            Ok(rules) => (rules, None),
            Err(reason) => (
                Self::safest(),
                Some(format!(
                    "{RULES_FILE} can't be used, so the safe assistant defaults apply: {reason}"
                )),
            ),
        }
    }

    /// Parses the text of a [`RULES_FILE`].
    ///
    /// # Arguments
    ///
    /// * `text` - The file's text.
    ///
    /// # Returns
    ///
    /// The rules.
    ///
    /// # Errors
    ///
    /// What is wrong: text that is not TOML, a rule that does not exist, or a value it doesn't
    /// take.  A misspelled rule must not pass for one that is obeyed.
    pub fn parse(text: &str) -> Result<Self, String> {
        let doc: DocumentMut = text
            .parse()
            .map_err(|error: toml_edit::TomlError| error.message().to_string())?;
        let mut rules = Self::default();

        for (key, item) in doc.iter() {
            let wrong = || format!("`{key}` can't be `{}`", item.to_string().trim());
            let flag = || item.as_bool().ok_or_else(wrong);
            let word = || item.as_str().ok_or_else(wrong);
            let number = |(min, max): (u32, u32)| {
                item.as_integer()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(wrong)
            };

            match key {
                "allow_connections" => rules.no_connections = !flag()?,
                "review_changes" => {
                    rules.review_changes =
                        Some(ReviewChanges::from_word(word()?).ok_or_else(wrong)?);
                }
                "confirm_destructive" => {
                    rules.confirm_destructive =
                        Some(ConfirmDestructive::from_word(word()?).ok_or_else(wrong)?);
                }
                "tools" => {
                    let groups: Option<Vec<ToolGroup>> = strings(item)
                        .ok_or_else(wrong)?
                        .iter()
                        .map(|word| ToolGroup::from_word(word))
                        .collect();

                    rules.tools = Some(ToolGroups::of(&groups.ok_or_else(wrong)?));
                }
                "validation" => {
                    rules.strict =
                        Validation::from_word(word()?).ok_or_else(wrong)? == Validation::Strict;
                }
                "folders" => {
                    let folders = strings(item).ok_or_else(wrong)?;

                    rules.folders = Some(folders.into_iter().map(PathBuf::from).collect());
                }
                "commands" => rules.commands = Some(strings(item).ok_or_else(wrong)?),
                "local_only" => rules.local_only = flag()?,
                "require_token" => rules.require_token = flag()?,
                "show_indicator" => rules.show_indicator = flag()?,
                "max_calls" => rules.max_calls = Some(number(MAX_CALLS_RANGE)?),
                "max_picture" => rules.max_picture = Some(number(MAX_PICTURE_RANGE)?),
                _ => return Err(format!("`{key}` is not a rule")),
            }
        }

        Ok(rules)
    }
}

/// Reads a TOML array of strings.
///
/// # Arguments
///
/// * `item` - The TOML value.
///
/// # Returns
///
/// The strings; `None` for anything else.
fn strings(item: &Item) -> Option<Vec<String>> {
    item.as_array()?
        .iter()
        .map(|value| value.as_str().map(str::to_string))
        .collect()
}

/// Which [tool groups](ToolGroup) a tool belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// Every one of these groups must be offered.
    All(&'static [ToolGroup]),
    /// One of these groups is enough.
    Any(&'static [ToolGroup]),
}

/// The groups that change the project.
const EDITS: &[ToolGroup] = &[
    ToolGroup::EditForms,
    ToolGroup::EditResources,
    ToolGroup::EditCode,
];

/// Looking only.
const READ: Needs = Needs::All(&[ToolGroup::Read]);

/// Forms and widgets.
const FORMS: Needs = Needs::All(&[ToolGroup::EditForms]);

/// Strings, images, and other resources.
const RESOURCES: Needs = Needs::All(&[ToolGroup::EditResources]);

/// Handler code.
const CODE: Needs = Needs::All(&[ToolGroup::EditCode]);

/// Builds.
const BUILD: Needs = Needs::All(&[ToolGroup::Build]);

/// Returns the groups a menu command belongs to, as a tool.
///
/// # Arguments
///
/// * `command` - The command.
///
/// # Returns
///
/// What must be offered for an assistant to run it.
fn command_needs(command: Command) -> Needs {
    match command {
        // These are never an assistant's to run: `safety::refusal` says why.
        Command::New | Command::NewFromTemplate | Command::Open | Command::Quit => READ,
        Command::Copy
        | Command::SelectAll
        | Command::FindInProject
        | Command::CheckAccessibility
        | Command::ToggleInspector
        | Command::ToggleOutput
        | Command::SwitchTab
        | Command::ToggleGrid
        | Command::LargerGrid
        | Command::SmallerGrid
        | Command::Preview
        | Command::CopyIdConstant
        | Command::About => READ,
        // Saving keeps whatever kind of edit was made.
        Command::Save => Needs::Any(EDITS),
        #[cfg(feature = "web")]
        Command::DownloadProject => Needs::Any(EDITS),
        // The step undone may be of any kind.
        Command::Undo | Command::Redo => Needs::All(EDITS),
        Command::Cut
        | Command::Paste
        | Command::Delete
        | Command::Duplicate
        | Command::NewFormFromStruct
        | Command::ImportForm
        | Command::SuggestLayout
        | Command::BringToFront
        | Command::SendToBack
        | Command::TabOrder
        | Command::LayoutNone
        | Command::LayoutColumn
        | Command::LayoutRow
        | Command::LayoutForm
        | Command::AlignLeft
        | Command::AlignRight
        | Command::AlignTop
        | Command::AlignBottom
        | Command::AlignCenters
        | Command::AlignMiddles
        | Command::SameWidth
        | Command::SameHeight
        | Command::DistributeHorizontally
        | Command::DistributeVertically
        | Command::AddForm
        | Command::AddDerivedForm => FORMS,
        Command::AddMenu
        | Command::AddString
        | Command::AddImage
        | Command::AddIcon
        | Command::AddFile
        | Command::RenameResource
        | Command::DuplicateResource
        | Command::DeleteResource => RESOURCES,
        Command::OrphanedHandlers | Command::Recipes => CODE,
        Command::GenerateCode
        | Command::CheckProject
        | Command::Run
        | Command::Stop
        | Command::PickWidget
        | Command::Performance
        | Command::BackendSdl2
        | Command::BackendSdl3
        | Command::DebugSettings
        | Command::OpenInIde
        | Command::DebugInIde
        | Command::ProjectSettings
        | Command::PackageFlatpak
        | Command::FlatpakPermissions => BUILD,
    }
}

/// Returns the groups a tool belongs to.
///
/// # Arguments
///
/// * `tool` - The tool's name, such as `add_widget` or `edit.undo`.
///
/// # Returns
///
/// What must be offered for it to be listed and called; `None` for a name no tool has.
pub fn needs(tool: &str) -> Option<Needs> {
    if tools_view::is_view_tool(tool) {
        return Some(Needs::All(&[ToolGroup::Picture]));
    }

    match tool {
        tools_code::BUILD => return Some(BUILD),
        tools_code::SET_HANDLER => return Some(CODE),
        "add_resource" | "set_string" | ADD_RESOURCE | SET_STRING => return Some(RESOURCES),
        OPEN_FORM => return Some(READ),
        CREATE_FORM | ADD_WIDGET | SET_PROPERTY | MOVE_WIDGET | DELETE_WIDGET | SET_LAYOUT
        | RENAME_WIDGET => return Some(FORMS),
        _ => {}
    }

    if tool.starts_with("resources/")
        || tools_read::tools().iter().any(|t| t.name == tool)
        || tools_code::tools().iter().any(|t| t.name == tool)
    {
        return Some(READ);
    }

    if tools_write::is_write_tool(tool) {
        return Some(FORMS);
    }

    Command::ALL
        .iter()
        .find(|&&command| name_of(command) == tool)
        .map(|&command| command_needs(command))
}

/// What an assistant may do now.  See the [module documentation](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantPolicy {
    /// Clients may connect.
    pub allow_connections: bool,
    /// The address to listen on.
    pub address: IpAddr,
    /// The port to listen on; 0 takes a free one.
    pub port: u16,
    /// Requests must carry the token.
    pub require_token: bool,
    /// Which changes wait for review.
    pub review_changes: ReviewChanges,
    /// When deleting asks first.
    pub confirm_destructive: ConfirmDestructive,
    /// A turn's changes are one undo step.
    pub group_turns: bool,
    /// The tools offered.
    pub tool_groups: ToolGroups,
    /// What happens to unknown widget types and properties.
    pub validation: Validation,
    /// The folders the tools can read besides the project's own.
    pub folders: Vec<PathBuf>,
    /// The commands the `build` tool may run besides the project's build.
    pub commands: Vec<String>,
    /// The status bar says when an assistant is connected.
    pub show_indicator: bool,
    /// How long the list of turns and calls is kept.
    pub keep_log: KeepLog,
    /// How many calls that can change something a turn may make.
    pub max_calls: u32,
    /// The longest side of a picture, in pixels.
    pub max_picture: u32,
    /// The project's rules changed something.
    pub tightened: bool,
}

/// Returns the policy now: the person's settings, tightened by the open project's rules.
///
/// # Arguments
///
/// * `state` - The application state.
///
/// # Returns
///
/// The policy.
pub fn of(state: &ChassisState) -> AssistantPolicy {
    AssistantPolicy::new(&state.settings.assistant, &state.assistant.rules)
}

impl AssistantPolicy {
    /// Combines the person's settings with a project's rules.
    ///
    /// # Arguments
    ///
    /// * `settings` - The person's settings.
    /// * `rules` - The project's rules; they tighten, and never loosen.
    ///
    /// # Returns
    ///
    /// The policy.
    pub fn new(settings: &AssistantSettings, rules: &ProjectRules) -> Self {
        let mut policy = Self {
            allow_connections: settings.allow_connections,
            address: settings.address,
            port: settings.port,
            require_token: settings.require_token,
            review_changes: settings.review_changes,
            confirm_destructive: settings.confirm_destructive,
            group_turns: settings.group_turns,
            tool_groups: settings.tool_groups,
            validation: settings.validation,
            folders: settings.folders.clone(),
            commands: settings.commands.clone(),
            show_indicator: settings.show_indicator,
            keep_log: settings.keep_log,
            max_calls: settings.max_calls,
            max_picture: settings.max_picture,
            tightened: false,
        };
        let own = policy.clone();

        policy.allow_connections &= !rules.no_connections;
        policy.require_token |= rules.require_token;
        policy.show_indicator |= rules.show_indicator;

        if rules.local_only && !policy.is_local() {
            policy.address = DEFAULT_ADDRESS;
        }

        if let Some(review) = rules.review_changes {
            policy.review_changes = ReviewChanges::of(
                policy.review_changes.forms() || review.forms(),
                policy.review_changes.code() || review.code(),
            );
        }

        if let Some(confirm) = rules.confirm_destructive
            && (confirm as u8) < policy.confirm_destructive as u8
        {
            policy.confirm_destructive = confirm;
        }

        if let Some(tools) = rules.tools {
            policy.tool_groups = policy.tool_groups.both(tools);
        }

        if rules.strict {
            policy.validation = Validation::Strict;
        }

        if let Some(folders) = &rules.folders {
            policy.folders.retain(|folder| folders.contains(folder));
        }

        if let Some(commands) = &rules.commands {
            policy.commands.retain(|command| commands.contains(command));
        }

        policy.max_calls = policy.max_calls.min(rules.max_calls.unwrap_or(u32::MAX));
        policy.max_picture = policy
            .max_picture
            .min(rules.max_picture.unwrap_or(u32::MAX));
        policy.tightened = policy != own;
        policy
    }

    /// Returns whether only this computer can connect.
    ///
    /// # Returns
    ///
    /// `true` for a loopback address.
    pub fn is_local(&self) -> bool {
        self.address.is_loopback()
    }

    /// Returns whether listening would let anyone on the network in: beyond this computer and
    /// without a token.  Switching connections on asks each time then.
    ///
    /// # Returns
    ///
    /// `true` when it would.
    pub fn is_exposed(&self) -> bool {
        !self.is_local() && !self.require_token
    }

    /// Returns whether a tool's groups are offered, so it is listed and may be called.
    ///
    /// # Arguments
    ///
    /// * `tool` - The tool's name.
    ///
    /// # Returns
    ///
    /// `true` when it is offered, and for a name no tool has: running it says so.
    pub fn offers(&self, tool: &str) -> bool {
        match needs(tool) {
            Some(Needs::All(groups)) => groups.iter().all(|&g| self.tool_groups.has(g)),
            Some(Needs::Any(groups)) => groups.iter().any(|&g| self.tool_groups.has(g)),
            None => true,
        }
    }

    /// Returns why a call is refused before it runs: its group is not offered, or it is one no
    /// setting allows ([`safety::refusal`]).
    ///
    /// # Arguments
    ///
    /// * `tool` - The tool's name.
    /// * `review_pending` - Changes are waiting for review.
    /// * `selected` - The kind of the resource selected in the project drawer, which the
    ///   `project` commands work on; `None` for none.
    ///
    /// # Returns
    ///
    /// The reason the assistant is told; `None` when the call may run.
    pub fn refusal(
        &self,
        tool: &str,
        review_pending: bool,
        selected: Option<ResourceKind>,
    ) -> Option<String> {
        let on_a_form = selected == Some(ResourceKind::Forms)
            && [
                Command::RenameResource,
                Command::DuplicateResource,
                Command::DeleteResource,
            ]
            .iter()
            .any(|&command| name_of(command) == tool);

        if !self.offers(tool) || (on_a_form && !self.tool_groups.has(ToolGroup::EditForms)) {
            return Some(format!(
                "`{tool}` is turned off: the person offers assistants only these groups of \
                 tools: {}",
                match self.tool_groups.words().as_slice() {
                    [] => "none".to_string(),
                    words => words.join(", "),
                }
            ));
        }

        safety::refusal(tool, review_pending)
    }

    /// Returns whether a tool's changes wait for review.
    ///
    /// # Arguments
    ///
    /// * `tool` - The tool's name.
    ///
    /// # Returns
    ///
    /// `true` when they wait.
    pub fn reviews(&self, tool: &str) -> bool {
        if tool == tools_code::SET_HANDLER {
            self.review_changes.code()
        } else {
            self.review_changes.forms()
        }
    }

    /// Returns whether a call that deletes something asks the person first.
    ///
    /// # Arguments
    ///
    /// * `held` - The deletion would wait for review.
    ///
    /// # Returns
    ///
    /// `true` when it asks.
    pub fn confirms(&self, held: bool) -> bool {
        match self.confirm_destructive {
            ConfirmDestructive::Always => true,
            ConfirmDestructive::OutsideReview => !held,
            ConfirmDestructive::Never => false,
        }
    }

    /// Checks the longest side a picture was asked for at.
    ///
    /// # Arguments
    ///
    /// * `asked` - The side in pixels; `None` for the limit.
    ///
    /// # Returns
    ///
    /// The longest side to draw.
    ///
    /// # Errors
    ///
    /// A message when it is outside what is allowed.
    pub fn picture_side(&self, asked: Option<u32>) -> Result<u32, String> {
        let (min, max) = (MAX_PICTURE_RANGE.0, self.max_picture);

        match asked {
            None => Ok(max),
            Some(side) if (min..=max).contains(&side) => Ok(side),
            Some(side) => Err(format!(
                "max_size {side} is out of range: use {min} to {max}"
            )),
        }
    }

    /// Checks a command the `build` tool was asked to run instead of the project's build.
    ///
    /// # Arguments
    ///
    /// * `command` - The command, such as `cargo test`.
    ///
    /// # Returns
    ///
    /// `Ok(())` when the person listed exactly this command.
    ///
    /// # Errors
    ///
    /// A message naming the commands that are listed.
    pub fn check_command(&self, command: &str) -> Result<(), String> {
        if self.commands.iter().any(|listed| listed == command) {
            return Ok(());
        }

        Err(format!(
            "`{command}` is not a command the person lets assistants run; {}",
            if self.commands.is_empty() {
                "only the project's build is: leave `command` out".to_string()
            } else {
                format!("these are: {}", self.commands.join("; "))
            }
        ))
    }

    /// Finds the folder a file the tools were asked for is in: the project's, or one the person
    /// listed.
    ///
    /// # Arguments
    ///
    /// * `project` - The project's folder.
    /// * `path` - The file, relative to the project's folder, or absolute.
    ///
    /// # Returns
    ///
    /// The folder, and the file relative to it.
    ///
    /// # Errors
    ///
    /// A message when it is in none of them.
    pub fn folder_of(&self, project: &Path, path: &Path) -> Result<(PathBuf, PathBuf), String> {
        let climbs = path.components().any(|part| part == Component::ParentDir);
        let found = if climbs {
            None
        } else if path.is_relative() {
            Some((project.to_path_buf(), path.to_path_buf()))
        } else {
            std::iter::once(project)
                .chain(self.folders.iter().map(PathBuf::as_path))
                .find_map(|folder| {
                    let rel = path.strip_prefix(folder).ok()?;

                    Some((folder.to_path_buf(), rel.to_path_buf()))
                })
        };

        found.ok_or_else(|| outside(path))
    }

    /// Says what the policy is in one line, for the Assistant panel and the Connect dialog.
    ///
    /// # Returns
    ///
    /// The line, such as `Review on · Confirms deletes · This computer · Token`.
    pub fn summary(&self) -> String {
        let mut parts = vec![
            match self.review_changes {
                ReviewChanges::On => "Review on",
                ReviewChanges::Off => "Review off",
                ReviewChanges::FormsOnly => "Reviews forms",
                ReviewChanges::CodeOnly => "Reviews code",
            },
            match self.confirm_destructive {
                ConfirmDestructive::Always => "Confirms deletes",
                ConfirmDestructive::OutsideReview => "Confirms some deletes",
                ConfirmDestructive::Never => "No confirming",
            },
            if self.is_local() {
                "This computer"
            } else {
                "Network"
            },
            if self.require_token {
                "Token"
            } else {
                "No token"
            },
        ];

        if self.tool_groups != ToolGroups::default() {
            parts.push("Some tools off");
        }

        if !self.folders.is_empty() || !self.commands.is_empty() {
            parts.push("Extra access");
        }

        if self.tightened {
            parts.push("Project rules");
        }

        parts.join(" · ")
    }
}

/// Says a file is out of reach.
///
/// # Arguments
///
/// * `path` - The file.
///
/// # Returns
///
/// The message.
pub(crate) fn outside(path: &Path) -> String {
    format!(
        "`{}` is outside the folders the person lets assistants read",
        path.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::catalog::Catalog;
    use crate::project::storage::MemoryStorage;

    /// Settings with every protection lowered.
    fn loose() -> AssistantSettings {
        AssistantSettings {
            allow_connections: true,
            address: "0.0.0.0".parse().unwrap(),
            require_token: false,
            review_changes: ReviewChanges::Off,
            confirm_destructive: ConfirmDestructive::Never,
            validation: Validation::Lenient,
            folders: vec!["/shared".into(), "/notes".into()],
            commands: vec!["cargo test".into(), "make".into()],
            show_indicator: false,
            max_calls: 5000,
            max_picture: 4096,
            ..AssistantSettings::default()
        }
    }

    #[test]
    fn without_rules_the_policy_is_the_settings() {
        let policy = AssistantPolicy::new(&loose(), &ProjectRules::default());

        assert_eq!(policy.review_changes, ReviewChanges::Off);
        assert_eq!(policy.folders.len(), 2);
        assert!(policy.is_exposed());
        assert!(!policy.tightened);
    }

    #[test]
    fn project_rules_tighten_every_setting() {
        let rules = ProjectRules::parse(
            r#"
            allow_connections = false
            review_changes = "code"
            confirm_destructive = "outside-review"
            tools = ["read", "picture"]
            validation = "strict"
            folders = ["/notes", "/etc"]
            commands = ["make", "rm"]
            local_only = true
            require_token = true
            show_indicator = true
            max_calls = 10
            max_picture = 64
            "#,
        )
        .unwrap();
        let policy = AssistantPolicy::new(&loose(), &rules);

        assert!(!policy.allow_connections);
        assert_eq!(policy.review_changes, ReviewChanges::CodeOnly);
        assert_eq!(
            policy.confirm_destructive,
            ConfirmDestructive::OutsideReview
        );
        assert_eq!(policy.tool_groups.words(), ["read", "picture"]);
        assert_eq!(policy.validation, Validation::Strict);
        assert_eq!(policy.folders, [PathBuf::from("/notes")]);
        assert_eq!(policy.commands, ["make"]);
        assert!(policy.is_local() && policy.require_token && policy.show_indicator);
        assert_eq!((policy.max_calls, policy.max_picture), (10, 64));
        assert!(policy.tightened);
        assert!(policy.summary().ends_with("Project rules"));
    }

    #[test]
    fn project_rules_never_loosen() {
        let safe = AssistantSettings {
            tool_groups: ToolGroups::of(&[ToolGroup::Read]),
            ..AssistantSettings::default()
        };
        let rules = ProjectRules::parse(
            r#"
            allow_connections = true
            review_changes = "off"
            confirm_destructive = "never"
            tools = ["read", "edit-forms", "build"]
            validation = "lenient"
            folders = ["/etc"]
            commands = ["rm"]
            local_only = false
            require_token = false
            show_indicator = false
            max_calls = 9999
            max_picture = 4096
            "#,
        )
        .unwrap();

        assert_eq!(
            AssistantPolicy::new(&safe, &rules),
            AssistantPolicy::new(&safe, &ProjectRules::default())
        );
    }

    #[test]
    fn a_rules_file_with_a_mistake_counts_as_the_safe_defaults() {
        for text in [
            "review_changes = ",
            "reveiw_changes = \"on\"",
            "review_changes = \"always\"",
            "tools = [\"write\"]",
            "max_calls = 0",
            "require_token = \"yes\"",
            "group_turns = true",
        ] {
            let storage = MemoryStorage::new("/project");

            storage
                .write(Path::new(RULES_FILE), text.as_bytes())
                .unwrap();

            let (rules, problem) = ProjectRules::load(&storage);

            assert_eq!(rules, ProjectRules::safest(), "{text}");
            assert!(problem.unwrap().contains(RULES_FILE), "{text}");
        }

        let policy = AssistantPolicy::new(&loose(), &ProjectRules::safest());

        assert_eq!(policy.review_changes, ReviewChanges::On);
        assert!(policy.is_local() && policy.require_token);
        assert!(policy.folders.is_empty() && policy.commands.is_empty());
        assert_eq!(
            ProjectRules::load(&MemoryStorage::new("/project")),
            (ProjectRules::default(), None)
        );
    }

    #[test]
    fn every_tool_belongs_to_a_group() {
        let names = tools_read::tools()
            .iter()
            .map(|t| t.name.to_string())
            .chain(tools_code::tools().iter().map(|t| t.name.to_string()))
            .chain(tools_write::tools().iter().map(|t| t.name.to_string()))
            .chain(tools_view::tools().iter().map(|t| t.name.to_string()))
            .chain(Catalog::new().entries().iter().map(|e| e.name.clone()))
            .collect::<Vec<_>>();

        for name in names {
            assert!(needs(&name).is_some(), "{name} has no group");
        }

        assert_eq!(needs("no_such_tool"), None);
    }

    #[test]
    fn read_only_looks_but_does_not_touch() {
        let policy = AssistantPolicy::new(
            &AssistantSettings {
                tool_groups: ToolGroups::of(&[ToolGroup::Read]),
                ..AssistantSettings::default()
            },
            &ProjectRules::default(),
        );

        for tool in ["get_form", "list_events", "form.open", "resources/read"] {
            assert_eq!(policy.refusal(tool, false, None), None, "{tool}");
        }

        for tool in [
            "add_widget",
            "widget.delete",
            "edit.undo",
            "file.save",
            "set_string",
            "project.delete_resource",
            "set_handler",
            "build",
            "view.render_form",
        ] {
            let reason = policy.refusal(tool, false, None).expect(tool);

            assert!(reason.contains("turned off") && reason.contains("read"));
        }
    }

    #[test]
    fn a_form_is_deleted_only_with_edit_forms() {
        let policy = AssistantPolicy::new(
            &AssistantSettings {
                tool_groups: ToolGroups::of(&[ToolGroup::EditResources]),
                ..AssistantSettings::default()
            },
            &ProjectRules::default(),
        );
        let refused = |kind| {
            policy
                .refusal("project.delete_resource", false, Some(kind))
                .is_some()
        };

        assert!(refused(ResourceKind::Forms));
        assert!(!refused(ResourceKind::Strings));
    }

    #[test]
    fn a_path_is_found_in_the_project_or_a_listed_folder() {
        // `strip_prefix` compares whole folders, whatever the system's root looks like.
        let base = std::env::temp_dir();
        let (project, shared) = (base.join("app"), base.join("shared"));
        let policy = AssistantPolicy::new(
            &AssistantSettings {
                folders: vec![shared.clone()],
                ..AssistantSettings::default()
            },
            &ProjectRules::default(),
        );
        let find = |path: &Path| policy.folder_of(&project, path);

        assert_eq!(
            find(Path::new("src/main.rs")),
            Ok((project.clone(), "src/main.rs".into()))
        );
        assert_eq!(
            find(&shared.join("a.txt")),
            Ok((shared.clone(), "a.txt".into()))
        );
        assert!(find(&base.join("shared-not/a.txt")).is_err());
        assert!(find(Path::new("../shared/a.txt")).is_err());
        assert!(find(&shared.join("../secret.txt")).is_err());
    }

    #[test]
    fn the_summary_says_what_is_lowered() {
        let safe = AssistantPolicy::new(&AssistantSettings::default(), &ProjectRules::default());

        assert_eq!(
            safe.summary(),
            "Review on · Confirms deletes · This computer · Token"
        );
        assert_eq!(
            AssistantPolicy::new(&loose(), &ProjectRules::default()).summary(),
            "Review off · No confirming · Network · No token · Extra access"
        );
    }
}
