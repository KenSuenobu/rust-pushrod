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

//! What an application normally imports from the standard widgets:
//! `use pushrod_widgets::prelude::*;`.
//!
//! ```rust
//! use pushrod_widgets::prelude::*;
//!
//! let _ = (Button::new("OK").at(20, 60), Text::new("Hello"), Frame::new(), Panel::new());
//! ```

pub use crate::alert::{Alert, AlertExt, AlertHandle, AlertKind, AlertParts};
pub use crate::boxed_label::BoxedLabel;
pub use crate::button::Button;
pub use crate::check_box::CheckBox;
pub use crate::choice_button::{ChoiceButton, ChoiceButtonParts, ChoiceMode};
pub use crate::combo_box::{ComboBox, ComboBoxParts};
pub use crate::container::{Container, ContainerParts, ContentSize, ScrollBars};
pub use crate::custom_paint::CustomPaint;
pub use crate::expander::Expander;
pub use crate::file_chooser::{
    FileChooser, FileChooserExt, FileChooserHandle, FileChooserMode, FileChooserParts,
};
pub use crate::frame::Frame;
pub use crate::glyph_button::GlyphButton;
pub use crate::group_box::GroupBox;
pub use crate::icon_widget::IconWidget;
pub use crate::image_button::{ImageButton, ImageButtonParts, ImagePosition};
pub use crate::image_widget::{FitMode, ImageWidget};
pub use crate::link_label::LinkLabel;
pub use crate::list_view::{
    ListModel, ListView, ListViewParts, ModelChange, RowStyle, SelectionMode, VecModel,
};
pub use crate::menu::{Menu, MenuBar, MenuBarParts, MenuItem, MenuItemKind, MenuParts};
pub use crate::message_bar::{MessageBar, MessageBarParts};
pub use crate::panel::Panel;
pub use crate::progress_bar::ProgressBar;
pub use crate::radio_button::{RadioButton, RadioGroup};
pub use crate::scroll_bar::{ScrollBar, ScrollBarParts};
pub use crate::separator::Separator;
pub use crate::slider::Slider;
pub use crate::spin_box::{SpinBox, SpinBoxParts};
pub use crate::spinner::Spinner;
pub use crate::split_view::sizing::Pane;
pub use crate::split_view::{SplitDirection, SplitView, SplitViewParts};
pub use crate::status_bar::{StatusBar, StatusBarParts};
pub use crate::switch::Switch;
pub use crate::tab_view::{TabView, TabViewParts};
pub use crate::table_view::{
    ColumnResized, SortChanged, TableColumn, TableModel, TableView, TableViewParts, VecTable,
};
pub use crate::text::Text;
pub use crate::text_area::{TextArea, TextPosition};
pub use crate::text_field::validate::{Mask, Validator, Validity};
pub use crate::text_field::{Accessory, IntegerField, NumberField, TextField};
pub use crate::toolbar::{ToolButtonStyle, Toolbar, ToolbarParts};
pub use crate::tooltip::{Tooltip, TooltipExt};
pub use crate::validation_summary::ValidationSummary;
