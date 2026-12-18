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

//! The application: its state, and the code that loads the forms and shows a page.
//!
//! Every form of `showcase.prsc` is loaded once, when the window is built: the
//! `MainWindow` form fills the window, and each page's form waits on a hidden shelf until its
//! page is chosen.  Loading them at the start is what lets the generated wiring
//! (`generated::<form>_wiring::wire`) register every handler, because wiring needs the
//! [`Engine`], and a callback only has a [`Ui`].
//!
//! What a form file cannot hold (a scrolling container, a table, a menu bar, a custom-painted
//! widget) is a plain panel in the form, named `..._HOST`, that code replaces with the real
//! widget: see [`replace_host`].

use crate::event_log::{self, EventLog};
use crate::generated::{self, ids};
use crate::pages::{self, Group, PageInfo};
use crate::property_panel::{self, PageRoot, PickRequest, PropertyPanel};
use crate::settings;
use crate::source_view::{self, CopyState};
use pushrod::cache::WidgetCache;
use pushrod::color::{Color, FontStyle};
use pushrod::composite::TypedParts;
use pushrod::engine::{Engine, Ui};
use pushrod::error::{Error, Result};
use pushrod::event::Event;
use pushrod::font::Font;
use pushrod::form::{FormFile, FormHandle, FormIndex, FormValue, Property};
use pushrod::geometry::{Rect, Size, point, size};
use pushrod::layout::{Align, Alignment, ChildInfo, Layout, LayoutParams, Row, SizeHint};
use pushrod::registry::PropertyValue;
use pushrod::resource::Resources;
use pushrod::widget::{ROOT_WIDGET_ID, Widget, WidgetId};
use pushrod_widgets::button::Button;
use pushrod_widgets::container::{Container, ContentSize};
use pushrod_widgets::custom_paint::CustomPaint;
use pushrod_widgets::text::Text;
use pushrod_widgets::text_field::TextField;
use pushrod_widgets::tooltip::TooltipExt;
use std::collections::HashMap;
use std::path::PathBuf;

/// The resource file, built into the program.
pub const RESOURCES: &[u8] = include_bytes!("../showcase.prsc");

/// The window's starting width, in pixels.
pub const WINDOW_W: u32 = 1180;
/// The window's starting height, in pixels.
pub const WINDOW_H: u32 = 640;

/// The width of the page list, in pixels.
const LIST_W: u32 = 240;

/// The callback handle type handlers are called with.
pub type ShowcaseUi<'a> = Ui<'a, AppState>;

/// The `stretch` value that marks a child of the window as floating: a dialog that places itself
/// and must stay out of the window's row.
pub const FLOATING: u32 = u32::MAX;

/// The window's layout: a row for the main form, and no opinion about floating children.
///
/// A modal alert is added to the window and centers itself.  Left to a plain [`Row`] it would
/// join the row, so the alert is marked with [`FLOATING`] and this layout leaves it alone.
#[derive(Debug)]
struct WindowLayout {
    /// The row that places everything else.
    row: Row,
}

impl WindowLayout {
    /// Splits out the children the row places.
    ///
    /// # Arguments
    ///
    /// * `children` - Every visible child.
    ///
    /// # Returns
    ///
    /// The children that are not floating.
    fn placed(children: &[ChildInfo]) -> Vec<ChildInfo> {
        children
            .iter()
            .copied()
            .filter(|child| child.params.stretch != FLOATING)
            .collect()
    }
}

impl Layout for WindowLayout {
    /// Measures the children the row places.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children.
    /// * `available` - The window's size.
    ///
    /// # Returns
    ///
    /// The row's size hint.
    fn measure(&self, children: &[ChildInfo], available: Size) -> SizeHint {
        self.row.measure(&Self::placed(children), available)
    }

    /// Places the children the row places; a floating child keeps its position.
    ///
    /// # Arguments
    ///
    /// * `children` - The visible children, floating ones last (they are added last).
    /// * `bounds` - The window's area.
    ///
    /// # Returns
    ///
    /// One rectangle per placed child; floating children get none.
    fn arrange(&self, children: &[ChildInfo], bounds: Rect) -> Vec<Rect> {
        self.row.arrange(&Self::placed(children), bounds)
    }
}

/// The IDs of the main window's widgets that the code uses.
#[derive(Debug, Copy, Clone, Default)]
pub struct Shell {
    /// The search field.
    pub search: WidgetId,
    /// The content of the page list's scrolling container.
    pub list: WidgetId,
    /// The selected page's title.
    pub title: WidgetId,
    /// The selected page's one-line description.
    pub description: WidgetId,
    /// The **Source** toggle that swaps the page for its handler file.
    pub source: WidgetId,
    /// The **Copy** button, shown while the code is.
    pub copy: WidgetId,
    /// The content of the page area's scrolling container.
    pub page_area: WidgetId,
    /// The hidden widget the pages that are not showing wait on.
    pub shelf: WidgetId,
}

/// One page, loaded from its form.
#[derive(Debug, Clone)]
pub struct LoadedPage {
    /// The page's entry in [`pages::PAGES`].
    pub info: &'static PageInfo,
    /// The widgets its form created.
    pub form: FormHandle,
    /// The [`PageRoot`] the form's root sits in; it moves between the shelf and the page area.
    pub host: WidgetId,
}

/// The application's state, passed to every handler.
#[derive(Debug)]
pub struct AppState {
    /// The resource file the forms were loaded from.
    pub file: FormFile,
    /// The main window's widgets.
    pub shell: Shell,
    /// Every page, in the order of [`pages::PAGES`].
    pub pages: Vec<LoadedPage>,
    /// The widget each object of the resource file became, by object number.
    pub objects: HashMap<u32, WidgetId>,
    /// The widgets code built in place of a host panel, by the name the page gave them.
    pub built: HashMap<&'static str, WidgetId>,
    /// The page buttons now in the list, with the page index each one opens.
    pub buttons: Vec<(WidgetId, usize)>,
    /// The index of the selected page.
    pub selected: Option<usize>,
    /// The widget now in the page area: the selected page's host, or its source view.
    pub page_root: Option<WidgetId>,
    /// Where the last page is remembered, if anywhere.
    pub settings_path: Option<PathBuf>,
    /// The name of the page to open when the window first runs.
    pub start_page: Option<String>,
    /// Whether the first page has been opened.
    pub started: bool,
    /// The property panel and its selection.
    pub panel: PropertyPanel,
    /// The event log and its entries.
    pub log: EventLog,
    /// Whether the code of the page is shown instead of the page.
    pub showing_source: bool,
    /// What the pages keep between events.
    pub page_data: crate::page_data::PageData,
}

impl AppState {
    /// Returns the widget a form object became.
    ///
    /// # Arguments
    ///
    /// * `index` - A generated ID constant, such as `ids::slider_page::VOLUME`.
    ///
    /// # Returns
    ///
    /// The widget's ID, or `None` if the object's form is not loaded.
    pub fn widget(&self, index: FormIndex) -> Option<WidgetId> {
        self.objects.get(&index.0).copied()
    }

    /// Returns a widget that code built in place of a host panel.
    ///
    /// # Arguments
    ///
    /// * `name` - The name the page's `setup` function recorded it under.
    ///
    /// # Returns
    ///
    /// The widget's ID, or `None` if nothing was recorded under the name.
    pub fn built(&self, name: &str) -> Option<WidgetId> {
        self.built.get(name).copied()
    }

    /// Returns the root widget of a page's form.
    ///
    /// # Arguments
    ///
    /// * `name` - The page's name, as the page list shows it.
    ///
    /// # Returns
    ///
    /// The root's ID, or `None` if no page has the name.
    pub fn page_form_root(&self, name: &str) -> Option<WidgetId> {
        self.find_page(name)
            .and_then(|index| self.pages.get(index))
            .map(|page| page.form.root())
    }

    /// Returns the index of the page with a name.
    ///
    /// # Arguments
    ///
    /// * `name` - The page's name, as the page list shows it.
    ///
    /// # Returns
    ///
    /// The index into [`AppState::pages`], or `None` if no page has the name.
    pub fn find_page(&self, name: &str) -> Option<usize> {
        self.pages.iter().position(|page| page.info.name == name)
    }

    /// Returns whether a page is the one now showing (and not its source).
    ///
    /// # Arguments
    ///
    /// * `name` - The page's name.
    ///
    /// # Returns
    ///
    /// `true` if the page is selected and its widgets are in the page area.
    pub fn showing(&self, name: &str) -> bool {
        !self.showing_source
            && self
                .selected
                .and_then(|index| self.pages.get(index))
                .is_some_and(|page| page.info.name == name)
    }
}

/// Layout parameters that fill the slot in both directions.
///
/// # Arguments
///
/// * `stretch` - The share of the extra space.
///
/// # Returns
///
/// The parameters.
pub fn fill(stretch: u32) -> LayoutParams {
    LayoutParams {
        stretch,
        alignment: Alignment::new(Align::Fill, Align::Fill),
        ..LayoutParams::default()
    }
}

/// Layout parameters that fill the width and keep the height.
///
/// # Returns
///
/// The parameters.
pub fn fill_width() -> LayoutParams {
    LayoutParams {
        alignment: Alignment::new(Align::Fill, Align::Start),
        ..LayoutParams::default()
    }
}

/// Adds a panel with a layout and layout parameters.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `parent` - The panel's parent.
/// * `layout` - How the panel lays out its children.
/// * `params` - How the panel sits in its parent.
/// * `width` - The preferred width.
///
/// # Returns
///
/// The panel's ID.
pub fn add_panel(
    cache: &mut WidgetCache,
    parent: WidgetId,
    layout: Box<dyn Layout>,
    params: LayoutParams,
    width: u32,
) -> WidgetId {
    let id = cache.add_child(
        parent,
        Box::new(pushrod_widgets::panel::Panel::new().size(width, 100)),
    );

    if let Some(panel) = cache.get_mut(id) {
        panel.set_layout(layout);
        panel.set_layout_params(params);
    }

    id
}

/// Puts a widget where a form's host panel is, and removes the panel.
///
/// The widget takes the panel's place among its siblings, its origin, its size, its layout
/// parameters, and whether it is hidden, so the form decides where the widget goes and code
/// decides only what it is.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `host` - The host panel, usually from `form.widget(ids::<form>::..._HOST)`.
/// * `widget` - The widget to put in its place.
///
/// # Returns
///
/// The new widget's ID, or `None` (and nothing changes) if `host` does not exist or is the root.
pub fn replace_host(
    cache: &mut WidgetCache,
    host: WidgetId,
    mut widget: Box<dyn Widget>,
) -> Option<WidgetId> {
    let panel = cache.get(host)?;
    let parent = panel.get_parent();
    let index = cache.stacking_index(host)?;

    widget.set_origin(panel.get_origin());
    widget.set_size(panel.get_size());
    widget.set_layout_params(panel.layout_params());
    widget.set_hidden(panel.is_hidden());

    let id = cache.add_child(parent, widget);

    let _ = cache.remove(host);
    let _ = cache.set_stacking_index(id, index);

    Some(id)
}

/// Puts a widget where one of a form's host panels is: [`replace_host`] for a form's ID symbol.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `form` - The loaded form.
/// * `host` - The host panel's ID symbol, such as `ids::table_view_page::TABLE_HOST`.
/// * `widget` - The widget to put in its place.
///
/// # Returns
///
/// The new widget's ID, or `None` if the form has no such widget.
pub fn put<W: Widget + 'static>(
    cache: &mut WidgetCache,
    form: &FormHandle,
    host: FormIndex,
    widget: W,
) -> Option<WidgetId> {
    replace_host(cache, form.widget(host)?, Box::new(widget))
}

/// Keeps the window's layout from placing a widget that places itself: an alert or a file
/// chooser, which centers itself over the window.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `id` - The widget.
pub fn float(cache: &mut WidgetCache, id: WidgetId) {
    if let Some(widget) = cache.get_mut(id) {
        widget.set_layout_params(LayoutParams {
            stretch: FLOATING,
            ..LayoutParams::default()
        });
    }
}

/// Names a widget, so the engine remembers its state (a divider's position, the selected tab,
/// the column widths) between runs.  A form file does not hold a widget's name yet.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `id` - The widget.
/// * `name` - The name; unique in the window.
pub fn remember(cache: &mut WidgetCache, id: WidgetId, name: &str) {
    if let Some(widget) = cache.get_mut(id) {
        widget.set_name(Some(name));
    }
}

/// Changes a form's widget with the settings only its builder methods offer (a text's
/// justification, a text field's label), which a form file cannot hold.  The widget keeps its
/// ID, its place, and its handlers.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `id` - The widget.
/// * `spare` - Any widget of the same type; it stands in while the change runs, then is dropped.
/// * `change` - The builder calls, such as `|text| text.justify(TextJustify::Right)`.
///
/// # Returns
///
/// `true` if the widget exists and is a `T`.
pub fn rebuild<T: Widget>(
    cache: &mut WidgetCache,
    id: WidgetId,
    spare: T,
    change: impl FnOnce(T) -> T,
) -> bool {
    let Some(slot) = cache.get_as_mut::<T>(id) else {
        return false;
    };
    let widget = std::mem::replace(slot, spare);

    *slot = change(widget);
    slot.invalidate(pushrod::widget::Invalidation::Layout);

    true
}

/// Replaces a host panel with a scrolling container and returns the container's content.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `host` - The host panel.
/// * `mode` - How the content is sized.
///
/// # Returns
///
/// The ID of the container's content, or `None` if `host` does not exist.
pub fn replace_with_scroller(
    cache: &mut WidgetCache,
    host: WidgetId,
    mode: ContentSize,
) -> Option<WidgetId> {
    let extent = cache.get(host)?.get_size();
    let container = replace_host(
        cache,
        host,
        Box::new(Container::new(point(0, 0), extent, size(0, 0)).content_mode(mode)),
    )?;

    cache
        .get_as::<Container>(container)
        .map(|c| c.typed_parts().content)
}

/// Builds an error about the resource file.
///
/// # Arguments
///
/// * `message` - What is wrong.
///
/// # Returns
///
/// The error.
fn resource_error(message: impl Into<String>) -> Error {
    Error::form_file("showcase.prsc", message.into())
}

/// Finds a widget of a loaded form, or says which one is missing.
///
/// # Arguments
///
/// * `form` - The loaded form.
/// * `index` - The generated ID constant.
/// * `name` - The constant's name, for the error.
///
/// # Returns
///
/// The widget's ID.
///
/// # Errors
///
/// [`Error::FormFile`] if the form has no such object.
fn need(form: &FormHandle, index: FormIndex, name: &str) -> Result<WidgetId> {
    form.widget(index)
        .ok_or_else(|| resource_error(format!("{}: no widget {name}", form.name())))
}

/// Records which widget each object of a loaded form became.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `form` - The loaded form.
fn record_objects(state: &mut AppState, form: &FormHandle) {
    for number in 0..state.file.objects.len() as u32 {
        if let Some(id) = form.id(number) {
            state.objects.insert(number, id);
        }
    }
}

/// Loads the resource file's forms and builds the state that goes with them.
///
/// The first page opens on the first idle pass of the event loop.
///
/// # Arguments
///
/// * `engine` - The engine that owns the widget tree.
/// * `settings_path` - Where the last page is remembered; `None` to not remember it.
///
/// # Returns
///
/// The application state to run the engine with.
///
/// # Errors
///
/// [`Error::FormFile`] if the resource file is damaged, or a form or a widget the code needs is
/// missing from it.
pub fn build(engine: &mut Engine<AppState>, settings_path: Option<PathBuf>) -> Result<AppState> {
    let file = FormFile::from_bytes(RESOURCES).map_err(|e| resource_error(e.to_string()))?;

    // A form names its widgets by type, so the engine must know the standard ones.
    pushrod_widgets::register(engine.widget_registry());
    engine.set_resources(Resources::from_bytes(RESOURCES)?);

    if let Some(root) = engine.widgets().get_mut(ROOT_WIDGET_ID) {
        root.set_layout(Box::new(WindowLayout {
            row: Row::new().spacing(0),
        }));
    }

    let mut state = AppState {
        file,
        shell: Shell::default(),
        pages: Vec::new(),
        objects: HashMap::new(),
        built: HashMap::new(),
        buttons: Vec::new(),
        selected: None,
        page_root: None,
        start_page: settings_path.as_deref().and_then(settings::load_last_page),
        settings_path,
        started: false,
        panel: PropertyPanel::default(),
        log: EventLog::default(),
        showing_source: false,
        page_data: crate::page_data::PageData::default(),
    };

    // The main window: the form fills the window, and code fills its host panels.
    let main = engine.load_resource_form(ids::forms::MAIN_WINDOW)?;

    record_objects(&mut state, &main);

    let cache = engine.widgets();

    if let Some(root) = cache.get_mut(main.root()) {
        root.set_layout_params(fill(1));
    }

    use ids::main_window as w;

    let list_host = need(&main, w::LIST_HOST, "LIST_HOST")?;
    let page_host = need(&main, w::PAGE_HOST, "PAGE_HOST")?;
    let copy_host = need(&main, w::COPY_HOST, "COPY_HOST")?;
    let list = replace_with_scroller(
        cache,
        list_host,
        ContentSize::FollowWidth { fit_height: true },
    )
    .ok_or_else(|| resource_error("MainWindow: LIST_HOST cannot be replaced"))?;

    if let Some(content) = cache.get_mut(list) {
        content.set_layout(Box::new(
            pushrod::layout::Column::new()
                .spacing(4)
                .margins(pushrod::layout::Margin::all(4)),
        ));
    }

    let page_area = replace_with_scroller(cache, page_host, ContentSize::FitChildren)
        .ok_or_else(|| resource_error("MainWindow: PAGE_HOST cannot be replaced"))?;
    let copy = replace_host(cache, copy_host, Box::new(source_view::copy_button()))
        .ok_or_else(|| resource_error("MainWindow: COPY_HOST cannot be replaced"))?;

    state.log = event_log::attach(cache, &main)?;
    state.panel = property_panel::attach(cache, &main)?;

    // The shelf: where the pages that are not showing wait, out of sight.
    let shelf = cache.add_child(ROOT_WIDGET_ID, Box::new(PageRoot::new(size(0, 0))));

    if let Some(widget) = cache.get_mut(shelf) {
        widget.set_hidden(true);
    }

    // A form file stores no fonts, and a text field's label is not a property: code sets them.
    let search = need(&main, w::SEARCH, "SEARCH")?;

    rebuild(cache, search, TextField::new(), |field| {
        field.with_label("Search")
    });

    let title = need(&main, w::TITLE, "TITLE")?;
    let heading = need(&main, w::PROPERTIES_TITLE, "PROPERTIES_TITLE")?;

    if let Some(text) = cache.get_as_mut::<Text>(title) {
        text.set_font(Font::new("", 20, FontStyle::BOLD));
    }

    if let Some(text) = cache.get_as_mut::<Text>(heading) {
        text.set_font(Font::new("", 16, FontStyle::NORMAL));
    }

    state.shell = Shell {
        search,
        list,
        title,
        description: need(&main, w::DESCRIPTION, "DESCRIPTION")?,
        source: need(&main, w::SOURCE, "SOURCE")?,
        copy,
        page_area,
        shelf,
    };

    generated::main_window_wiring::wire(engine, &main);

    // Every page: its form on the shelf, its handlers wired, and its host panels filled.
    for info in pages::PAGES {
        let form = engine.load_resource_form(info.form)?;

        record_objects(&mut state, &form);

        let cache = engine.widgets();
        let extent = cache
            .get(form.root())
            .map_or(size(0, 0), |root| root.get_size());
        let host = cache.add_child(shelf, Box::new(PageRoot::new(extent)));

        cache.reparent(form.root(), host)?;

        if let Some(root) = cache.get_mut(form.root()) {
            root.set_origin(point(0, 0));
        }

        (info.wire)(engine, &form);

        if let Some(setup) = info.hooks.setup {
            setup(engine, &mut state, &form);
        }

        state.pages.push(LoadedPage { info, form, host });
    }

    rebuild_list(engine.widgets(), &mut state, "");

    // Undo and Redo with their standard shortcuts, so text field edits can be undone by hand.
    engine.add_undo_actions();

    engine.on_idle(|state, ui| {
        if !state.started {
            state.started = true;

            let start = state
                .start_page
                .as_deref()
                .and_then(|name| state.find_page(name))
                .or_else(|| (!state.pages.is_empty()).then_some(0));

            if let Some(index) = start {
                select_page(state, ui, index);
            }
        }

        event_log::follow(state, ui);
    });

    engine.on_engine_event_filtered(&event_log::ENGINE_KINDS, |state, ui, event| {
        event_log::handle_engine(state, ui, event);
    });

    engine.on_custom::<PickRequest, _>(|state, ui, _source, request| {
        property_panel::pick(state, ui, request.id);
    });

    engine.on_event(|state, ui, event| {
        property_panel::handle(state, ui, event);
        event_log::handle(state, ui, event);

        // What the selected page handles that no single widget's handler can: engine events,
        // and the events of the widgets its code built.
        if !state.showing_source
            && let Some(hook) = state
                .selected
                .and_then(|index| state.pages.get(index))
                .and_then(|page| page.info.hooks.event)
        {
            hook(state, ui, event);
        }

        match event {
            // A toggle button reports `Toggled`, which the widget registry does not list for a
            // button, so Chassis cannot wire a handler to it: the Source toggle is answered here.
            Event::Toggled { id, checked } if *id == state.shell.source => {
                state.showing_source = *checked;

                if let Some(index) = state.selected {
                    select_page(state, ui, index);
                }
            }
            // Page buttons are toggles too (the selected one stays pressed).
            Event::Clicked { id, .. } | Event::Toggled { id, .. } => {
                if let Some(&(_, index)) = state.buttons.iter().find(|(button, _)| button == id) {
                    select_page(state, ui, index);
                }
            }
            _ => {}
        }
    });

    // Every page shows its widgets' tooltips.  Added last, so the window's own widgets keep
    // their places among the root's children.
    if let Err(error) = engine.enable_tooltips() {
        log::warn!("[app::build] Could not turn tooltips on: {error}");
    }

    Ok(state)
}

/// Returns the indexes of the pages of a group that match a search, in order.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `group` - The group.
/// * `query` - The text typed in the search field; case is ignored, and an empty query matches
///   every page.
///
/// # Returns
///
/// The indexes into [`AppState::pages`] of the pages whose name or description has the query.
pub fn matching(state: &AppState, group: Group, query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();

    state
        .pages
        .iter()
        .enumerate()
        .filter(|(_, page)| page.info.group == group)
        .filter(|(_, page)| {
            query.is_empty()
                || page.info.name.to_lowercase().contains(&query)
                || page.info.description.to_lowercase().contains(&query)
        })
        .map(|(index, _)| index)
        .collect()
}

/// Replaces the page list with the pages that match a search.
///
/// # Arguments
///
/// * `cache` - The widget tree.
/// * `state` - The application state; its button list is rebuilt.
/// * `query` - The text typed in the search field.
pub fn rebuild_list(cache: &mut WidgetCache, state: &mut AppState, query: &str) {
    for child in cache.children_of(state.shell.list).to_vec() {
        let _ = cache.remove(child);
    }

    state.buttons.clear();

    let heading = Font::new("", 13, FontStyle::BOLD);
    let mut shown = 0;

    for group in Group::ALL {
        let matches = matching(state, group, query);

        if matches.is_empty() {
            continue;
        }

        cache.add_child(
            state.shell.list,
            Box::new(
                Text::new(group.title())
                    .size(LIST_W - 24, 20)
                    .font(heading.clone()),
            ),
        );

        for index in matches {
            let name = state.pages[index].info.name;
            let mut button = Button::new(name).size(LIST_W - 24, 26).toggle();

            button.set_layout_params(fill_width());
            button.set_checked(state.selected == Some(index));

            let id = cache.add_child(state.shell.list, Box::new(button));

            state.buttons.push((id, index));
            shown += 1;
        }
    }

    if shown == 0 {
        let mut note = Text::new("No pages match.").size(LIST_W - 24, 20);

        note.set_font_color(Color::GRAY);
        cache.add_child(state.shell.list, Box::new(note));
    }
}

/// Filters the page list by the text in the search field.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
pub fn apply_filter(state: &mut AppState, ui: &mut ShowcaseUi<'_>) {
    let query = ui
        .get::<TextField>(state.shell.search)
        .map(|field| field.text())
        .unwrap_or_default();

    rebuild_list(ui.widgets(), state, &query);
}

/// Shows a page: puts the old page back on the shelf, moves the new one into the page area (or
/// shows its handler file, while **Source** is on), and remembers its name.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
/// * `index` - The page's index in [`AppState::pages`].
pub fn select_page(state: &mut AppState, ui: &mut ShowcaseUi<'_>, index: usize) {
    let Some(page) = state.pages.get(index).cloned() else {
        return;
    };

    property_panel::clear(state, ui);

    if let Some(old) = state.page_root.take() {
        let previous = state.selected.and_then(|i| state.pages.get(i)).cloned();

        match previous {
            // The old page goes back to the shelf, after it gives back what it changed.
            Some(previous) if previous.host == old => {
                if let Some(leave) = previous.info.hooks.leave {
                    leave(state, ui);
                }

                // The page's split positions, column widths, and tabs are remembered.
                if let Err(error) = ui.save_state() {
                    log::warn!("[app::select_page] Could not save the window state: {error}");
                }

                let _ = ui.widgets().reparent(old, state.shell.shelf);
            }
            // The old source view is thrown away.
            _ => {
                let _ = ui.widgets().remove(old);
            }
        }
    }

    let code = page.info.source;
    let root = if state.showing_source {
        source_view::add_code_view(ui.widgets(), state.shell.page_area, code)
    } else {
        let _ = ui.widgets().reparent(page.host, state.shell.page_area);

        // The remembered layout state of the page's named widgets is given back here.
        if let Err(error) = ui.restore_state() {
            log::warn!("[app::select_page] Could not restore the window state: {error}");
        }

        page.host
    };

    state.page_root = Some(root);
    state.selected = Some(index);

    if !state.showing_source
        && let Some(enter) = page.info.hooks.enter
    {
        enter(state, ui);
    }

    if let Some(text) = ui.get_mut::<Text>(state.shell.title) {
        text.set_text(page.info.name.to_string());
    }

    if let Some(text) = ui.get_mut::<Text>(state.shell.description) {
        text.set_text(page.info.description.to_string());
    }

    for (id, button_index) in &state.buttons {
        if let Some(button) = ui.get_mut::<Button>(*id) {
            button.set_checked(*button_index == index);
        }
    }

    if let Some(copy) = ui.get_mut::<CustomPaint<CopyState>>(state.shell.copy) {
        copy.set_data(CopyState {
            text: code.to_string(),
            copied: false,
        });
        copy.set_hidden(!state.showing_source);
    }

    if let Some(path) = &state.settings_path {
        settings::save_last_page(path, page.info.name);
    }
}

/// Converts a form file value to a property value.
///
/// # Arguments
///
/// * `value` - The stored value.
///
/// # Returns
///
/// The value, or `None` for a reference to an image or a resource, which is not a plain value.
fn plain_value(value: &FormValue) -> Option<PropertyValue> {
    match value {
        FormValue::Bool(b) => Some(PropertyValue::Bool(*b)),
        FormValue::Int(i) => Some(PropertyValue::Int(*i)),
        FormValue::Float(f) => Some(PropertyValue::Float(*f)),
        FormValue::Text(t) => Some(PropertyValue::Text(t.clone())),
        FormValue::Color(c) => Some(PropertyValue::Color(*c)),
        _ => None,
    }
}

/// Puts the selected page's widgets back as its form describes them: each widget's place, size,
/// and the properties the form stores.  What the page's code built is left alone.
///
/// # Arguments
///
/// * `state` - The application state.
/// * `ui` - The callback handle.
pub fn reset_page(state: &mut AppState, ui: &mut ShowcaseUi<'_>) {
    let Some(index) = state.selected else {
        return;
    };
    let Some(page) = state.pages.get(index) else {
        return;
    };
    let Some(entry) = state.file.form(page.form.name()) else {
        return;
    };
    let root = entry.root;
    let mut objects = vec![root];
    let mut at = 0;

    while let Some(&object) = objects.get(at) {
        objects.extend(state.file.children(object));
        at += 1;
    }

    for number in objects {
        let (Some(record), Some(id)) = (
            state.file.objects.get(number as usize),
            state.objects.get(&number).copied(),
        ) else {
            continue;
        };

        if let Some(widget) = ui.widgets().get_mut(id) {
            // The form's root sits at the corner of its host, wherever the designer drew it.
            if number != root {
                widget.set_origin(point(record.x, record.y));
            }

            widget.set_size(size(record.width, record.height));
        }

        for property in &record.properties {
            if let Property::Named { name, value } = property
                && let Some(value) = plain_value(value)
            {
                // A property the widget refuses now (a read-only one) keeps its value.
                let _ = ui.set_widget_property(id, name, &value);
            }
        }
    }

    select_page(state, ui, index);
}
