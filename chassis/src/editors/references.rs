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

//! # Widget properties that refer to resources
//!
//! A widget's property can hold a value or refer to a resource by ID: a string
//! ([`FormValue::String`]), an image ([`FormValue::ImageResource`]), or an icon
//! ([`FormValue::IconResource`]).  These functions set such a property and find the widgets that
//! refer to a resource, which is why it cannot be deleted.

use pushrod::form::{FormFile, FormValue, Property, SymbolKind};

use crate::project::resources::ResourceError;

/// Sets a named property of a widget, replacing any earlier value.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
/// * `property` - The property's name.
/// * `value` - The value.
///
/// # Returns
///
/// `Ok(())` once set.
///
/// # Errors
///
/// A [`ResourceError`] if there is no such widget.
pub fn set_property(
    file: &mut FormFile,
    object: u32,
    property: &str,
    value: FormValue,
) -> Result<(), ResourceError> {
    let record = file
        .objects
        .get_mut(object as usize)
        .ok_or_else(|| ResourceError(format!("There is no widget {object}")))?;

    record
        .properties
        .retain(|p| !matches!(p, Property::Named { name, .. } if name == property));
    record.properties.push(Property::named(property, value));
    Ok(())
}

/// Returns the widgets with a property whose value matches.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `uses` - Whether a property's value is a use, such as `FormValue::String(3)`.
///
/// # Returns
///
/// One description per matching property, such as `widget OK_BUTTON (text)`; a widget without
/// an ID name is `widget 3 (text)`.  Empty when none matches.
pub fn widgets_using(file: &FormFile, uses: impl Fn(&FormValue) -> bool) -> Vec<String> {
    file.objects
        .iter()
        .enumerate()
        .flat_map(|(number, object)| {
            let widget = widget_name(file, number as u32);
            let uses = &uses;

            object.properties.iter().filter_map(move |p| match p {
                Property::Named { name, value } if uses(value) => {
                    Some(format!("widget {widget} ({name})"))
                }
                _ => None,
            })
        })
        .collect()
}

/// Returns a widget's ID name, or its object number when it has none.
///
/// # Arguments
///
/// * `file` - The resource file.
/// * `object` - The widget's object number.
///
/// # Returns
///
/// The name, such as `OK_BUTTON`, or the number, such as `3`.
pub fn widget_name(file: &FormFile, object: u32) -> String {
    file.symbols
        .iter()
        .find(|s| s.kind == SymbolKind::Id && s.id == object)
        .map_or_else(|| object.to_string(), |s| s.name.clone())
}
