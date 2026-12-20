// Property bindings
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

//! Property bindings: declare once that one `Widget`'s property follows another's, instead of
//! writing a callback that copies the value.
//!
//! [`Engine::bind`](crate::engine::Engine::bind) names a source property and a target property
//! (the names [`Widget::properties`](crate::widget::Widget::properties) lists) and returns a
//! [`BindingBuilder`].  [`BindingBuilder::build`] copies the source's value to the target at
//! once, and from then on every time the source changes.
//!
//! ```rust
//! use pushrod::prelude::*;
//! use pushrod::registry::PropertyValue;
//! use pushrod::root_widget::RootWidget;
//!
//! let mut engine: Engine = Engine::new(size(200, 100), 30);
//! let source = engine.add_widget(RootWidget::new(size(40, 10)));
//! let target = engine.add_widget(RootWidget::new(size(10, 10)));
//!
//! // The target is always twice as wide as the source.
//! let binding = engine
//!     .bind(source, "width", target, "width")
//!     .transform(|value| match value {
//!         PropertyValue::Int(width) => PropertyValue::Int(width * 2),
//!         other => other.clone(),
//!     })
//!     .build();
//!
//! assert_eq!(engine.widgets().get(target).unwrap().get_size().w, 80);
//! assert!(engine.unbind(binding));
//! ```
//!
//! # When a value is copied
//!
//! A binding looks at its source when the source reports a change:
//!
//! - [`EngineEvent::PropertyChanged`]: a property set by name, with
//!   [`Engine::set_widget_property`](crate::engine::Engine::set_widget_property) or by another
//!   binding.
//! - The events a `Widget` emits when the user changes it: `ValueChanged`, `Toggled`,
//!   `TextChanged`, `SelectionChanged`, `EditingFinished`, `ViewportChanged`, `Resized`,
//!   `Moved`, `Shown`, `Hidden`, and its own custom events.
//! - [`EngineEvent::AnimationFinished`], not each step of the animation.
//!
//! The copy is made before the callbacks for that event run, so they see both values in step.
//! A setter called directly on a `Widget` (`slider.set_value(5.0)`) reports nothing, so a
//! binding does not see it until the `Widget` next reports a change: set the property by name
//! instead.
//!
//! # Why bindings cannot loop
//!
//! A binding remembers both values as it left them, and copies only a value that differs from
//! the one remembered.  So a two-way binding never copies its own result back, even when the two
//! transforms are not exact opposites (rounding).  When several bindings form a circle, a change
//! travels around it once: it never passes through the same binding twice.

use crate::cache::WidgetCache;
use crate::error::Error;
use crate::event::{EngineEvent, Event};
use crate::registry::PropertyValue;
use crate::widget::WidgetId;
use std::collections::VecDeque;
use std::fmt;

/// Identifies a property binding.  IDs are never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BindingId(pub u64);

/// Converts a value on its way through a binding; `None` copies nothing.
type Transform = Box<dyn FnMut(&PropertyValue) -> Option<PropertyValue>>;

/// One end of a binding: a named property of a `Widget`.
struct Endpoint {
    /// The `Widget`.
    widget: WidgetId,
    /// The property's name.
    property: String,
    /// The value when the binding last looked, or `None` before it has.
    seen: Option<PropertyValue>,
}

impl Endpoint {
    /// Creates an end that has not been looked at.
    ///
    /// # Arguments
    ///
    /// * `widget` - The `Widget`.
    /// * `property` - The property's name.
    ///
    /// # Returns
    ///
    /// The end.
    fn new(widget: WidgetId, property: &str) -> Self {
        Self {
            widget,
            property: property.to_string(),
            seen: None,
        }
    }

    /// Reads the property's current value.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    ///
    /// # Returns
    ///
    /// The value, or `None` if the `Widget` or the property does not exist.
    fn read(&self, widgets: &WidgetCache) -> Option<PropertyValue> {
        widgets
            .get(self.widget)?
            .properties()
            .into_iter()
            .find(|property| property.name == self.property)
            .map(|property| property.value)
    }

    /// Returns the current value if it is not the one last seen.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    ///
    /// # Returns
    ///
    /// The new value, or `None` if nothing changed or there is no value.
    fn changed(&self, widgets: &WidgetCache) -> Option<PropertyValue> {
        self.read(widgets).filter(|value| {
            self.seen
                .as_ref()
                .is_none_or(|seen| !same_value(seen, value))
        })
    }
}

/// Returns whether two values are the same.  Unlike `==`, not-a-number equals itself, so it is
/// not a new change every time a binding looks.
///
/// # Arguments
///
/// * `a` - One value.
/// * `b` - The other value.
///
/// # Returns
///
/// `true` if they are the same.
fn same_value(a: &PropertyValue, b: &PropertyValue) -> bool {
    match (a, b) {
        (PropertyValue::Float(a), PropertyValue::Float(b)) => a == b || (a.is_nan() && b.is_nan()),
        _ => a == b,
    }
}

/// One binding.
struct Binding {
    /// The binding's ID.
    id: BindingId,
    /// The property that is followed.
    source: Endpoint,
    /// The property that follows.
    target: Endpoint,
    /// Converts a source value for the target; `None` copies it as it is.
    forward: Option<Transform>,
    /// Converts a target value for the source; `None` copies it as it is.
    back: Option<Transform>,
    /// Whether a change to the target is copied to the source.
    two_way: bool,
}

impl Binding {
    /// Returns whether one of the binding's ends is on a `Widget`.
    ///
    /// # Arguments
    ///
    /// * `widget` - The `Widget`.
    ///
    /// # Returns
    ///
    /// `true` if it is the source or the target.
    fn touches(&self, widget: WidgetId) -> bool {
        self.source.widget == widget || self.target.widget == widget
    }

    /// Notes both ends' current values as the ones seen, so they are not taken for changes.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    fn remember(&mut self, widgets: &WidgetCache) {
        self.source.seen = self.source.read(widgets);
        self.target.seen = self.target.read(widgets);
    }

    /// Copies a changed value to the other end.  Only an end on the `Widget` that reported the
    /// change is looked at, the source first when both are.  A value the receiving `Widget`
    /// refuses queues [`EngineEvent::Error`].
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `reporter` - The `Widget` that reported a change.
    ///
    /// # Returns
    ///
    /// The `Widget` whose property this changed, or `None` if nothing changed.
    fn carry(&mut self, widgets: &mut WidgetCache, reporter: WidgetId) -> Option<WidgetId> {
        let (value, transform, to) = if self.source.widget == reporter
            && let Some(value) = self.source.changed(widgets)
        {
            (value, &mut self.forward, &self.target)
        } else if self.two_way
            && self.target.widget == reporter
            && let Some(value) = self.target.changed(widgets)
        {
            (value, &mut self.back, &self.source)
        } else {
            return None;
        };
        let receiver = to.widget;
        let value = match transform {
            Some(transform) => transform(&value),
            None => Some(value),
        };
        let result = match value {
            Some(value) => widgets.set_property(receiver, &to.property, &value),
            None => Ok(false),
        };

        self.remember(widgets);

        match result {
            Ok(changed) => changed.then_some(receiver),
            Err(error) => {
                widgets.queue_event(Event::Engine(EngineEvent::Error { error }));
                None
            }
        }
    }
}

/// The bindings of an engine, in the order they were built.
#[derive(Default)]
pub(crate) struct Bindings {
    /// The ID the next binding gets.
    next_id: u64,
    /// The bindings.
    entries: Vec<Binding>,
}

impl Bindings {
    /// Takes out a binding, and queues [`EngineEvent::BindingRemoved`] if there was one.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree, which queues the event.
    /// * `id` - The binding.
    ///
    /// # Returns
    ///
    /// `true` if it existed.
    pub(crate) fn remove(&mut self, widgets: &mut WidgetCache, id: BindingId) -> bool {
        self.remove_where(widgets, |binding| binding.id == id)
    }

    /// Takes out every binding a condition picks, and queues [`EngineEvent::BindingRemoved`]
    /// for each.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree, which queues the events.
    /// * `picked` - Returns `true` for a binding to take out.
    ///
    /// # Returns
    ///
    /// `true` if any was taken out.
    fn remove_where(
        &mut self,
        widgets: &mut WidgetCache,
        picked: impl Fn(&Binding) -> bool,
    ) -> bool {
        let before = self.entries.len();

        self.entries.retain(|binding| {
            let remove = picked(binding);

            if remove {
                widgets.queue_event(Event::Engine(EngineEvent::BindingRemoved {
                    binding: binding.id,
                }));
            }

            !remove
        });

        self.entries.len() != before
    }

    /// Applies the binding rules to an event before callbacks see it: copies the values that
    /// changed, and takes out the bindings of a removed `Widget`.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `event` - The event being delivered.
    pub(crate) fn handle_event(&mut self, widgets: &mut WidgetCache, event: &Event) {
        if self.entries.is_empty() {
            return;
        }

        if let Event::Engine(EngineEvent::WidgetRemoved { id, .. }) = event {
            self.remove_where(widgets, |binding| binding.touches(*id));
        } else if let Some(widget) = changed_widget(event) {
            self.settle(widgets, widget);
        }
    }

    /// Copies what changed on a `Widget` through its bindings, and on through the bindings of
    /// each `Widget` that changes as a result.
    ///
    /// Each change carries the bindings it came through and is not given to them again, so this
    /// ends even when bindings form a circle whose values never agree.
    ///
    /// # Arguments
    ///
    /// * `widgets` - The `Widget` tree.
    /// * `start` - The `Widget` that reported a change.
    fn settle(&mut self, widgets: &mut WidgetCache, start: WidgetId) {
        let mut waiting: VecDeque<(WidgetId, Vec<BindingId>)> = VecDeque::new();

        waiting.push_back((start, Vec::new()));

        while let Some((widget, through)) = waiting.pop_front() {
            for binding in self.entries.iter_mut().filter(|b| b.touches(widget)) {
                if through.contains(&binding.id) {
                    binding.remember(widgets);
                } else if let Some(receiver) = binding.carry(widgets, widget) {
                    let mut through = through.clone();

                    through.push(binding.id);
                    waiting.push_back((receiver, through));
                }
            }
        }
    }
}

/// Returns the `Widget` whose properties an event says may have changed.
///
/// # Arguments
///
/// * `event` - The event.
///
/// # Returns
///
/// The `Widget`, or `None` for an event that reports no change.
fn changed_widget(event: &Event) -> Option<WidgetId> {
    match event {
        Event::Engine(
            EngineEvent::PropertyChanged { id, .. } | EngineEvent::AnimationFinished { id, .. },
        )
        | Event::PropertyChanged { id, .. }
        | Event::ValueChanged { id }
        | Event::Toggled { id, .. }
        | Event::TextChanged { id }
        | Event::SelectionChanged { id }
        | Event::EditingFinished { id }
        | Event::ViewportChanged { id, .. }
        | Event::Resized { id, .. }
        | Event::Moved { id, .. }
        | Event::Shown { id }
        | Event::Hidden { id } => Some(*id),
        // Widgets outside the standard library report their changes as custom events.
        Event::Custom(custom) => custom.source,
        _ => None,
    }
}

/// Describes a binding before it is made.  Returned by
/// [`Engine::bind`](crate::engine::Engine::bind); nothing is bound until
/// [`build`](BindingBuilder::build).
#[must_use = "nothing is bound until `build` is called"]
pub struct BindingBuilder<'a> {
    bindings: &'a mut Bindings,
    widgets: &'a mut WidgetCache,
    binding: Binding,
}

impl fmt::Debug for BindingBuilder<'_> {
    /// Formats the value for debugging.
    ///
    /// # Arguments
    ///
    /// * `f` - The formatter.
    ///
    /// # Returns
    ///
    /// The formatting result.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Binding {
            source,
            target,
            two_way,
            ..
        } = &self.binding;

        f.debug_struct("BindingBuilder")
            .field("source", &(source.widget, &source.property))
            .field("target", &(target.widget, &target.property))
            .field("two_way", two_way)
            .finish_non_exhaustive()
    }
}

impl<'a> BindingBuilder<'a> {
    /// Starts describing a one-way binding.
    ///
    /// # Arguments
    ///
    /// * `bindings` - The bindings it will join.
    /// * `widgets` - The `Widget` tree.
    /// * `source` - The `Widget` and property that are followed.
    /// * `target` - The `Widget` and property that follow.
    ///
    /// # Returns
    ///
    /// The builder.
    pub(crate) fn new(
        bindings: &'a mut Bindings,
        widgets: &'a mut WidgetCache,
        source: (WidgetId, &str),
        target: (WidgetId, &str),
    ) -> Self {
        let binding = Binding {
            id: BindingId(bindings.next_id),
            source: Endpoint::new(source.0, source.1),
            target: Endpoint::new(target.0, target.1),
            forward: None,
            back: None,
            two_way: false,
        };

        Self {
            bindings,
            widgets,
            binding,
        }
    }

    /// Converts each source value before it is given to the target.  Without a transform the
    /// value is copied as it is, so both properties must hold the same kind of value (a whole
    /// number is accepted where a fractional one is expected).
    ///
    /// # Arguments
    ///
    /// * `transform` - Given the source's value, returns the target's: a [`PropertyValue`], or an
    ///   `Option` of one, where `None` leaves the target as it is.
    ///
    /// # Returns
    ///
    /// The builder.
    pub fn transform<F, R>(mut self, transform: F) -> Self
    where
        F: FnMut(&PropertyValue) -> R + 'static,
        R: Into<Option<PropertyValue>>,
    {
        self.binding.forward = Some(boxed(transform));
        self
    }

    /// Also copies changes of the target back to the source.  They are copied as they are unless
    /// [`transform_back`](BindingBuilder::transform_back) converts them.
    ///
    /// # Returns
    ///
    /// The builder.
    pub fn two_way(mut self) -> Self {
        self.binding.two_way = true;
        self
    }

    /// Makes the binding two-way, and converts each target value before it is given to the
    /// source: the opposite of [`transform`](BindingBuilder::transform).
    ///
    /// # Arguments
    ///
    /// * `transform` - Given the target's value, returns the source's: a [`PropertyValue`], or an
    ///   `Option` of one, where `None` (text that is not a number, say) leaves the source as it
    ///   is.
    ///
    /// # Returns
    ///
    /// The builder.
    pub fn transform_back<F, R>(mut self, transform: F) -> Self
    where
        F: FnMut(&PropertyValue) -> R + 'static,
        R: Into<Option<PropertyValue>>,
    {
        self.binding.back = Some(boxed(transform));
        self.two_way()
    }

    /// Makes the binding, and copies the source's current value to the target.
    ///
    /// Queues [`EngineEvent::BindingAdded`].  A source `Widget` or property that does not exist,
    /// or a value the target refuses, queues [`EngineEvent::Error`]; the binding is made all the
    /// same, and tries again when the source changes.
    ///
    /// # Returns
    ///
    /// The [`BindingId`], for [`Engine::unbind`](crate::engine::Engine::unbind) and
    /// [`Ui::unbind`](crate::engine::Ui::unbind).
    pub fn build(self) -> BindingId {
        let Self {
            bindings,
            widgets,
            binding,
        } = self;
        let id = binding.id;
        let source = binding.source.widget;

        widgets.queue_event(Event::Engine(EngineEvent::BindingAdded {
            binding: id,
            source,
            target: binding.target.widget,
        }));

        if binding.source.read(widgets).is_none() {
            let error = match widgets.get(source) {
                Some(_) => Error::property(&binding.source.property, "no such property to bind"),
                None => Error::UnknownWidget { id: source },
            };

            widgets.queue_event(Event::Engine(EngineEvent::Error { error }));
        }

        bindings.next_id += 1;
        bindings.entries.push(binding);
        bindings.settle(widgets, source);

        id
    }
}

/// Boxes a transform that returns a value or an `Option` of one.
///
/// # Arguments
///
/// * `transform` - The transform.
///
/// # Returns
///
/// The transform in the form a binding keeps.
fn boxed<F, R>(mut transform: F) -> Transform
where
    F: FnMut(&PropertyValue) -> R + 'static,
    R: Into<Option<PropertyValue>>,
{
    Box::new(move |value| transform(value).into())
}
