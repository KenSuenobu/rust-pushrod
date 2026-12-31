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

//! # Chassis
//!
//! Chassis is the visual form designer for Pushrod.  This crate holds its core, which is fully
//! unit-tested without a window: the [project model](project) and the [code generation
//! rules](codegen), and the [command-line generator](cli).  [Run](build) builds a project with Cargo
//! and launches it, and [debug] keeps the debug configurations of the developer's IDE current.
//! The [main window](app) and its
//! three-pane [workspace] are built from Pushrod widgets, and the `chassis` binary opens it when run without a subcommand.  An AI
//! [assistant] can work on the open project through the MCP server inside Chassis.  The same
//! program also builds for the [browser](web).

pub mod app;
pub mod assets;
pub mod assistant;
pub mod build;
pub mod cli;
pub mod code;
pub mod codegen;
pub mod commands;
pub mod debug;
pub mod debug_settings;
pub mod designer;
pub mod editor_tabs;
pub mod editors;
pub mod import;
pub mod inspector;
pub mod live;
pub mod name_prompt;
pub mod output_panel;
pub mod package;
pub mod project;
pub mod project_drawer;
pub mod project_settings;
pub mod resource_commands;
pub mod search;
pub mod settings;
pub mod web;
pub mod workspace;

pub use project::{Handler, Ownership, Project, ProjectError};
