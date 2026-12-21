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

//! # Sample data at design time
//!
//! A list view or table view can name a CSV or JSON file in the project folder, and the
//! designer fills it from that file, so column widths and row heights can be judged while the
//! form is designed.
//!
//! ```mermaid
//! flowchart LR
//!     file[sample-data/table.csv] --> surface[Widget on the design surface]
//!     file -->|only with Ship with app| rows[sample_rows in the .prsc]
//!     rows --> app[Built application]
//! ```
//!
//! * The object stores the file's path, relative to the project folder, in the
//!   [`FILE_PROPERTY`] property.  The running application ignores it.
//! * The file is **not** shipped: the built application embeds only the resource file.  With
//!   [`SHIP_PROPERTY`] set, the rows are copied into the object's [`ROWS_PROPERTY`], which the
//!   widgets read; [`sync_shipped`] copies them again on every save, and **Run** saves first
//!   when they are out of date.
//! * A CSV file's first line is a header.  A JSON file is an array of objects (keys are the
//!   column titles), of arrays, or of plain values.  When the header names every column of the
//!   table, cells go to their column by title; otherwise by position.  A list shows the first
//!   column.
//! * [`generate`] writes fictional placeholder values only (CONTRIBUTING.md, "Sample data and
//!   privacy").

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Component, Path, PathBuf};

use pushrod::cache::WidgetCache;
use pushrod::form::loader::FormHandle;
use pushrod::form::{FormFile, FormValue, ObjectRecord, Property as Stored};
use pushrod::widget::WidgetId;
use pushrod_widgets::list_view::{ListView, ModelChange, VecModel};
use pushrod_widgets::registry::DEFAULT_TABLE_COLUMNS;
use pushrod_widgets::table_view::{TableView, VecTable, column_titles};
use serde_json::Value;

/// The property naming an object's sample-data file, relative to the project folder.
pub const FILE_PROPERTY: &str = "sample_data";

/// The property that says the built application shows the sample rows too.
pub const SHIP_PROPERTY: &str = "ship_sample_data";

/// The property holding the shipped rows: one per line, cells separated by tabs.
pub const ROWS_PROPERTY: &str = "sample_rows";

/// The project folder [`write_generated`] writes to.
pub const FOLDER: &str = "sample-data";

/// The most rows read from a file.
pub const MAX_ROWS: usize = 200;

/// The most characters kept of one cell.
pub const MAX_CELL: usize = 200;

/// The largest file read, in bytes.
pub const MAX_BYTES: u64 = 1 << 20;

/// How many rows [`write_generated`] writes.
pub const GENERATED_ROWS: usize = 8;

/// The column of a generated file for a list view, which has none of its own.
const LIST_COLUMN: &str = "Item";

/// What a sample-data file holds.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sample {
    /// The column titles of the file; empty when the file names none.
    pub header: Vec<String>,
    /// The rows, each a list of cells.
    pub rows: Vec<Vec<String>>,
}

/// Returns whether widgets of a type can show sample data.
///
/// # Arguments
///
/// * `type_name` - The registered type name.
///
/// # Returns
///
/// `true` for the list view and the table view.
pub fn supports(type_name: &str) -> bool {
    matches!(type_name, "pushrod.list_view" | "pushrod.table_view")
}

/// Returns an object's text property.
///
/// # Arguments
///
/// * `record` - The object.
/// * `name` - The property name.
///
/// # Returns
///
/// The text, or `None` when the object has no such text property.
fn text_of<'a>(record: &'a ObjectRecord, name: &str) -> Option<&'a str> {
    record
        .properties
        .iter()
        .find_map(|property| match property {
            Stored::Named {
                name: n,
                value: FormValue::Text(text),
            } if n == name => Some(text.as_str()),
            _ => None,
        })
}

/// Returns the sample-data file an object names.
///
/// # Arguments
///
/// * `record` - The object.
///
/// # Returns
///
/// The path relative to the project folder; empty when it names none.
pub fn file_of(record: &ObjectRecord) -> &str {
    text_of(record, FILE_PROPERTY).unwrap_or_default().trim()
}

/// Returns whether an object's sample rows are shipped in the application.
///
/// # Arguments
///
/// * `record` - The object.
///
/// # Returns
///
/// `true` if [`SHIP_PROPERTY`] is set.
pub fn ships(record: &ObjectRecord) -> bool {
    record.properties.iter().any(|property| {
        matches!(property, Stored::Named { name, value: FormValue::Bool(true) }
            if name == SHIP_PROPERTY)
    })
}

/// Turns a path typed by the user into a file inside the project folder.
///
/// # Arguments
///
/// * `root` - The project folder.
/// * `file` - The path, relative to it.
///
/// # Returns
///
/// The full path of the existing file.
///
/// # Errors
///
/// A message if the path is absolute or leaves the folder (also through a link), is not a
/// `.csv` or `.json` file, does not exist, or is larger than [`MAX_BYTES`].
pub fn resolve(root: &Path, file: &str) -> Result<PathBuf, String> {
    let relative = Path::new(file);

    if !relative
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err("the sample file must be inside the project folder".to_string());
    }

    if !matches!(extension(relative).as_str(), "csv" | "json") {
        return Err("the sample file must be a .csv or .json file".to_string());
    }

    let missing = |_| format!("{file}: no such file in the project folder");
    let path = root.join(relative).canonicalize().map_err(missing)?;
    let folder = root.canonicalize().map_err(missing)?;

    if !path.starts_with(folder) {
        return Err("the sample file must be inside the project folder".to_string());
    }

    let meta = fs::metadata(&path).map_err(missing)?;

    if !meta.is_file() || meta.len() > MAX_BYTES {
        return Err(format!("{file}: not a file of at most 1 MiB"));
    }

    Ok(path)
}

/// Returns a path's extension in lower case.
///
/// # Arguments
///
/// * `path` - The path.
///
/// # Returns
///
/// The extension, or an empty string.
fn extension(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Reads a sample-data file.
///
/// # Arguments
///
/// * `root` - The project folder.
/// * `file` - The path, relative to it.
///
/// # Returns
///
/// The header and at most [`MAX_ROWS`] rows.
///
/// # Errors
///
/// A message if [`resolve`] refuses the path, or the file cannot be read as UTF-8 CSV or JSON.
pub fn load(root: &Path, file: &str) -> Result<Sample, String> {
    let path = resolve(root, file)?;
    let text = fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut sample = if extension(&path) == "json" {
        parse_json(text).map_err(|e| format!("{file}: {e}"))?
    } else {
        let mut records = parse_csv(text).into_iter();

        Sample {
            header: records.next().unwrap_or_default(),
            rows: records.collect(),
        }
    };

    sample.rows.truncate(MAX_ROWS);

    for cell in sample.rows.iter_mut().flatten() {
        *cell = clean(cell);
    }

    Ok(sample)
}

/// Makes a cell fit on one line: tabs and line breaks become spaces, and it is cut at
/// [`MAX_CELL`] characters.
///
/// # Arguments
///
/// * `cell` - The cell.
///
/// # Returns
///
/// The cleaned cell.
fn clean(cell: &str) -> String {
    cell.chars()
        .take(MAX_CELL)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Splits CSV text into records (RFC 4180: quoted fields may hold commas, line breaks, and
/// doubled quotes).  Blank lines are skipped.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The records, each a list of fields.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            '"' if quoted => quoted = false,
            '"' if field.is_empty() => quoted = true,
            ',' if !quoted => record.push(std::mem::take(&mut field)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                record.push(std::mem::take(&mut field));
                records.push(std::mem::take(&mut record));
            }
            other => field.push(other),
        }
    }

    record.push(field);
    records.push(record);
    records.retain(|r| r.len() > 1 || !r[0].is_empty());
    records
}

/// Reads JSON sample data: an array of objects, of arrays, or of plain values.
///
/// # Arguments
///
/// * `text` - The text.
///
/// # Returns
///
/// The sample; for objects, the header is every key, in the order first met.
///
/// # Errors
///
/// A message if the text is not JSON or its top level is not an array.
fn parse_json(text: &str) -> Result<Sample, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let Value::Array(items) = value else {
        return Err("the top level must be an array of rows".to_string());
    };
    let shown = |value: &Value| match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    };
    let mut header: Vec<String> = Vec::new();

    for key in items
        .iter()
        .filter_map(Value::as_object)
        .flat_map(|o| o.keys())
    {
        if !header.contains(key) {
            header.push(key.clone());
        }
    }

    let rows = items
        .iter()
        .take(MAX_ROWS)
        .map(|item| match item {
            Value::Object(object) => header
                .iter()
                .map(|key| object.get(key).map(&shown).unwrap_or_default())
                .collect(),
            Value::Array(cells) => cells.iter().map(&shown).collect(),
            other => vec![shown(other)],
        })
        .collect();

    Ok(Sample { header, rows })
}

/// Puts a sample's cells in the order of a table's columns.
///
/// # Arguments
///
/// * `sample` - The file's contents.
/// * `columns` - The table's column titles.
///
/// # Returns
///
/// The rows.  When the header names every column (ignoring case), each cell is matched by
/// title; otherwise the rows are returned as they are, matched by position.
pub fn rows_for(sample: &Sample, columns: &[String]) -> Vec<Vec<String>> {
    let order: Option<Vec<usize>> = columns
        .iter()
        .map(|title| {
            sample
                .header
                .iter()
                .position(|h| h.trim().eq_ignore_ascii_case(title))
        })
        .collect();

    match order {
        Some(order) if !order.is_empty() => sample
            .rows
            .iter()
            .map(|row| {
                order
                    .iter()
                    .map(|&at| row.get(at).cloned().unwrap_or_default())
                    .collect()
            })
            .collect(),
        _ => sample.rows.clone(),
    }
}

/// Returns the column titles an object's table has.
///
/// # Arguments
///
/// * `record` - The object.
///
/// # Returns
///
/// The titles of a table view; none for any other type.
fn columns_of(record: &ObjectRecord) -> Vec<String> {
    if record.type_name != "pushrod.table_view" {
        return Vec::new();
    }

    column_titles(text_of(record, "columns").unwrap_or(DEFAULT_TABLE_COLUMNS))
}

/// Fills a list view or table view on the design surface with an object's sample rows.  With no
/// file, a list shows its own `items` again and a table is emptied.  Other widgets are left
/// alone.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `id` - The widget.
/// * `record` - Its object.
/// * `root` - The project folder.
///
/// # Returns
///
/// `Ok` once done.
///
/// # Errors
///
/// The message of [`load`]; the widget is then left with no sample rows.
pub fn fill_widget(
    cache: &mut WidgetCache,
    id: WidgetId,
    record: &ObjectRecord,
    root: &Path,
) -> Result<(), String> {
    if !supports(&record.type_name) {
        return Ok(());
    }

    let file = file_of(record);
    let loaded = (!file.is_empty()).then(|| load(root, file)).transpose();
    let (sample, result) = match loaded {
        Ok(sample) => (sample, Ok(())),
        Err(error) => (None, Err(error)),
    };
    let columns = columns_of(record);
    let rows = sample.map(|sample| rows_for(&sample, &columns));

    if let Some(table) = cache.get_as_mut::<TableView>(id) {
        if let Some(model) = table.model_mut::<VecTable>() {
            model.reset(rows.unwrap_or_default());
        }

        table.apply_change(ModelChange::Reset);
    } else if let Some(list) = cache.get_as_mut::<ListView>(id) {
        let items: Vec<String> = match rows {
            Some(rows) => rows
                .into_iter()
                .map(|row| row.into_iter().next().unwrap_or_default())
                .collect(),
            None => text_of(record, "items")
                .unwrap_or_default()
                .lines()
                .filter(|line| !line.is_empty())
                .map(String::from)
                .collect(),
        };

        if let Some(model) = list.model_mut::<VecModel>() {
            model.reset(items);
        }

        list.apply_change(ModelChange::Reset);
    }

    result
}

/// Fills every list and table of a form just built on the design surface that names a sample
/// file.
///
/// # Arguments
///
/// * `cache` - The widget cache.
/// * `file` - The resource file.
/// * `form` - The built form.
/// * `root` - The project folder.
///
/// # Returns
///
/// Why any file could not be read; empty when all could.
pub fn fill_form(
    cache: &mut WidgetCache,
    file: &FormFile,
    form: &FormHandle,
    root: &Path,
) -> Vec<String> {
    file.objects
        .iter()
        .enumerate()
        .filter(|(_, record)| !file_of(record).is_empty())
        .filter_map(|(number, record)| {
            let id = form.id(u32::try_from(number).ok()?)?;

            fill_widget(cache, id, record, root).err()
        })
        .collect()
}

/// Copies an object's sample rows into [`ROWS_PROPERTY`] when they are shipped, and removes
/// that property when they are not.
///
/// # Arguments
///
/// * `record` - The object.
/// * `root` - The project folder.
///
/// # Returns
///
/// `Ok` once done.
///
/// # Errors
///
/// The message of [`load`]; rows copied earlier are then kept.
pub fn sync_object(record: &mut ObjectRecord, root: &Path) -> Result<(), String> {
    let file = file_of(record).to_string();
    let rows = if ships(record) && !file.is_empty() {
        let sample = load(root, &file)?;
        let lines: Vec<String> = rows_for(&sample, &columns_of(record))
            .iter()
            .map(|row| row.join("\t"))
            .collect();

        Some(lines.join("\n"))
    } else {
        None
    };

    record
        .properties
        .retain(|p| !matches!(p, Stored::Named { name, .. } if name == ROWS_PROPERTY));

    if let Some(rows) = rows {
        record
            .properties
            .push(Stored::named(ROWS_PROPERTY, FormValue::Text(rows)));
    }

    Ok(())
}

/// Brings the shipped rows of every object up to date with their files, as **Save** does.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The project folder.
///
/// # Returns
///
/// Why any file could not be read; empty when all could.
pub fn sync_shipped(file: &mut FormFile, root: &Path) -> Vec<String> {
    file.objects
        .iter_mut()
        .filter(|record| supports(&record.type_name))
        .filter_map(|record| sync_object(record, root).err())
        .collect()
}

/// Returns whether [`sync_shipped`] would change the resource file: shipped rows that no longer
/// match their files.  **Run** saves first when they do.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `root` - The project folder.
///
/// # Returns
///
/// `true` if any object's shipped rows are out of date.  A file that cannot be read changes
/// nothing, as its earlier rows are kept.
pub fn shipped_is_stale(file: &FormFile, root: &Path) -> bool {
    let mut synced = file.clone();

    sync_shipped(&mut synced, root);
    synced != *file
}

/// Returns a fictional value for a cell, chosen by what its column's title suggests.
///
/// # Arguments
///
/// * `title` - The column title.
/// * `row` - The row, from `0`.
///
/// # Returns
///
/// A placeholder such as `Jane Doe`, `jane.doe@example.com`, or `555-0100`.
fn placeholder(title: &str, row: usize) -> String {
    let lower = title.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
    let number = row + 1;
    let person = match row {
        0 => "Jane Doe".to_string(),
        1 => "John Doe".to_string(),
        _ => format!("Customer {number}"),
    };

    if has(&["mail"]) {
        let local = person.to_ascii_lowercase();
        let local = if row < 2 {
            local.replace(' ', ".")
        } else {
            local.replace(' ', "")
        };

        format!("{local}@example.com")
    } else if has(&["phone"]) {
        format!("555-01{:02}", row % 100)
    } else if has(&["city", "town", "place"]) {
        ["Springfield", "Anytown"][row % 2].to_string()
    } else if has(&["file"]) {
        format!("report-{number}.txt")
    } else if has(&["name", "person", "customer", "contact", "owner"]) {
        person
    } else if has(&["date"]) {
        format!("2026-01-{:02}", row % 28 + 1)
    } else if has(&["amount", "price", "total", "cost"]) {
        format!("{}.00", number * 25)
    } else if lower
        // Whole words only: `Country`, `Paid`, and `Message` are not numbers.
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| matches!(w, "qty" | "quantity" | "count" | "number" | "id" | "age"))
    {
        number.to_string()
    } else {
        format!("{title} {number}")
    }
}

/// Makes the text of a CSV sample file of fictional values.
///
/// # Arguments
///
/// * `columns` - The column titles, which become the header.
/// * `rows` - How many rows.
///
/// # Returns
///
/// The CSV text.
pub fn generate(columns: &[String], rows: usize) -> String {
    let field = |text: &str| {
        if text.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", text.replace('"', "\"\""))
        } else {
            text.to_string()
        }
    };
    let line =
        |cells: Vec<String>| cells.iter().map(|c| field(c)).collect::<Vec<_>>().join(",") + "\n";
    let mut text = line(columns.to_vec());

    for row in 0..rows {
        text.push_str(&line(columns.iter().map(|c| placeholder(c, row)).collect()));
    }

    text
}

/// Writes a new generated sample file for an object into [`FOLDER`].  An existing file is never
/// overwritten: a number is added to the name.
///
/// # Arguments
///
/// * `root` - The project folder.
/// * `name` - The widget's name, which names the file.
/// * `record` - Its object, whose columns the file gets.
///
/// # Returns
///
/// The new file's path relative to the project folder, with `/` between its parts.
///
/// # Errors
///
/// A message if the folder or file cannot be written, or the folder is a link out of the
/// project.
pub fn write_generated(root: &Path, name: &str, record: &ObjectRecord) -> Result<String, String> {
    let mut columns = columns_of(record);

    if columns.is_empty() {
        columns.push(LIST_COLUMN.to_string());
    }

    let stem: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>()
        .to_ascii_lowercase();
    let stem = if stem.is_empty() { "sample" } else { &stem };
    let folder = root.join(FOLDER);
    let failed = |e: std::io::Error| format!("{FOLDER}: {e}");

    fs::create_dir_all(&folder).map_err(failed)?;

    if !folder
        .canonicalize()
        .map_err(failed)?
        .starts_with(root.canonicalize().map_err(failed)?)
    {
        return Err(format!("{FOLDER}: it leads out of the project folder"));
    }

    for number in 1..1000 {
        let file = if number == 1 {
            format!("{stem}.csv")
        } else {
            format!("{stem}_{number}.csv")
        };

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(&file))
        {
            Ok(mut out) => {
                out.write_all(generate(&columns, GENERATED_ROWS).as_bytes())
                    .map_err(failed)?;
                return Ok(format!("{FOLDER}/{file}"));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(failed(e)),
        }
    }

    Err(format!("{FOLDER}: too many files named {stem}"))
}
