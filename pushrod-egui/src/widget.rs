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

//! The `Widget` that runs egui.

use crate::input::{
    Clipboard, clipboard, translate_button, translate_cursor, translate_key, translate_modifiers,
};
use crate::meshes::Picture;
use egui::output::OutputEvent;
use egui::{OutputCommand, RawInput, ViewportId, ViewportInfo, pos2, vec2};
use pushrod::color::Color;
use pushrod::error::Error;
use pushrod::event::{Event, EventCtx, EventMask, Propagation};
use pushrod::geometry::{Point, Rect, Size};
use pushrod::input::{InputEvent, Key, Modifiers, MouseButton};
use pushrod::paint::{self, Painter, TextJustify, TextStyle, Truncate};
use pushrod::pointer::PointerShape;
use pushrod::widget::{Behavior, Widget, WidgetCore};
use std::cell::{Ref, RefCell};
use std::fmt;
use std::time::{Duration, Instant};

/// The closure that builds the panel: egui's `Ui` and the data.
type UiFn<S> = dyn FnMut(&mut egui::Ui, &mut S);

/// The label shown where egui can't be drawn, for a `Widget` with no name.
const PLACEHOLDER_LABEL: &str = "egui";

/// The most passes one run makes before it leaves the rest to the next frame.
const MOST_PASSES: usize = 3;

/// A `Widget` that runs egui: your closure builds the panel, as in an egui application.
///
/// `S` is the data the closure works on.  [`EguiWidget::new`] creates a `Widget` with no data (`S`
/// is `()`); [`EguiWidget::with_data`] attaches some.
///
/// The closure runs when input arrives, when egui asks to repaint, and when the data, the size,
/// or the display's scale factor changes; otherwise the last picture stays.  The `Widget` emits
/// [`Event::ValueChanged`] when the user clicked something in egui or changed a value there.
///
/// The panel has a one-pixel black border, drawn over its outermost pixels.
///
/// Tab moves through egui's widgets and then on to the next Pushrod `Widget`.
///
/// To start an animation that runs before any input arrives, ask for the first frame with
/// `engine.widgets().request_animation(id)` after adding the `Widget`.
///
/// egui's textures stay with the window after the `Widget` is removed, so hide a panel you will
/// show again instead of making a new one each time.
///
/// # Examples
///
/// ```rust
/// use pushrod::geometry::{point, size};
/// use pushrod_egui::EguiWidget;
///
/// let panel = EguiWidget::with_data(point(0, 0), size(200, 80), 5.0, |ui, volume: &mut f32| {
///     ui.add(pushrod_egui::egui::Slider::new(volume, 0.0..=10.0).text("Volume"));
/// });
///
/// assert_eq!(*panel.data(), 5.0);
/// ```
pub struct EguiWidget<S: 'static = ()> {
    core: WidgetCore,
    context: egui::Context,
    // `paint` may have to run egui (a first frame, a new scale factor), so these change behind
    // a shared reference.
    ui: RefCell<Box<UiFn<S>>>,
    data: RefCell<S>,
    session: RefCell<Session>,
}

/// What a pass depends on besides input.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Setting {
    size: Size,
    scale: f32,
    enabled: bool,
}

/// Which way the keyboard focus moves with Tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabStep {
    Next,
    Previous,
}

/// What the `Widget` remembers between passes.
#[derive(Debug)]
struct Session {
    /// The input waiting for the next pass.
    events: Vec<egui::Event>,
    /// The Tab press waiting for the next pass, if any.
    tab: Option<TabStep>,
    /// The Tab press this `Widget` sent on, which it must not take again.
    passing: bool,
    /// Whether the focus just arrived, other than by a click: the first or last egui widget
    /// takes it.
    entered: Option<TabStep>,
    /// The last modifiers egui was told of.
    modifiers: egui::Modifiers,
    /// Whether the `Widget` has the keyboard focus.
    focused: bool,
    /// How many mouse buttons went down here and are still held.
    held: u8,
    /// Whether the pointer is over the `Widget`.
    hovered: bool,
    /// Where a middle click asked for the primary selection.
    middle_click: Option<egui::Pos2>,
    /// Whether an input method is composing text.
    composing: bool,
    /// Whether something changed since the last pass.
    stale: bool,
    /// When egui wants the next pass, if it does.
    due: Option<Instant>,
    /// What the last pass depended on; `None` before the first.
    setting: Option<Setting>,
    /// When the `Widget` was made: egui's clock starts there.
    start: Instant,
    /// The cursor egui last asked for.
    cursor: Option<PointerShape>,
    /// The text caret, while an egui text field has the focus.
    caret: Option<Rect>,
    /// What egui asked for that needs an [`EventCtx`].
    commands: Vec<OutputCommand>,
    /// Whether the user clicked or changed something not yet reported.
    changed: bool,
    /// What egui drew.
    picture: Picture,
}

impl Session {
    /// Creates the state of a `Widget` that has not run yet.
    ///
    /// # Returns
    ///
    /// The state.
    fn new() -> Self {
        Self {
            events: Vec::new(),
            tab: None,
            passing: false,
            entered: None,
            modifiers: egui::Modifiers::NONE,
            focused: false,
            held: 0,
            hovered: false,
            middle_click: None,
            composing: false,
            stale: true,
            due: None,
            setting: None,
            start: Instant::now(),
            cursor: None,
            caret: None,
            commands: Vec::new(),
            changed: false,
            picture: Picture::default(),
        }
    }
}

impl<S> fmt::Debug for EguiWidget<S> {
    /// Formats the shared state; the closure and egui's context cannot be printed.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EguiWidget")
            .field("core", &self.core)
            .finish_non_exhaustive()
    }
}

impl<S> Widget for EguiWidget<S> {
    /// Returns the widget's shared state.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    /// Returns the widget's shared state for modification.
    ///
    /// # Returns
    ///
    /// The `WidgetCore`.
    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    /// Draws egui's last picture over the widget's color, running egui first if something changed
    /// since.  A painter that draws no meshes gets a labelled box.
    ///
    /// # Arguments
    ///
    /// * `p` - The painter, targeting the widget.
    fn paint(&self, p: &mut dyn Painter) {
        let setting = self.setting(p.scale_factor());

        if self.is_outdated(setting) {
            self.run(setting);
        }

        p.fill(self.get_color());

        match self.session.borrow_mut().picture.draw(p) {
            Ok(()) => paint::border(p, setting.size, Color::BLACK, 1),
            Err(Error::Backend { .. }) => {
                paint_placeholder(p, setting.size, self.name().unwrap_or(PLACEHOLDER_LABEL));
            }
            Err(error) => log::warn!(
                target: crate::LOG_TARGET,
                "[widget::paint] Could not draw an egui mesh: {error}"
            ),
        }
    }

    /// Hands input to egui, and runs it on the next [`Event::Tick`].
    ///
    /// # Arguments
    ///
    /// * `event` - The event sent to the widget.
    /// * `ctx` - The context for the clipboard, links, and the next frame.
    ///
    /// # Returns
    ///
    /// [`Propagation::Stop`] for input egui uses.
    fn handle_event(&mut self, event: &Event, ctx: &mut EventCtx) -> Propagation {
        if let Event::Tick { .. } = event {
            self.tick(ctx);
            return Propagation::Continue;
        }

        let Some(propagation) = self.take_input(event, ctx) else {
            return Propagation::Continue;
        };

        self.session.get_mut().stale = true;
        ctx.request_animation();
        propagation
    }

    /// Returns the shape of the cursor egui asks for.
    ///
    /// # Arguments
    ///
    /// * `_point` - The pointer's position; egui already knows it.
    ///
    /// # Returns
    ///
    /// The shape, or `None` for the widget's own.
    fn pointer_shape(&self, _point: Point) -> Option<PointerShape> {
        self.session.borrow().cursor
    }

    /// Returns that typed text is welcome.  The engine asks only as the focus arrives, and an egui
    /// text field may take the focus at any time after that.
    ///
    /// # Returns
    ///
    /// `true`.
    fn accepts_text_input(&self) -> bool {
        true
    }

    /// Returns where egui's text caret is.
    ///
    /// # Returns
    ///
    /// The caret, or `None` while no text is being edited.
    fn text_input_rect(&self) -> Option<Rect> {
        self.session.borrow().caret
    }

    /// Returns no focus outline: egui marks the focused widget itself.
    ///
    /// # Returns
    ///
    /// `None`.
    fn focus_rect(&self) -> Option<Rect> {
        None
    }
}

impl EguiWidget<()> {
    /// Creates a `Widget` with no data, built by `ui`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `ui` - Builds the panel.  Its `Ui` fills the `Widget`, with no margin.
    ///
    /// # Returns
    ///
    /// The new `EguiWidget`.
    pub fn new(origin: Point, size: Size, mut ui: impl FnMut(&mut egui::Ui) + 'static) -> Self {
        Self::with_data(origin, size, (), move |egui, ()| ui(egui))
    }
}

impl<S> EguiWidget<S> {
    /// Creates a `Widget` that carries `data`, built by `ui`.
    ///
    /// # Arguments
    ///
    /// * `origin` - The upper left-hand corner, relative to the parent.
    /// * `size` - The width and height in logical pixels.
    /// * `data` - What the closure shows and changes.
    /// * `ui` - Builds the panel.  Its `Ui` fills the `Widget`, with no margin.
    ///
    /// # Returns
    ///
    /// The new `EguiWidget`.
    pub fn with_data(
        origin: Point,
        size: Size,
        data: S,
        ui: impl FnMut(&mut egui::Ui, &mut S) + 'static,
    ) -> Self {
        let context = egui::Context::default();

        crate::style::apply(&context);

        let mut widget = Self {
            core: WidgetCore::new(origin, size),
            context,
            ui: RefCell::new(Box::new(ui)),
            data: RefCell::new(data),
            session: RefCell::new(Session::new()),
        };

        widget.set_color(Color::WHITE);
        widget.set_behavior(Behavior::FOCUSABLE);
        widget.core.set_event_mask(
            EventMask::POINTER_BUTTONS
                | EventMask::POINTER_MOTION
                | EventMask::HOVER
                | EventMask::SCROLL
                | EventMask::KEYBOARD
                | EventMask::TEXT
                | EventMask::FOCUS
                | EventMask::TIMER,
        );
        widget
    }

    /// Returns egui's context, to set its style, its fonts, or its options.
    ///
    /// # Returns
    ///
    /// The context.
    pub fn context(&self) -> &egui::Context {
        &self.context
    }

    /// Returns the data.
    ///
    /// # Returns
    ///
    /// The data; let go of it before the `Widget` is painted.
    pub fn data(&self) -> Ref<'_, S> {
        self.data.borrow()
    }

    /// Returns the data for modification, and runs the closure again before the next paint.
    ///
    /// # Returns
    ///
    /// A mutable reference to the data.
    pub fn data_mut(&mut self) -> &mut S {
        self.session.get_mut().stale = true;
        self.set_invalidated(true);
        self.data.get_mut()
    }

    /// Returns what a pass would depend on now.
    ///
    /// # Arguments
    ///
    /// * `scale` - Physical pixels per logical pixel.
    ///
    /// # Returns
    ///
    /// The setting.
    fn setting(&self, scale: f32) -> Setting {
        Setting {
            size: self.get_size(),
            scale,
            enabled: self.is_enabled(),
        }
    }

    /// Returns whether the last picture is out of date.
    ///
    /// # Arguments
    ///
    /// * `setting` - What a pass would depend on.
    ///
    /// # Returns
    ///
    /// `true` if egui must run.
    fn is_outdated(&self, setting: Setting) -> bool {
        let session = self.session.borrow();

        session.stale || session.setting != Some(setting)
    }

    /// Runs egui if it is time to, does what it asked for, and asks for the next tick while egui
    /// wants one.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context.
    fn tick(&mut self, ctx: &mut EventCtx) {
        let session = self.session.get_mut();
        let due = session.due.is_some_and(|due| due <= Instant::now());

        // Before the first paint the scale factor is unknown; the paint runs egui then.
        if let Some(Setting { scale, .. }) = session.setting
            && (session.stale || due)
        {
            self.run(self.setting(scale));
            self.set_invalidated(true);
        }

        self.answer(ctx);

        if self.session.get_mut().due.is_some() {
            ctx.request_animation();
        }
    }

    /// Does what egui asked for: the clipboard, links, and moving the focus on.
    ///
    /// # Arguments
    ///
    /// * `ctx` - The context.
    fn answer(&mut self, ctx: &mut EventCtx) {
        let session = self.session.get_mut();

        for command in session.commands.drain(..) {
            match command {
                OutputCommand::CopyText(text) => ctx.set_clipboard_text(text),
                OutputCommand::TextSelectionSettled(text) => ctx.set_primary_selection_text(text),
                OutputCommand::OpenUrl(link) => ctx.request_open_url(link.url),
                OutputCommand::CopyImage(_) => log::debug!(
                    target: crate::LOG_TARGET,
                    "[widget::answer] Pushrod can't put a picture on the clipboard"
                ),
            }
        }

        if session.passing {
            // Sent again, so the engine's own Tab rule moves the focus.
            let modifiers = if session.modifiers.shift {
                Modifiers::SHIFT
            } else {
                Modifiers::empty()
            };

            ctx.send_input(InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                repeat: false,
            });
        }

        if std::mem::take(&mut session.changed) {
            ctx.emit(Event::ValueChanged { id: self.get_id() });
        }
    }

    /// Runs the closure with the waiting input, and keeps what egui drew and asked for.
    ///
    /// # Arguments
    ///
    /// * `setting` - The size, scale factor, and state to run with.
    fn run(&self, setting: Setting) {
        let mut session = self.session.borrow_mut();
        let first = session.setting.is_none();

        session.setting = Some(setting);
        session.stale = false;

        if let Some(step) = session.entered.take()
            && self.context.memory(|memory| memory.focused().is_none())
        {
            session.events.push(tab_press(step));
        }

        let tab = session.tab.take();
        let leaves_backward = tab == Some(TabStep::Previous) && self.is_first_focused();

        if leaves_backward {
            session.passing = true;
        } else if let Some(step) = tab {
            session.events.push(tab_press(step));
        }

        for pass in 1..=MOST_PASSES {
            self.pass(&mut session, setting);

            // egui drops its focus when Tab goes past its last widget.
            if tab == Some(TabStep::Next)
                && pass == 1
                && self.context.memory(|memory| memory.focused().is_none())
            {
                session.passing = true;
            }

            let stray = if session.focused && !session.passing {
                None
            } else {
                self.context.memory(|memory| memory.focused())
            };

            if let Some(id) = stray {
                self.context.memory_mut(|memory| memory.surrender_focus(id));
            }

            // The first pass measures, and egui moves the focus back one pass late.
            let again = pass == 1 && (first || tab == Some(TabStep::Previous));

            if stray.is_none() && !again {
                break;
            }
        }
    }

    /// Runs egui once.
    ///
    /// # Arguments
    ///
    /// * `session` - The state, whose waiting input is used up.
    /// * `setting` - The size, scale factor, and state to run with.
    fn pass(&self, session: &mut Session, setting: Setting) {
        let zoom = self.context.zoom_factor();
        let (w, h) = (setting.size.w as f32, setting.size.h as f32);
        let mut input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(w / zoom, h / zoom),
            )),
            time: Some(session.start.elapsed().as_secs_f64()),
            events: std::mem::take(&mut session.events),
            focused: session.focused,
            ..RawInput::default()
        };

        input.viewports.insert(
            ViewportId::ROOT,
            ViewportInfo {
                native_pixels_per_point: Some(setting.scale),
                focused: Some(session.focused),
                ..ViewportInfo::default()
            },
        );

        let mut ui = self.ui.borrow_mut();
        let mut data = self.data.borrow_mut();
        let output = self.context.run_ui(input, |egui| {
            if !setting.enabled {
                egui.disable();
            }

            ui(egui, &mut data);
        });

        // The closure may have changed the zoom; it counts from the next pass on.
        let zoom = output.pixels_per_point / setting.scale;
        let delay = output
            .viewport_output
            .get(&ViewportId::ROOT)
            .map_or(Duration::MAX, |viewport| viewport.repaint_delay);

        session.due = Instant::now()
            .checked_add(delay)
            .filter(|_| delay < Duration::MAX);
        session.picture.change_textures(output.textures_delta);
        session.picture.replace(
            self.context
                .tessellate(output.shapes, output.pixels_per_point),
            zoom,
            setting.size,
        );

        let platform = output.platform_output;

        session.cursor = translate_cursor(platform.cursor_icon);
        session.caret = platform.ime.map(|ime| {
            let caret = ime.cursor_rect;

            Rect::new(
                (caret.min.x * zoom) as i32,
                (caret.min.y * zoom) as i32,
                ((caret.width() * zoom) as u32).max(1),
                ((caret.height() * zoom) as u32).max(1),
            )
        });
        session.commands.extend(platform.commands);
        session.changed |= platform.events.iter().any(|event| {
            matches!(
                event,
                OutputEvent::Clicked(_)
                    | OutputEvent::DoubleClicked(_)
                    | OutputEvent::TripleClicked(_)
                    | OutputEvent::ValueChanged(_)
            )
        });
    }

    /// Returns whether the focused egui widget is the first in its layer that takes the focus, so
    /// Shift+Tab goes back to Pushrod.
    ///
    /// # Returns
    ///
    /// `true` if it is, or if none is focused and none takes the focus.
    fn is_first_focused(&self) -> bool {
        let focused = self.context.memory(|memory| memory.focused());

        self.context.viewport(|viewport| {
            let widgets = &viewport.prev_pass.widgets;
            let layer = focused.and_then(|id| widgets.get(id)).map(|w| w.layer_id);
            let first = widgets
                .layers()
                .filter(|(id, _)| layer.is_none_or(|layer| layer == **id))
                .flat_map(|(_, widgets)| widgets)
                .find(|widget| widget.enabled && widget.sense.is_focusable())
                .map(|widget| widget.id);

            first == focused
        })
    }

    /// Keeps an input event for the next pass.
    ///
    /// # Arguments
    ///
    /// * `event` - The event.
    /// * `ctx` - The context, for the `Widget`'s position, the modifiers, and pasting.
    ///
    /// # Returns
    ///
    /// Whether the event goes on to the parents, or `None` when egui has no use for it.
    fn take_input(&mut self, event: &Event, ctx: &mut EventCtx) -> Option<Propagation> {
        let origin = ctx.origin();
        let zoom = self.context.zoom_factor();
        let at = |position: &Point| {
            pos2(
                (position.x - origin.x) as f32 / zoom,
                (position.y - origin.y) as f32 / zoom,
            )
        };
        // Keys egui doesn't use go on, to the default button for example.
        let typed = if self.context.egui_wants_keyboard_input() {
            Propagation::Stop
        } else {
            Propagation::Continue
        };
        let session = self.session.get_mut();
        let modifiers = translate_modifiers(match event {
            Event::KeyPressed { modifiers, .. } | Event::KeyReleased { modifiers, .. } => {
                *modifiers
            }
            _ => ctx.modifiers(),
        });

        if modifiers != session.modifiers {
            session.modifiers = modifiers;
            session
                .events
                .push(egui::Event::ModifiersChanged(modifiers));
        }

        Some(match event {
            Event::PointerEntered { .. } => {
                session.hovered = true;
                Propagation::Continue
            }
            Event::PointerExited { .. } => {
                session.hovered = false;

                // During a drag egui still follows the pointer.
                if session.held == 0 {
                    session.events.push(egui::Event::PointerGone);
                }

                Propagation::Continue
            }
            Event::PointerMoved { position, .. } => {
                session.events.push(egui::Event::PointerMoved(at(position)));
                Propagation::Stop
            }
            Event::PointerPressed {
                button, position, ..
            } => {
                let pos = at(position);

                // The click decides what gets the focus.
                session.entered = None;

                if *button == MouseButton::Middle && ctx.primary_selection() {
                    session.middle_click = Some(pos);
                    ctx.request_primary_paste();
                }

                session.held += 1;
                session.events.push(egui::Event::PointerMoved(pos));
                session.events.push(egui::Event::PointerButton {
                    pos,
                    button: translate_button(*button)?,
                    pressed: true,
                    modifiers,
                });
                Propagation::Stop
            }
            Event::PointerReleased {
                button, position, ..
            } => {
                session.held = session.held.saturating_sub(1);
                session.events.push(egui::Event::PointerButton {
                    pos: at(position),
                    button: translate_button(*button)?,
                    pressed: false,
                    modifiers,
                });

                if session.held == 0 && !session.hovered {
                    session.events.push(egui::Event::PointerGone);
                }

                Propagation::Stop
            }
            Event::Scrolled { precise, .. } => {
                session.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    // egui counts how far the content moves, Pushrod how far the view does.
                    delta: vec2(-precise.x, precise.y),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers,
                });
                Propagation::Stop
            }
            Event::KeyPressed {
                key: Key::Tab,
                modifiers: held,
                ..
            } if !held.intersects(Modifiers::CTRL | Modifiers::ALT | Modifiers::GUI) => {
                if std::mem::take(&mut session.passing) {
                    return None;
                }

                session.tab = Some(if modifiers.shift {
                    TabStep::Previous
                } else {
                    TabStep::Next
                });
                Propagation::Stop
            }
            Event::KeyPressed {
                key,
                modifiers: held,
                repeat,
                ..
            } => {
                match clipboard(*key, *held) {
                    Some(Clipboard::Copy) => session.events.push(egui::Event::Copy),
                    Some(Clipboard::Cut) => session.events.push(egui::Event::Cut),
                    Some(Clipboard::Paste) => {
                        session.middle_click = None;
                        ctx.request_paste();
                    }
                    None => {
                        session
                            .events
                            .push(key_event(*key, modifiers, true, *repeat)?);
                    }
                }

                typed
            }
            Event::KeyReleased { key, .. } => {
                session
                    .events
                    .push(key_event(*key, modifiers, false, false)?);
                Propagation::Continue
            }
            Event::TextEntered { text, .. } => {
                session
                    .events
                    .push(if std::mem::take(&mut session.composing) {
                        egui::Event::Ime(egui::ImeEvent::Commit(text.clone()))
                    } else {
                        egui::Event::Text(text.clone())
                    });
                typed
            }
            Event::TextComposing { text, cursor, .. } => {
                session.composing = !text.is_empty();
                session
                    .events
                    .push(egui::Event::Ime(egui::ImeEvent::Preedit {
                        text: text.clone(),
                        active_range_chars: cursor.map(|(start, length)| start..start + length),
                    }));
                typed
            }
            Event::PasteText { text, .. } => {
                let text = text.clone();

                session.events.push(match session.middle_click.take() {
                    Some(pos) => egui::Event::MiddleClickPaste { pos, text },
                    None => egui::Event::Paste(text),
                });
                Propagation::Stop
            }
            Event::FocusGained { .. } => {
                session.focused = true;
                session.entered = (session.held == 0).then_some(if modifiers.shift {
                    TabStep::Previous
                } else {
                    TabStep::Next
                });
                session.events.push(egui::Event::WindowFocused(true));
                Propagation::Continue
            }
            Event::FocusLost { .. } => {
                session.focused = false;
                session.passing = false;
                session.composing = false;
                session.entered = None;
                session.events.push(egui::Event::WindowFocused(false));
                Propagation::Continue
            }
            _ => return None,
        })
    }
}

/// Returns the press of a key.
///
/// # Arguments
///
/// * `key` - The key.
/// * `modifiers` - The modifiers held.
/// * `pressed` - `false` for a release.
/// * `repeat` - Whether the key was already down.
///
/// # Returns
///
/// egui's event, or `None` for a key egui doesn't know.
fn key_event(
    key: Key,
    modifiers: egui::Modifiers,
    pressed: bool,
    repeat: bool,
) -> Option<egui::Event> {
    Some(egui::Event::Key {
        key: translate_key(key)?,
        physical_key: None,
        pressed,
        repeat,
        modifiers,
    })
}

/// Returns the press of Tab, or of Shift+Tab.
///
/// # Arguments
///
/// * `step` - Which way the focus moves.
///
/// # Returns
///
/// egui's event.
fn tab_press(step: TabStep) -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: match step {
            TabStep::Next => egui::Modifiers::NONE,
            TabStep::Previous => egui::Modifiers::SHIFT,
        },
    }
}

/// Draws the box shown where the painter draws no meshes: white, with a black border and a label.
///
/// # Arguments
///
/// * `p` - The painter, targeting the `Widget`.
/// * `size` - The `Widget`'s size.
/// * `label` - The text in the middle.
fn paint_placeholder(p: &mut dyn Painter, size: Size, label: &str) {
    let style = TextStyle::new(Default::default(), Color::BLACK, TextJustify::Center);
    let inside = Rect::new(4, 0, size.w.saturating_sub(8), size.h);

    p.fill(Color::WHITE);
    paint::text(p, inside, &style, Color::BLACK, label, Truncate::End);
    paint::border(p, size, Color::BLACK, 1);
}
