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

//! # New form from a struct
//!
//! **File ▸ New Form from Struct…** lists the project's structs with named fields, found by
//! parsing its sources with `syn`, and makes an ordinary form for the one chosen: the fields,
//! labels, and validation `#[derive(Form)]` would give it, in a Form layout, with Cancel and OK.
//! The designer then changes it like any other form.
//!
//! The form is bound to the struct by generated code, `src/generated/<form>_binding.rs`, with a
//! `show` function that fills the fields from a value and a `store` function that writes the
//! valid fields back.  Its first lines record which struct the form belongs to, so each save
//! writes it again from the form and the struct as they are then.  A field stays bound while the
//! widget's ID is the member's name.
//!
//! ```mermaid
//! flowchart LR
//!     src[src/*.rs] -->|scan| list[Structs in the dialog]
//!     list -->|Create| form[A form with a field per member]
//!     form -->|Save| binding["generated/member_binding.rs: show, store"]
//! ```
//!
//! A member that a form file cannot hold a field for is listed and left out, never guessed: a
//! collection or other type with no field, a `FormChoice` enum (a form file holds no choice
//! button), a `multiline` or `password` text (it holds no text area or masked field), and a
//! member the generated code cannot reach because it is private.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use pushrod::form::codegen::{constant_name, module_name};
use pushrod::form::loader::{FIELD_CELL, LABEL_CELL};
use pushrod::form::validation::Validator;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property, SymbolKind};
use pushrod::widget::{Behavior, Widget};
use pushrod_widgets::button::Button;
use pushrod_widgets::struct_form::{DEFAULT_WIDTH, label_from_name};
use syn::{Attribute, Fields, GenericArgument, Item, PathArguments, Type, Visibility};

use crate::designer::layouts::{
    LayoutKind, child_settings, new_record, set_child_layout, set_spec,
};
use crate::project::resources::{self, ResourceError, ResourceKind, validate_name};
use crate::project::storage::{EntryKind, ProjectStorage};
use crate::project::{GENERATED_DIR, form_module};

/// The first words of the line of a binding file that records its form and struct.
pub const BOUND: &str = "// Bound: form ";

/// Pixels between the form's edges and its rows.
const MARGIN: u32 = 12;

/// Pixels between rows and between columns.
const SPACING: u32 = 8;

/// The height of a text or number field.
const FIELD_HEIGHT: u32 = 26;

/// The height of a check box row.
const CHECK_HEIGHT: u32 = 20;

/// The width and height of the OK and Cancel buttons.
const BUTTON_SIZE: (u32, u32) = (90, 26);

/// The room kept for the error a validated field shows below itself.
const MESSAGE_HEIGHT: u32 = 16;

/// What a member's field holds.
#[derive(Debug, Clone, PartialEq)]
pub enum MemberKind {
    /// `String`: a text field.
    Text,
    /// An integer type: a text field that takes a whole number from `min` to `max`.
    Integer {
        /// The smallest value.
        min: i128,
        /// The largest value.
        max: i128,
    },
    /// `f32` or `f64`: a text field that takes a number.
    Number,
    /// `bool`: a check box.
    Bool,
}

/// A member that gets a field.
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    /// The member as written in the source, such as `r#type`.
    pub ident: String,
    /// The member's name without `r#`: the ID of its field.
    pub name: String,
    /// The label beside the field.
    pub label: String,
    /// The help text, shown as the label's tooltip.
    pub help: Option<String>,
    /// The field.
    pub kind: MemberKind,
    /// Whether the member is an `Option`, so its field may be left empty.
    pub optional: bool,
    /// Whether the field only shows the member.
    pub read_only: bool,
    /// `#[form(min = ...)]`.
    pub min: Option<f64>,
    /// `#[form(max = ...)]`.
    pub max: Option<f64>,
}

/// A member that gets no field, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    /// The member's name.
    pub name: String,
    /// Its type, as written.
    pub type_name: String,
    /// Why it has no field.
    pub reason: String,
}

/// A struct with named fields found in the project.
#[derive(Debug, Clone, PartialEq)]
pub struct StructInfo {
    /// The struct's name.
    pub name: String,
    /// The path generated code names it by, such as `crate::model::Member`.
    pub path: String,
    /// The members that get a field, in declaration order.
    pub members: Vec<Member>,
    /// The members that get none.
    pub skipped: Vec<Skipped>,
}

/// A struct as parsed, before its path and reachability are known.
struct Found {
    /// The modules it is in, from the crate root.
    modules: Vec<String>,
    /// Whether it is declared in the root of `lib.rs`, outside any module.
    library_root: bool,
    /// The item.
    item: syn::ItemStruct,
}

/// Lists the structs with named fields in a project's sources (`src/`, except `src/generated`
/// and `src/bin`), ordered by path.  A file that does not parse is passed over.
///
/// # Arguments
///
/// * `storage` - The project's files.
/// * `package` - The package name, to name structs that only the library declares.
///
/// # Returns
///
/// The structs; generic and tuple structs, and structs with no fields, are not listed.
pub fn scan(storage: &dyn ProjectStorage, package: &str) -> Vec<StructInfo> {
    let src = Path::new("src");
    let mut files = Vec::new();

    rust_files(storage, src, &mut files);
    files.sort();

    let mut found = Vec::new();
    let mut choices = HashSet::new();
    let mut declared: BTreeMap<String, HashSet<String>> = BTreeMap::new();

    for path in files {
        let Ok(rel) = path.strip_prefix(src) else {
            continue;
        };
        let Some(file) = storage
            .read_to_string(&path)
            .ok()
            .and_then(|text| syn::parse_file(&text).ok())
        else {
            continue;
        };

        if let Some(name @ ("main.rs" | "lib.rs")) = rel.to_str() {
            let modules = file.items.iter().filter_map(|item| match item {
                Item::Mod(module) => Some(module.ident.to_string()),
                _ => None,
            });

            declared.insert(name.to_string(), modules.collect());
        }

        let first = found.len();

        collect(file.items, &modules_of(rel), &mut found, &mut choices);

        if rel == Path::new("lib.rs") {
            for item in found.iter_mut().skip(first) {
                item.library_root = item.modules.is_empty();
            }
        }
    }

    let in_file = |file: &str, module: &str| declared.get(file).is_some_and(|d| d.contains(module));
    let library = package.replace('-', "_");
    let mut structs: Vec<StructInfo> = found
        .into_iter()
        .map(|found| {
            let top = found.modules.first();
            // The generated code is part of the program; what only the library declares (a module,
            // or a struct in its root) is reached through the library's name.
            let in_library = match top {
                Some(m) => in_file("lib.rs", m) && !in_file("main.rs", m),
                None => found.library_root,
            };
            let base = if in_library { &library } else { "crate" };

            describe(found, base, in_library, &choices)
        })
        .collect();

    structs.sort_by(|a, b| a.path.cmp(&b.path));
    structs
}

/// Collects the `.rs` files under a directory, passing over `generated` and `bin` at the top.
///
/// # Arguments
///
/// * `storage` - The project's files.
/// * `dir` - The directory, relative to the project.
/// * `out` - The files found, relative to the project.
fn rust_files(storage: &dyn ProjectStorage, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = storage.list(dir) else {
        return;
    };
    let top = dir == Path::new("src");

    // A folder storage does not list links to folders, so a link to a parent folder cannot loop.
    for entry in entries {
        let path = entry.path;

        if entry.kind == EntryKind::Folder {
            let skipped = top
                && path
                    .file_name()
                    .is_some_and(|n| n == "generated" || n == "bin");

            if !skipped {
                rust_files(storage, &path, out);
            }
        } else if path.extension().is_some_and(|x| x == "rs") {
            out.push(path);
        }
    }
}

/// Returns the modules a source file holds, from its path under `src`.
///
/// # Arguments
///
/// * `rel` - The path, such as `model/member.rs`.
///
/// # Returns
///
/// The module names, such as `model`, `member`; none for `main.rs` and `lib.rs`.
fn modules_of(rel: &Path) -> Vec<String> {
    let mut parts: Vec<String> = rel
        .with_extension("")
        .iter()
        .map(|part| part.to_string_lossy().into_owned())
        .collect();
    let root = parts.len() == 1 && matches!(parts[0].as_str(), "main" | "lib");

    if root || parts.last().is_some_and(|p| p == "mod") {
        parts.pop();
    }

    parts
}

/// Gathers the structs and the `FormChoice` enums of a list of items and its inline modules.
///
/// # Arguments
///
/// * `items` - The items.
/// * `modules` - The modules they are in.
/// * `found` - The structs found.
/// * `choices` - The names of the `FormChoice` enums found.
fn collect(
    items: Vec<Item>,
    modules: &[String],
    found: &mut Vec<Found>,
    choices: &mut HashSet<String>,
) {
    for item in items {
        match item {
            Item::Struct(item)
                if item.generics.params.is_empty()
                    && matches!(&item.fields, Fields::Named(f) if !f.named.is_empty()) =>
            {
                found.push(Found {
                    modules: modules.to_vec(),
                    library_root: false,
                    item,
                });
            }
            Item::Enum(item) if derives(&item.attrs, "FormChoice") => {
                choices.insert(item.ident.to_string());
            }
            Item::Mod(module) => {
                if let Some((_, items)) = module.content {
                    let mut inner = modules.to_vec();

                    inner.push(module.ident.to_string());
                    collect(items, &inner, found, choices);
                }
            }
            _ => {}
        }
    }
}

/// Returns whether attributes derive a trait of a name.
///
/// # Arguments
///
/// * `attrs` - The attributes.
/// * `name` - The derive's name.
///
/// # Returns
///
/// `true` if one of them does.
fn derives(attrs: &[Attribute], name: &str) -> bool {
    attrs.iter().any(|attr| {
        let mut found = false;

        if attr.path().is_ident("derive") {
            let _ = attr.parse_nested_meta(|meta| {
                found |= meta.path.segments.last().is_some_and(|s| s.ident == name);
                Ok(())
            });
        }

        found
    })
}

/// Turns a parsed struct into what the dialog lists.
///
/// # Arguments
///
/// * `found` - The struct and its modules.
/// * `base` - `crate`, or the library's name.
/// * `in_library` - Whether only `pub` items can be reached.
/// * `choices` - The names of the `FormChoice` enums.
///
/// # Returns
///
/// The struct, its members sorted into those with a field and those without.
fn describe(found: Found, base: &str, in_library: bool, choices: &HashSet<String>) -> StructInfo {
    let name = found.item.ident.to_string();
    // Everything in the crate root is visible to the generated modules below it.
    let at_root = found.modules.is_empty() && !in_library;
    let reachable = |visibility: &Visibility| match visibility {
        Visibility::Public(_) => true,
        Visibility::Restricted(r) => !in_library && r.path.is_ident("crate"),
        Visibility::Inherited => at_root,
    };
    let struct_reachable = reachable(&found.item.vis);
    let mut path = vec![base.to_string()];

    path.extend(found.modules);
    path.push(name.clone());

    let mut members = Vec::new();
    let mut skipped = Vec::new();

    for field in found.item.fields {
        let Some(ident) = field.ident else {
            continue;
        };
        let ident = ident.to_string();
        let member_name = ident.strip_prefix("r#").unwrap_or(&ident).to_string();
        let options = Options::parse(&field.attrs);

        if options.skip {
            continue;
        }

        let result = if !struct_reachable {
            Err("the struct is private; make it pub".to_string())
        } else if !reachable(&field.vis) {
            Err("the member is private; make it pub".to_string())
        } else {
            classify(&field.ty, &options, choices)
        };

        match result {
            Ok((kind, optional)) => members.push(Member {
                label: options
                    .label
                    .unwrap_or_else(|| label_from_name(&member_name)),
                ident,
                name: member_name,
                help: options.help,
                kind,
                optional,
                read_only: options.read_only,
                min: options.min,
                max: options.max,
            }),
            Err(reason) => skipped.push(Skipped {
                name: member_name,
                type_name: type_text(&field.ty),
                reason,
            }),
        }
    }

    StructInfo {
        name,
        path: path.join("::"),
        members,
        skipped,
    }
}

/// What a member's `#[form(...)]` attributes say.
#[derive(Default)]
struct Options {
    /// `label = "..."`.
    label: Option<String>,
    /// `help = "..."`.
    help: Option<String>,
    /// `skip`.
    skip: bool,
    /// `read_only`.
    read_only: bool,
    /// `multiline`.
    multiline: bool,
    /// `password`.
    password: bool,
    /// `min = N`.
    min: Option<f64>,
    /// `max = N`.
    max: Option<f64>,
}

impl Options {
    /// Reads the `#[form(...)]` attributes of a member.  What the derive would refuse is passed
    /// over: the compiler reports it.
    ///
    /// # Arguments
    ///
    /// * `attrs` - The member's attributes.
    ///
    /// # Returns
    ///
    /// The options.
    fn parse(attrs: &[Attribute]) -> Self {
        let mut out = Self::default();

        for attr in attrs.iter().filter(|a| a.path().is_ident("form")) {
            let _ = attr.parse_nested_meta(|meta| {
                let key = meta.path.get_ident().map(ToString::to_string);

                match key.as_deref() {
                    Some("label") => {
                        out.label = Some(meta.value()?.parse::<syn::LitStr>()?.value())
                    }
                    Some("help") => out.help = Some(meta.value()?.parse::<syn::LitStr>()?.value()),
                    Some("skip") => out.skip = true,
                    Some("read_only") => out.read_only = true,
                    Some("multiline") => out.multiline = true,
                    Some("password") => out.password = true,
                    Some("min") => out.min = number(&meta.value()?.parse()?),
                    Some("max") => out.max = number(&meta.value()?.parse()?),
                    _ => {
                        let _: syn::Expr = meta.value()?.parse()?;
                    }
                }

                Ok(())
            });
        }

        out
    }
}

/// Reads a number literal, maybe negative.
///
/// # Arguments
///
/// * `expr` - The expression.
///
/// # Returns
///
/// The number, or `None` when the expression is none.
fn number(expr: &syn::Expr) -> Option<f64> {
    match expr {
        syn::Expr::Unary(unary) if matches!(unary.op, syn::UnOp::Neg(_)) => {
            number(&unary.expr).map(|n| -n)
        }
        syn::Expr::Lit(lit) => match &lit.lit {
            syn::Lit::Int(int) => int.base10_parse().ok(),
            syn::Lit::Float(float) => float.base10_parse().ok(),
            _ => None,
        },
        _ => None,
    }
}

/// Returns a type as written, without the spaces token printing adds.
///
/// # Arguments
///
/// * `ty` - The type.
///
/// # Returns
///
/// The text, such as `Vec<String>`.
fn type_text(ty: &Type) -> String {
    quote::quote!(#ty)
        .to_string()
        .replace(" < ", "<")
        .replace(" >", ">")
        .replace("< ", "<")
        .replace(" :: ", "::")
        .replace("& ", "&")
}

/// Decides the field of a member from its type.
///
/// # Arguments
///
/// * `ty` - The member's type.
/// * `options` - The member's attributes.
/// * `choices` - The names of the `FormChoice` enums.
///
/// # Returns
///
/// The field and whether the member is an `Option`, or why it has no field.
fn classify(
    ty: &Type,
    options: &Options,
    choices: &HashSet<String>,
) -> Result<(MemberKind, bool), String> {
    let no_field = || "no form field for this type".to_string();
    let Type::Path(path) = ty else {
        return Err(no_field());
    };
    let Some(last) = path.path.segments.last() else {
        return Err(no_field());
    };

    if last.ident == "Option" {
        let PathArguments::AngleBracketed(arguments) = &last.arguments else {
            return Err(no_field());
        };
        let Some(GenericArgument::Type(inner)) = arguments.args.first() else {
            return Err(no_field());
        };
        let (kind, optional) = classify(inner, options, choices)?;

        return if optional {
            Err(no_field())
        } else {
            Ok((kind, true))
        };
    }

    if !last.arguments.is_empty() {
        return Err(no_field());
    }

    /// The field of an integer type, narrowed by `min` and `max`.
    fn integer(low: i128, high: i128, options: &Options) -> MemberKind {
        MemberKind::Integer {
            min: options
                .min
                .map_or(low, |m| (m.ceil() as i128).clamp(low, high)),
            max: options
                .max
                .map_or(high, |m| (m.floor() as i128).clamp(low, high)),
        }
    }

    macro_rules! int {
        ($t:ty) => {
            integer(
                i128::try_from(<$t>::MIN).unwrap_or(i128::MIN),
                i128::try_from(<$t>::MAX).unwrap_or(i128::MAX),
                options,
            )
        };
    }

    let type_name = last.ident.to_string();
    let kind = match type_name.as_str() {
        "String" if options.multiline => {
            return Err("a form file holds no multi-line text area".to_string());
        }
        "String" if options.password => {
            return Err("a form file holds no masked password field".to_string());
        }
        "String" => MemberKind::Text,
        "bool" => MemberKind::Bool,
        "f32" | "f64" => MemberKind::Number,
        "i8" => int!(i8),
        "i16" => int!(i16),
        "i32" => int!(i32),
        "i64" => int!(i64),
        "i128" => int!(i128),
        "isize" => int!(isize),
        "u8" => int!(u8),
        "u16" => int!(u16),
        "u32" => int!(u32),
        "u64" => int!(u64),
        "u128" => int!(u128),
        "usize" => int!(usize),
        other if choices.contains(other) => {
            return Err("a form file holds no choice button".to_string());
        }
        _ => return Err(no_field()),
    };

    Ok((kind, false))
}

/// Returns the validators `#[derive(Form)]` gives a member, as a form file can hold them: a
/// number field takes only numbers in range, and needs one unless the member is optional.  A form
/// file stores the number check by name; the generated `show` binds it (see [`check_code`]).
///
/// # Arguments
///
/// * `member` - The member.
///
/// # Returns
///
/// The validators; none for text, check boxes, and read-only fields.
fn validators(member: &Member) -> Vec<Validator> {
    if member.read_only {
        return Vec::new();
    }

    let message = match member.kind {
        MemberKind::Integer { min, max } => {
            let bounded = member.min.is_some() || member.max.is_some();

            if bounded || max.abs_diff(min) <= 65_535 {
                format!("Enter a whole number from {min} to {max}")
            } else {
                "Enter a whole number".to_string()
            }
        }
        MemberKind::Number => {
            let low = member.min.unwrap_or(f64::MIN);
            let high = member.max.unwrap_or(f64::MAX);

            if member.min.is_some() || member.max.is_some() {
                format!("Enter a number from {low} to {high}")
            } else {
                "Enter a number".to_string()
            }
        }
        MemberKind::Text | MemberKind::Bool => return Vec::new(),
    };
    let mut list = Vec::new();

    if !member.optional {
        list.push(Validator::required(format!("{} is required", member.label)));
    }

    // Until it is bound the check accepts anything.
    list.push(Validator::custom(
        &check_name(&member.name),
        |_| true,
        message,
    ));
    list
}

/// Returns the name a member's number check is stored by.
///
/// # Arguments
///
/// * `member` - The member's name.
///
/// # Returns
///
/// Such as `chassis.member.age`.
fn check_name(member: &str) -> String {
    format!("chassis.member.{member}")
}

/// Writes the code that binds a number member's check: the value is read in the current locale,
/// as `#[derive(Form)]` reads it, and must be in the member's range.
///
/// # Arguments
///
/// * `member` - The member.
///
/// # Returns
///
/// The function `show` calls and its body, or `None` when the member has no number check.
fn check_code(member: &Member) -> Option<(&'static str, String)> {
    if member.read_only {
        return None;
    }

    let (parser, test) = match member.kind {
        MemberKind::Integer { min, max } => (
            "parse_integer",
            format!("({min}i128..={max}i128).contains(&n)"),
        ),
        MemberKind::Number => (
            "parse_number",
            match (member.min, member.max) {
                (Some(min), Some(max)) => format!("({min}f64..={max}f64).contains(&n)"),
                (Some(min), None) => format!("n >= {min}f64"),
                (None, Some(max)) => format!("n <= {max}f64"),
                (None, None) => String::new(),
            },
        ),
        MemberKind::Text | MemberKind::Bool => return None,
    };
    let body = if test.is_empty() {
        format!("{parser}(text).is_some()")
    } else {
        format!("{parser}(text).is_some_and(|n| {test})")
    };

    Some((parser, body))
}

/// Returns a name for a new form of a struct that no other form has.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `name` - The struct's name.
///
/// # Returns
///
/// The name, or the name and a number.
///
/// # Errors
///
/// A [`ResourceError`] if the name cannot name a form at all.
fn form_name(file: &FormFile, name: &str) -> Result<String, ResourceError> {
    let first = validate_name(file, ResourceKind::Forms, name, None);
    let Err(error) = first else {
        return Ok(name.to_string());
    };

    (2..100)
        .map(|n| format!("{name}{n}"))
        .find(|n| validate_name(file, ResourceKind::Forms, n, None).is_ok())
        .ok_or(error)
}

/// The widgets of a form being built.
struct Builder<'a> {
    /// The resource file.
    file: &'a mut FormFile,
    /// The constants of the IDs used.
    used: HashSet<String>,
}

impl Builder<'_> {
    /// Adds a widget under a parent, with an ID that no other widget of the form has.
    ///
    /// # Arguments
    ///
    /// * `parent` - The parent object.
    /// * `record` - The widget.
    /// * `id` - The ID wanted.
    ///
    /// # Returns
    ///
    /// The object's number.
    fn add(&mut self, parent: u32, record: ObjectRecord, id: &str) -> u32 {
        let constant = |name: &str| constant_name(name).unwrap_or_else(|_| name.to_uppercase());
        let mut name = id.to_string();
        let mut n = 2;

        while !self.used.insert(constant(&name)) {
            name = format!("{id}_{n}");
            n += 1;
        }

        let number = self.file.add_object(Some(parent), record);

        self.file.add_symbol(SymbolKind::Id, number, &name);
        number
    }
}

/// Makes the record of a widget.
///
/// # Arguments
///
/// * `type_name` - The registered type name.
/// * `text` - The `text` property, if it has one.
/// * `width` - The width.
/// * `height` - The height.
/// * `cell` - The cell in the Form layout.
///
/// # Returns
///
/// The record.
///
/// # Errors
///
/// A [`ResourceError`] if the type cannot be built.
fn widget(
    type_name: &str,
    text: Option<&str>,
    width: u32,
    height: u32,
    cell: [u16; 4],
) -> Result<ObjectRecord, ResourceError> {
    let (mut record, _) = new_record(type_name, "Widget", true)
        .ok_or_else(|| ResourceError(format!("{type_name} cannot be made")))?;

    record.width = width;
    record.height = height;
    record.properties = text
        .map(|text| Property::named("text", FormValue::Text(text.to_string())))
        .into_iter()
        .collect();
    set_child_layout(&mut record, child_settings(0, 0, cell));

    Ok(record)
}

/// Adds a form for a struct to a resource file.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `info` - The struct.
///
/// # Returns
///
/// The form's name and its ID.
///
/// # Errors
///
/// A [`ResourceError`] if no member has a field, two members' names cannot both be IDs, or the
/// struct's name cannot name a form.
pub fn add_form(file: &mut FormFile, info: &StructInfo) -> Result<(String, u32), ResourceError> {
    if info.members.is_empty() {
        return Err(ResourceError(format!(
            "{} has no member a form can edit",
            info.name
        )));
    }

    let name = form_name(file, &info.name)?;
    let form = resources::add(file, ResourceKind::Forms, &name)?;
    let root = file
        .form_by_id(form)
        .map(|entry| entry.root)
        .ok_or_else(|| ResourceError(format!("the form {name} was not added")))?;
    let inner = DEFAULT_WIDTH - 2 * MARGIN;
    let mut height = 2 * MARGIN;
    let mut builder = Builder {
        file,
        used: HashSet::new(),
    };
    // The fields take their IDs first: the binding finds them by the members' names.
    let taken: HashSet<String> = info
        .members
        .iter()
        .filter_map(|m| constant_name(&m.name).ok())
        .collect();

    if taken.len() != info.members.len() {
        return Err(ResourceError(format!(
            "{} has members whose names differ only in case",
            info.name
        )));
    }

    builder.used = taken;

    for member in &info.members {
        let check = member.kind == MemberKind::Bool;
        let (mut record, row) = if check {
            (
                widget(
                    "pushrod.check_box",
                    Some(&member.label),
                    // No wider than a text field, or the layout puts labels above fields.
                    160,
                    CHECK_HEIGHT,
                    FIELD_CELL,
                )?,
                CHECK_HEIGHT,
            )
        } else {
            let label = widget(
                "pushrod.text",
                Some(&member.label),
                100,
                CHECK_HEIGHT,
                LABEL_CELL,
            )?;

            builder.add(root, label, &format!("{}_label", member.name));

            (
                widget("pushrod.text_field", None, 160, FIELD_HEIGHT, FIELD_CELL)?,
                FIELD_HEIGHT,
            )
        };
        let checks = validators(member);

        if !checks.is_empty() {
            height += MESSAGE_HEIGHT;
        }

        record.properties.extend(
            checks
                .iter()
                .map(|v| Property::Validator(v.to_record(None, |_| None))),
        );

        let number = builder.file.add_object(Some(root), record);

        builder
            .file
            .add_symbol(SymbolKind::Id, number, &member.name);
        height += row + SPACING;
    }

    let mut bar = widget("pushrod.panel", None, inner, BUTTON_SIZE.1, [0; 4])?;

    set_spec(&mut bar, Some(LayoutKind::Row.default_spec()));

    let bar = builder.add(root, bar, "buttons");
    let mut spacer_record = ObjectRecord::new("pushrod.spacer");

    set_child_layout(&mut spacer_record, child_settings(1, 0, [0; 4]));
    builder.add(bar, spacer_record, "space");

    for (text, id, flags) in [
        ("Cancel", "cancel_button", Behavior::CANCEL_ACTION),
        ("OK", "ok_button", Behavior::DEFAULT_ACTION),
    ] {
        let mut button = widget(
            "pushrod.button",
            Some(text),
            BUTTON_SIZE.0,
            BUTTON_SIZE.1,
            [0; 4],
        )?;

        // Stored flags replace the widget's own, so they are added to a button's.
        let all = Button::new(text).behavior() | flags | Behavior::DISMISSES_DIALOG;

        button.behavior = u32::from(all.bits());
        builder.add(bar, button, id);
    }

    height += BUTTON_SIZE.1;

    let record = &mut builder.file.objects[root as usize];
    let mut spec = LayoutKind::Form.default_spec();

    // The margin, after the row spacing.
    if let Some(margin) = spec.params.get_mut(1) {
        *margin = MARGIN as i32;
    }
    // No wrap width, as in a derived form: it is the last parameter.
    if let Some(wrap) = spec.params.last_mut() {
        *wrap = 0;
    }

    record.width = DEFAULT_WIDTH;
    record.height = height;
    set_spec(record, Some(spec));

    Ok((name, form))
}

/// Returns the path of a form's binding file.
///
/// # Arguments
///
/// * `form` - The form's name.
///
/// # Returns
///
/// `src/generated/<form module>_binding.rs`.
pub fn binding_path(form: &str) -> PathBuf {
    Path::new(GENERATED_DIR).join(format!("{}_binding.rs", form_module(form)))
}

/// Reads which forms the binding files of a project are for.
///
/// # Arguments
///
/// * `storage` - The project's files.
///
/// # Returns
///
/// The struct's path by the form's ID.
pub fn read_bindings(storage: &dyn ProjectStorage) -> BTreeMap<u32, String> {
    let Ok(entries) = storage.list(Path::new(GENERATED_DIR)) else {
        return BTreeMap::new();
    };

    entries
        .into_iter()
        .filter(|e| {
            e.kind == EntryKind::File
                && e.path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().ends_with("_binding.rs"))
        })
        .filter_map(|e| storage.read_to_string(&e.path).ok())
        .filter_map(|text| {
            let line = text.lines().find_map(|line| line.strip_prefix(BOUND))?;
            let (id, path) = line.split_once(" = ")?;
            let path = path.trim();
            // The path is written into code, so it must be nothing but a path.
            let sound = !path.is_empty()
                && path
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | ':' | '#'));

            sound.then_some((id.trim().parse().ok()?, path.to_string()))
        })
        .collect()
}

/// Returns the type of the widget with an ID in a form.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The form's root object.
/// * `id` - The ID.
///
/// # Returns
///
/// The registered type name, or `None` when no widget of the form has the ID.
fn type_of<'a>(file: &'a FormFile, root: u32, id: &str) -> Option<&'a str> {
    let mut objects = vec![root];
    let mut at = 0;

    while let Some(&object) = objects.get(at) {
        objects.extend(file.children(object));
        at += 1;
    }

    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.name == id && objects.contains(&s.id))
        .and_then(|s| file.objects.get(s.id as usize))
        .map(|record| record.type_name.as_str())
}

/// Shows a member in its text field.
const SHOW_TEXT: &str = r#"
/// Shows a member in its text field.
fn show_text<T: FormField>(cache: &mut WidgetCache, id: WidgetId, member: &T) {
    if let Some(field) = cache.get_as_mut::<TextField>(id)
        && let FieldValue::Text(text) = member.to_field()
    {
        field.set_text(&text);
    }
}
"#;

/// Writes a text field to its member.
const STORE_TEXT: &str = r#"
/// Writes a text field to its member when it was changed and holds a valid value.
fn store_text<T: FormField>(
    cache: &WidgetCache,
    id: WidgetId,
    member: &mut T,
    (min, max): (Option<f64>, Option<f64>),
) -> bool {
    let Some(field) = cache.get_as::<TextField>(id) else {
        return false;
    };
    let value = FieldValue::Text(field.text());

    if member.to_field() == value {
        return false;
    }

    let mut options = FieldOptions::new("");

    options.min = min;
    options.max = max;

    match T::from_field(&value, &T::kind(&options)) {
        Some(read) => {
            *member = read;
            true
        }
        None => false,
    }
}
"#;

/// Shows a member in its check box.
const SHOW_CHECK: &str = r#"
/// Shows a member in its check box; an empty `Option` shows the mixed state.
fn show_check<T: FormField>(cache: &mut WidgetCache, id: WidgetId, member: &T) {
    if let Some(check) = cache.get_as_mut::<CheckBox>(id)
        && let FieldValue::Bool(checked) = member.to_field()
    {
        match checked {
            Some(checked) => check.set_checked(checked),
            None => check.set_indeterminate(true),
        }
    }
}
"#;

/// Writes a check box to its member.
const STORE_CHECK: &str = r#"
/// Writes a check box to its member when it was changed.
fn store_check<T: FormField>(cache: &WidgetCache, id: WidgetId, member: &mut T) -> bool {
    let Some(check) = cache.get_as::<CheckBox>(id) else {
        return false;
    };
    let value = FieldValue::Bool((!check.is_indeterminate()).then(|| check.is_checked()));

    if member.to_field() == value {
        return false;
    }

    let kind = T::kind(&FieldOptions::new(""));

    match T::from_field(&value, &kind) {
        Some(read) => {
            *member = read;
            true
        }
        None => false,
    }
}
"#;

/// Writes the code of an `Option<f64>`.
///
/// # Arguments
///
/// * `value` - The number.
///
/// # Returns
///
/// `Some(18f64)` or `None`.
fn bound_code(value: Option<f64>) -> String {
    value.map_or_else(|| "None".to_string(), |v| format!("Some({v}f64)"))
}

/// Generates a form's binding file, before formatting: `show` and `store` for the members whose
/// widgets the form still has.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `form` - The form's name.
/// * `form_id` - The form's ID.
/// * `path` - The struct's path, recorded in the file.
/// * `info` - The struct as it is now; `None` when the sources no longer have it, which leaves
///   only the record, so the code comes back with the struct.
///
/// # Returns
///
/// The source text.
pub fn binding_source(
    file: &FormFile,
    form: &str,
    form_id: u32,
    path: &str,
    info: Option<&StructInfo>,
) -> String {
    let mut out = format!(
        "// Generated by Chassis.  Do not edit: this file is rewritten in full.\n{BOUND}{form_id} = {path}\n"
    );
    let root = file.form_by_id(form_id).map(|entry| entry.root);
    let (Some(info), Some(root), Ok(module)) = (info, root, module_name(form)) else {
        return out;
    };
    let mut show = String::new();
    let mut store = String::new();
    let mut checks = String::new();
    let mut parsers = std::collections::BTreeSet::new();
    let mut helpers = [false; 4];

    for member in &info.members {
        let check = member.kind == MemberKind::Bool;
        let wanted = if check {
            "pushrod.check_box"
        } else {
            "pushrod.text_field"
        };
        let Ok(constant) = constant_name(&member.name) else {
            continue;
        };

        if type_of(file, root, &member.name) != Some(wanted) {
            continue;
        }

        let ident = &member.ident;
        let open =
            format!("    if let Some(id) = form.widget(super::ids::{module}::{constant}) {{\n");
        let kind = if check { "check" } else { "text" };

        show.push_str(&format!(
            "{open}        show_{kind}(cache, id, &value.{ident});\n"
        ));
        helpers[if check { 2 } else { 0 }] = true;

        if member.read_only {
            show.push_str(
                "        if let Some(widget) = cache.get_mut(id) {\n            widget.set_enabled(false);\n        }\n",
            );
        }

        show.push_str("    }\n");

        if let Some((parser, body)) = check_code(member) {
            checks.push_str(&format!(
                "        validation.bind_custom({:?}, |text| {body});\n",
                check_name(&member.name)
            ));
            parsers.insert(parser);
        }

        if let Some(help) = &member.help {
            show.push_str(&format!(
                "    if let Some(widget) = form\n        .widget(super::ids::{module}::{constant})\n        .and_then(|id| cache.get_mut(id))\n    {{\n        widget.set_tooltip({help:?});\n    }}\n"
            ));
        }

        if !member.read_only {
            let call = if check {
                format!("store_check(cache, id, &mut value.{ident})")
            } else {
                format!(
                    "store_text(cache, id, &mut value.{ident}, ({}, {}))",
                    bound_code(member.min),
                    bound_code(member.max)
                )
            };

            store.push_str(&format!(
                "{open}        written += usize::from({call});\n    }}\n"
            ));
            helpers[if check { 3 } else { 1 }] = true;
        }
    }

    if show.is_empty() {
        return out;
    }

    if !checks.is_empty() {
        show.push_str(&format!(
            "    if let Some(validation) = cache.validation_mut(form.root()) {{\n{checks}    }}\n"
        ));
    }

    out.push_str("\nuse pushrod::cache::WidgetCache;\nuse pushrod::form::FormHandle;\n");

    out.push_str("use pushrod::widget::WidgetId;\n");

    if helpers[1] || helpers[3] {
        out.push_str("use pushrod_widgets::struct_form::FieldOptions;\n");
    }

    out.push_str("use pushrod_widgets::struct_form::{FieldValue, FormField};\n");

    for parser in parsers {
        out.push_str(&format!("use pushrod_widgets::struct_form::{parser};\n"));
    }

    if helpers[0] || helpers[1] {
        out.push_str("use pushrod_widgets::text_field::TextField;\n");
    }

    if helpers[2] || helpers[3] {
        out.push_str("use pushrod_widgets::check_box::CheckBox;\n");
    }

    out.push_str(&format!(
        "\n/// Shows a value's members in the fields of the form `{module}`.\npub fn show(cache: &mut WidgetCache, form: &FormHandle, value: &{path}) {{\n{show}}}\n"
    ));

    if !store.is_empty() {
        out.push_str(&format!(
            "\n/// Writes each changed field that holds a valid value to its member, and returns how many\n/// were written.  Call it when OK is pressed.\npub fn store(cache: &WidgetCache, form: &FormHandle, value: &mut {path}) -> usize {{\n    let mut written = 0;\n\n{store}\n    written\n}}\n"
        ));
    }

    for (used, helper) in helpers
        .iter()
        .zip([SHOW_TEXT, STORE_TEXT, SHOW_CHECK, STORE_CHECK])
    {
        if *used {
            out.push_str(helper);
        }
    }

    out
}
