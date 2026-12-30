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

//! The page table: every page of the Showcase, with the form that holds its widgets.
//!
//! A page is a form of `showcase.prsc` plus one entry in [`PAGES`].  The entry names the
//! form's handler module under `src/forms/`, the wiring Chassis generated for it, and the
//! [`Hooks`] the page needs for what no single widget's handler can do.

use crate::app::{AppState, ShowcaseUi};
use crate::forms;
use crate::generated::{self, ids};
use pushrod::engine::Engine;
use pushrod::event::Event;
use pushrod::form::FormHandle;
use pushrod::resource::FormId;

/// The heading a page is listed under in the page list.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Text, focus, dialogs: what is not a widget.
    Core,
    /// The widgets in `pushrod-widgets`.
    Standard,
    /// Row, column, and form layouts.
    Layouts,
    /// Forms and resources.
    Forms,
}

impl Group {
    /// Every group, in the order the page list shows them.
    pub const ALL: [Group; 4] = [Group::Core, Group::Standard, Group::Layouts, Group::Forms];

    /// Returns the heading shown in the page list.
    ///
    /// # Returns
    ///
    /// The group's title.
    pub fn title(self) -> &'static str {
        match self {
            Group::Core => "Core",
            Group::Standard => "Standard widgets",
            Group::Layouts => "Layouts",
            Group::Forms => "Forms and resources",
        }
    }
}

/// What a page does beyond its widgets' own handlers.  Each is a function of the page's handler
/// module, named as the field is.
#[derive(Debug, Copy, Clone)]
pub struct Hooks {
    /// Runs once, after the page's form is loaded and wired: replaces the form's host panels
    /// with the widgets a form file cannot hold, and registers what needs the [`Engine`].
    pub setup: Option<fn(&mut Engine<AppState>, &mut AppState, &FormHandle)>,
    /// Receives every event while the page is showing: engine events, and the events of the
    /// widgets `setup` built.
    pub event: Option<fn(&mut AppState, &mut ShowcaseUi<'_>, &Event)>,
    /// Runs when the page is shown.
    pub enter: Option<fn(&mut AppState, &mut ShowcaseUi<'_>)>,
    /// Runs just before the page goes back to the shelf, so it can give back what it changed
    /// for the whole window.
    pub leave: Option<fn(&mut AppState, &mut ShowcaseUi<'_>)>,
}

impl Hooks {
    /// No hooks: the page is its form and its handlers.
    pub const NONE: Hooks = Hooks {
        setup: None,
        event: None,
        enter: None,
        leave: None,
    };
}

/// One page of the Showcase.
#[derive(Debug, Copy, Clone)]
pub struct PageInfo {
    /// The page's name: the button label in the page list, and the key the last page is
    /// remembered by.  Names are unique.
    pub name: &'static str,
    /// The group the page is listed under.
    pub group: Group,
    /// The one-line description shown under the page's title.  Search matches it too.
    pub description: &'static str,
    /// The registered widget types (for example `"pushrod.button"`) the page demonstrates.
    pub widget_types: &'static [&'static str],
    /// The form that holds the page's widgets.
    pub form: FormId,
    /// The page's handler file, for the source view.
    pub source: &'static str,
    /// The wiring Chassis generated from the handler file.
    pub wire: fn(&mut Engine<AppState>, &FormHandle),
    /// What the page does beyond its handlers.
    pub hooks: Hooks,
}

/// Builds a [`PageInfo`]: the handler module, its generated wiring module, the form's ID
/// constant, the name, the group, the widget types, the description, and then the names of the
/// [`Hooks`] the module defines.
macro_rules! page {
    (
        $module:ident,
        $wiring:ident,
        $form:ident,
        $name:expr,
        $group:ident,
        $types:expr,
        $description:expr
        $(, $hook:ident)*
    ) => {
        PageInfo {
            name: $name,
            group: Group::$group,
            description: $description,
            widget_types: &$types,
            form: ids::forms::$form,
            source: include_str!(concat!("forms/", stringify!($module), ".rs")),
            wire: generated::$wiring::wire,
            hooks: Hooks {
                $($hook: Some(forms::$module::$hook),)*
                ..Hooks::NONE
            },
        }
    };
}

/// Every page, in the order the page list shows them within each group.
pub static PAGES: &[PageInfo] = &[
    page!(
        text_page,
        text_page_wiring,
        TEXT_PAGE,
        "Text",
        Core,
        ["pushrod.text"],
        "Static text: justification, truncation, wrapping, and copyable text.",
        setup
    ),
    page!(
        appearance_page,
        appearance_page_wiring,
        APPEARANCE_PAGE,
        "Appearance",
        Core,
        [],
        "Per-state appearance: normal, hovered, pressed, focused, checked, and disabled.",
        setup
    ),
    page!(
        focus_and_tab_page,
        focus_and_tab_page_wiring,
        FOCUS_AND_TAB_PAGE,
        "Focus and Tab",
        Core,
        [],
        "Keyboard focus: Tab and Shift-Tab move, Space and Return press, Escape presses Cancel.",
        setup,
        event,
        leave
    ),
    page!(
        layers_page,
        layers_page_wiring,
        LAYERS_PAGE,
        "Layers",
        Core,
        [],
        "Cache hints decide which widgets keep a texture of their own.",
        setup,
        event
    ),
    page!(
        sdl_canvas_page,
        sdl_canvas_page_wiring,
        SDL_CANVAS_PAGE,
        "SDL Canvas",
        Core,
        [],
        "Draw with the SDL renderer inside a widget, on demand or on every frame.",
        setup
    ),
    page!(
        gpu_canvas_page,
        gpu_canvas_page_wiring,
        GPU_CANVAS_PAGE,
        "GPU Canvas",
        Core,
        [],
        "Render 3D with SDL3's GPU API inside a widget, under and beside other widgets.",
        setup
    ),
    page!(
        gl_canvas_page,
        gl_canvas_page_wiring,
        GL_CANVAS_PAGE,
        "GL Canvas",
        Core,
        [],
        "Render 3D with OpenGL offscreen on SDL2, copied into a widget under and beside others.",
        setup
    ),
    page!(
        pointer_shapes_page,
        pointer_shapes_page_wiring,
        POINTER_SHAPES_PAGE,
        "Pointer Shapes",
        Core,
        [],
        "Pushrod draws its own pointer set; widgets pick a shape per region, drags show copy or no-drop, and busy states show wait or progress.",
        setup,
        event,
        leave
    ),
    page!(
        meshes_page,
        meshes_page_wiring,
        MESHES_PAGE,
        "Meshes",
        Core,
        [],
        "Triangles with blended colors and a texture, as libraries such as egui draw them.",
        setup
    ),
    page!(
        egui_page,
        egui_page_wiring,
        EGUI_PAGE,
        "egui",
        Core,
        [],
        "An egui panel inside a Pushrod widget, with text input, the clipboard, and an egui window.",
        setup,
        event
    ),
    page!(
        dialogs_and_alerts_page,
        dialogs_and_alerts_page_wiring,
        DIALOGS_AND_ALERTS_PAGE,
        "Dialogs and Alerts",
        Core,
        [],
        "Modal alerts: the window behind goes inert until a button, Return, or Escape closes it."
    ),
    page!(
        localization_page,
        localization_page_wiring,
        LOCALIZATION_PAGE,
        "Localization",
        Core,
        [],
        "Numbers, dates, the first day of the week, and Pushrod's own text follow the locale.",
        setup,
        event,
        enter
    ),
    page!(
        gestures_page,
        gestures_page_wiring,
        GESTURES_PAGE,
        "Gestures",
        Core,
        [],
        "Pinch to zoom around the pinch center; flick a list and it coasts, then slows.",
        setup,
        event,
        leave
    ),
    page!(
        system_preferences_page,
        system_preferences_page_wiring,
        SYSTEM_PREFERENCES_PAGE,
        "System Preferences",
        Core,
        [],
        "The system's high contrast, reduced motion, text size, and dark mode; each can be ignored.",
        event,
        enter,
        leave
    ),
    page!(
        tray_icon_page,
        tray_icon_page_wiring,
        TRAY_ICON_PAGE,
        "Tray Icon",
        Core,
        [],
        "An icon in the system tray with Pushrod's own artwork at 1x and 2x, a status change, and a menu whose items run actions. SDL3 only.",
        event,
        leave
    ),
    page!(
        button_page,
        button_page_wiring,
        BUTTON_PAGE,
        "Button",
        Standard,
        ["pushrod.button"],
        "A push button: normal, disabled, default, cancel, and toggle."
    ),
    page!(
        check_box_page,
        check_box_page_wiring,
        CHECK_BOX_PAGE,
        "Check Box",
        Standard,
        ["pushrod.check_box"],
        "A box that is on, off, or in between."
    ),
    page!(
        choice_button_page,
        choice_button_page_wiring,
        CHOICE_BUTTON_PAGE,
        "Choice Button",
        Standard,
        [],
        "Pick one option from a pop-up list, or cycle through them with each click.",
        setup
    ),
    page!(
        combo_box_page,
        combo_box_page_wiring,
        COMBO_BOX_PAGE,
        "Combo Box",
        Standard,
        [],
        "Type any text, or pick a suggestion from the list; typing narrows the list.",
        setup
    ),
    page!(
        context_menu_page,
        context_menu_page_wiring,
        CONTEXT_MENU_PAGE,
        "Context Menu",
        Standard,
        [],
        "A menu that opens where you click: right-click a row, press and hold on a touch screen, or press the Menu key.",
        setup,
        event
    ),
    page!(
        radio_button_page,
        radio_button_page_wiring,
        RADIO_BUTTON_PAGE,
        "Radio Button",
        Standard,
        ["pushrod.radio_button"],
        "Choose exactly one of a few options."
    ),
    page!(
        progress_bar_page,
        progress_bar_page_wiring,
        PROGRESS_BAR_PAGE,
        "Progress Bar",
        Standard,
        ["pushrod.progress_bar"],
        "How far along a task is, or that it is busy.",
        setup
    ),
    page!(
        spinner_page,
        spinner_page_wiring,
        SPINNER_PAGE,
        "Spinner",
        Standard,
        ["pushrod.spinner"],
        "A compact busy indicator for waits of unknown length.",
        setup
    ),
    page!(
        separator_page,
        separator_page_wiring,
        SEPARATOR_PAGE,
        "Separator",
        Standard,
        ["pushrod.separator"],
        "A thin line that divides a window into areas."
    ),
    page!(
        group_box_page,
        group_box_page_wiring,
        GROUP_BOX_PAGE,
        "Group Box",
        Standard,
        ["pushrod.group_box"],
        "A titled frame that groups related widgets."
    ),
    page!(
        boxed_label_page,
        boxed_label_page_wiring,
        BOXED_LABEL_PAGE,
        "Boxed Label",
        Standard,
        ["pushrod.boxed_label"],
        "Text drawn inside a filled, bordered box."
    ),
    page!(
        frame_page,
        frame_page_wiring,
        FRAME_PAGE,
        "Frame",
        Standard,
        ["pushrod.frame"],
        "A filled rectangle with a border."
    ),
    page!(
        glyph_button_page,
        glyph_button_page_wiring,
        GLYPH_BUTTON_PAGE,
        "Glyph Button",
        Standard,
        ["pushrod.glyph_button"],
        "A small button that shows one character: normal, colored, disabled, on press, and arrows."
    ),
    page!(
        slider_page,
        slider_page_wiring,
        SLIDER_PAGE,
        "Slider",
        Standard,
        ["pushrod.slider"],
        "Pick a number by dragging a knob: steps, ticks, value text, vertical, and disabled.",
        setup
    ),
    page!(
        switch_page,
        switch_page_wiring,
        SWITCH_PAGE,
        "Switch",
        Standard,
        ["pushrod.switch"],
        "A sliding on/off toggle for settings that apply at once."
    ),
    page!(
        message_bar_page,
        message_bar_page_wiring,
        MESSAGE_BAR_PAGE,
        "Message Bar",
        Standard,
        [],
        "A banner for a message that does not block the window: an icon, text, action buttons, and a close box; it slides open and closed.",
        setup
    ),
    page!(
        spin_box_page,
        spin_box_page_wiring,
        SPIN_BOX_PAGE,
        "Spin Box",
        Standard,
        ["pushrod.spin_box"],
        "Adjust a number with arrows, keys, or the wheel; typed values clamp to the range, and expression fields work out a typed calculation.",
        setup
    ),
    page!(
        table_view_page,
        table_view_page_wiring,
        TABLE_VIEW_PAGE,
        "Table View",
        Standard,
        ["pushrod.table_view"],
        "Rows with several fields: click a header to sort, drag its edge to resize.",
        setup
    ),
    page!(
        list_view_page,
        list_view_page_wiring,
        LIST_VIEW_PAGE,
        "List View",
        Standard,
        ["pushrod.list_view"],
        "A scrolling list of rows: single and multiple selection, an empty list, the keyboard.",
        setup
    ),
    page!(
        tab_view_page,
        tab_view_page_wiring,
        TAB_VIEW_PAGE,
        "Tab View",
        Standard,
        ["pushrod.tab_view"],
        "Pages behind a strip of tabs: click a tab, or press Left and Right on a focused tab.",
        setup
    ),
    page!(
        scroll_bar_page,
        scroll_bar_page_wiring,
        SCROLL_BAR_PAGE,
        "Scroll Bar",
        Standard,
        ["pushrod.scroll_bar"],
        "Drag the thumb, press an arrow for one step, or press the track for one page."
    ),
    page!(
        expander_page,
        expander_page_wiring,
        EXPANDER_PAGE,
        "Expander",
        Standard,
        [],
        "A titled section that shows or hides its contents; click the header, press Space, or use Alt+A.",
        setup
    ),
    page!(
        menu_bar_and_menus_page,
        menu_bar_and_menus_page_wiring,
        MENU_BAR_AND_MENUS_PAGE,
        "Menu Bar and Menus",
        Standard,
        [],
        "A menu bar with drop-down menus drawn by Pushrod: click a title or press Alt+F, then choose with the mouse or the keys.",
        setup
    ),
    page!(
        image_button_page,
        image_button_page_wiring,
        IMAGE_BUTTON_PAGE,
        "Image Button",
        Standard,
        ["pushrod.image_button"],
        "A button that shows a picture: alone, or left of, right of, above, or below its label.",
        setup
    ),
    page!(
        link_label_page,
        link_label_page_wiring,
        LINK_LABEL_PAGE,
        "Link Label",
        Standard,
        ["pushrod.link_label"],
        "Underlined text in the link color: click, Return, or Space activates it, and a URL target opens the browser.",
        setup
    ),
    page!(
        image_page,
        image_page_wiring,
        IMAGE_PAGE,
        "Image",
        Standard,
        ["pushrod.image"],
        "A bitmap from a file: fit modes, clickable, and the box drawn for a missing file.",
        setup
    ),
    page!(
        panel_page,
        panel_page_wiring,
        PANEL_PAGE,
        "Panel",
        Standard,
        ["pushrod.panel"],
        "A plain surface that holds other widgets, here two panels side by side."
    ),
    page!(
        row_and_column_page,
        row_and_column_page_wiring,
        ROW_AND_COLUMN_PAGE,
        "Row and Column",
        Layouts,
        ["pushrod.spacer"],
        "Layouts place children left to right, or top to bottom; a spacer pushes them apart."
    ),
    page!(
        form_layout_page,
        form_layout_page_wiring,
        FORM_LAYOUT_PAGE,
        "Form Layout",
        Layouts,
        [],
        "Aligned label and field rows; drag the width slider to see them stack when narrow."
    ),
    page!(
        flow_layout_page,
        flow_layout_page_wiring,
        FLOW_LAYOUT_PAGE,
        "Flow Layout",
        Layouts,
        [],
        "Children wrap onto new rows; drag the width slider to see them reflow.",
        setup
    ),
    page!(
        grid_layout_page,
        grid_layout_page_wiring,
        GRID_LAYOUT_PAGE,
        "Grid Layout",
        Layouts,
        [],
        "A keypad in rows and columns; drag the slider to stretch the columns.",
        setup
    ),
    page!(
        right_to_left_layout_page,
        right_to_left_layout_page_wiring,
        RIGHT_TO_LEFT_LAYOUT_PAGE,
        "Right-to-left Layout",
        Layouts,
        [],
        "One form left to right and right to left: rows, labels, the scroll bar, menus, and dialog buttons mirror.",
        setup,
        leave
    ),
    page!(
        form_from_resource_file_page,
        form_from_resource_file_page_wiring,
        FORM_FROM_RESOURCE_FILE_PAGE,
        "Form from a Resource File",
        Forms,
        [],
        "A form loaded from a resource file by its typed ID, with its title found by StringId.",
        setup
    ),
    page!(
        form_validation_page,
        form_validation_page_wiring,
        FORM_VALIDATION_PAGE,
        "Form Validation",
        Forms,
        ["pushrod.validation_summary"],
        "Field errors when a field is left, a summary when OK is pressed, and OK off while invalid."
    ),
    page!(
        strings_and_images_by_id_page,
        strings_and_images_by_id_page_wiring,
        STRINGS_AND_IMAGES_BY_ID_PAGE,
        "Strings and Images by ID",
        Forms,
        [],
        "Strings and images from a resource file, looked up by typed ID or by name.",
        setup
    ),
    page!(
        image_list_and_icons_page,
        image_list_and_icons_page_wiring,
        IMAGE_LIST_AND_ICONS_PAGE,
        "Image List and Icons",
        Forms,
        [],
        "An image list loaded from a resource file supplies icons by name to a toolbar, a menu, buttons, and a tree; below, every icon of the bundled pushrod-icons set and its name.",
        setup
    ),
    page!(
        design_mode_page,
        design_mode_page_wiring,
        DESIGN_MODE_PAGE,
        "Design Mode",
        Forms,
        [],
        "Select, move, and resize a form's widgets without triggering them, with undo.",
        event,
        leave
    ),
    page!(
        text_field_page,
        text_field_page_wiring,
        TEXT_FIELD_PAGE,
        "Text Field",
        Forms,
        ["pushrod.text_field"],
        "A single-line field for typing text. Right-click for Cut, Copy, Paste, Delete and Select All. A paste is one edit: one TextChanged, one undo step. On X11 and Wayland, select to copy and middle-click to paste.",
        setup
    ),
    page!(
        text_area_page,
        text_area_page_wiring,
        TEXT_AREA_PAGE,
        "Text Area",
        Forms,
        [],
        "Multi-line text: notes to edit, and a read-only log written with append.",
        setup
    ),
    page!(
        status_bar_page,
        status_bar_page_wiring,
        STATUS_BAR_PAGE,
        "Status Bar",
        Standard,
        [],
        "A strip at the bottom of a window: a message area that can clear itself after a timeout, and permanent fields such as the cursor position.",
        setup
    ),
    page!(
        icon_page,
        icon_page_wiring,
        ICON_PAGE,
        "Icon",
        Standard,
        ["pushrod.icon"],
        "A picture with a caption: a click selects it (the caption inverts), a double-click or Return activates it.",
        setup
    ),
    page!(
        file_chooser_page,
        file_chooser_page_wiring,
        FILE_CHOOSER_PAGE,
        "File Chooser",
        Standard,
        [],
        "A modal Open or Save dialog drawn by Pushrod: browse folders, filter the list, and get the chosen path, or nothing on Cancel."
    ),
    page!(
        split_view_page,
        split_view_page_wiring,
        SPLIT_VIEW_PAGE,
        "Split View",
        Standard,
        [],
        "Panes with draggable dividers: drag to resize within each pane's limits, double-click to collapse the smaller pane.",
        setup,
        leave
    ),
    page!(
        toolbar_page,
        toolbar_page_wiring,
        TOOLBAR_PAGE,
        "Toolbar",
        Standard,
        [],
        "A row of tool buttons made from actions: Bold stays pressed, Paste is disabled, and a narrow toolbar moves what does not fit into a >> menu.",
        setup
    ),
    page!(
        tooltip_page,
        tooltip_page_wiring,
        TOOLTIP_PAGE,
        "Tooltip",
        Standard,
        [],
        "Short help shown after the pointer rests on a widget: rest on a button, then move to hide it."
    ),
    page!(
        badges_page,
        badges_page_wiring,
        BADGES_PAGE,
        "Badges",
        Standard,
        [],
        "A count, dot, or short word on the corner of a button or tab, or at the end of a row.",
        setup
    ),
    page!(
        themes_page,
        themes_page_wiring,
        THEMES_PAGE,
        "Themes",
        Standard,
        [],
        "The colors and metrics widgets draw with: the classic theme beside a custom one.",
        setup
    ),
    page!(
        skins_page,
        skins_page_wiring,
        SKINS_PAGE,
        "Skins",
        Standard,
        [],
        "Pictures in place of painting: the classic look beside a sample nine-slice skin.",
        setup
    ),
];

/// Lists the registered widget types that no page demonstrates.
///
/// # Arguments
///
/// * `types` - The type names a widget library registers.
///
/// # Returns
///
/// The types missing from every page's [`PageInfo::widget_types`], in the order given.
pub fn missing_pages<'a>(types: &[&'a str]) -> Vec<&'a str> {
    types
        .iter()
        .copied()
        .filter(|name| !PAGES.iter().any(|page| page.widget_types.contains(name)))
        .collect()
}
