// Layers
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

//! Layers: which `Widget`s keep a texture of their own, and which paint into an ancestor's.
//!
//! A texture of its own is a *repaint boundary*: the `Widget` is repainted alone, and moving it
//! only copies its texture to a new place.  But each texture costs GPU memory, and many small
//! ones can be slower than drawing into one larger one.  Each `Widget`'s [`CacheHint`] says
//! which it wants.
//!
//! On every pass of [`WidgetCache::draw_loop`] the visible `Widget`s are split into layers: a
//! *host* with a texture of its own, followed by the *members* painted into the host's texture.
//! A `Widget` can only join the layer of its parent's host, and only when the `Widget` drawn just
//! before it belongs to that layer too, so nothing drawn between the host and the member sits
//! on top of the member.  The drawing order, and so the picture, stays exactly the same.
//!
//! The textures of `Widget`s that were not drawn on a pass (hidden ones, for example) count
//! against a memory budget, and the least recently drawn are freed once the budget is exceeded
//! (see [`WidgetCache::set_texture_budget`]).

use super::WidgetCache;
use super::modal::DrawLayer;
use crate::backend::Backend;
use crate::color::Color;
use crate::error::Error;
use crate::event::{EngineEvent, Event};
use crate::geometry::{Point, Rect, Size, sanitize_scale, to_physical_size};
use crate::image::Image;
use crate::paint::{self, CachePolicy, MeshTexture, MeshVertex, Painter, TextStyle};
use crate::widget::{Behavior, Widget, WidgetId};
use std::collections::{HashMap, HashSet};

/// The largest `Widget`, in logical pixels of area, that [`CacheHint::Auto`] paints into its
/// parent's texture: 256 by 64.
pub const AUTO_MAX_AREA: u64 = 256 * 64;

/// How many passes of [`WidgetCache::draw_loop`] a `Widget` with [`CacheHint::Auto`] must go
/// without repainting before it paints into its parent's texture.
pub const AUTO_SETTLE_PASSES: u64 = 30;

/// The texture memory budget of a new [`WidgetCache`]: 256 MiB.
pub const DEFAULT_TEXTURE_BUDGET: u64 = 256 * 1024 * 1024;

/// Where a `Widget`'s painting is cached: in a texture of its own, or in an ancestor's.
///
/// Set it with [`Widget::set_cache_hint`](crate::widget::Widget::set_cache_hint).  Every
/// `Widget` starts with [`CacheHint::Auto`].
///
/// # Examples
///
/// ```rust
/// use pushrod::cache::CacheHint;
/// use pushrod::geometry::{point, size};
/// use pushrod::root_widget::RootWidget;
/// use pushrod::widget::Widget;
///
/// let mut widget = RootWidget::new(size(100, 50));
///
/// assert_eq!(widget.cache_hint(), CacheHint::Auto);
/// widget.set_cache_hint(CacheHint::Own);
/// assert_eq!(widget.cache_hint(), CacheHint::Own);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CacheHint {
    /// Keeps a texture of its own: a repaint boundary.  Repainting the `Widget` repaints nothing
    /// else, and moving it only copies its texture.  Best for `Widget`s that change often or are
    /// large.
    Own,

    /// Paints into the texture of the nearest ancestor that has one, whenever the drawing order
    /// allows it.  Saves a texture, but any change to the `Widget` repaints that ancestor's whole
    /// texture.  Best for small `Widget`s that rarely change.  A `Widget` that draws something a
    /// shared texture cannot show (transparency over its own drawing, a wash, a dither) is given
    /// a texture of its own for good.
    Parent,

    /// Lets Pushrod choose.  A `Widget` paints into its parent's texture when it has no children,
    /// is at most [`AUTO_MAX_AREA`] in area, is not animating, is not inside a widget that
    /// scrolls its children ([`Widget::child_offset`](crate::widget::Widget::child_offset)), and
    /// has not been repainted for [`AUTO_SETTLE_PASSES`] passes; otherwise it keeps a texture of
    /// its own.  A merged `Widget` that starts changing again gets its own texture back.
    #[default]
    Auto,
}

/// A `Widget` painted into its host's texture, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Member {
    /// The member.
    pub(super) id: WidgetId,
    /// The member's upper left-hand corner, relative to the host's.
    pub(super) offset: Point,
    /// The part of the member that can be seen, relative to the host; `None` if none can.
    pub(super) clip: Option<Rect>,
}

/// How one pass split the visible `Widget`s into layers.
#[derive(Debug, Default)]
pub(super) struct Plan {
    /// The host whose texture each `Widget` paints into, by ID; a host maps to itself, and a
    /// `Widget` that was not drawn to `None`.
    pub(super) host_of: Vec<Option<WidgetId>>,
    /// The members of each host, in drawing order.  Hosts without members have no entry.
    members: HashMap<WidgetId, Vec<Member>>,
    /// The hosts, in drawing order.
    hosts: Vec<WidgetId>,
    /// How many `Widget`s were drawn: hosts and members.
    drawn: usize,
}

impl Plan {
    /// Returns whether a visible `Widget` keeps a texture of its own.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    ///
    /// # Returns
    ///
    /// `true` for a host; `false` for a member or a `Widget` that was not drawn.
    pub(super) fn is_host(&self, id: WidgetId) -> bool {
        self.host_of(id) == Some(id)
    }

    /// Returns the host whose texture a `Widget` was painted into.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    ///
    /// # Returns
    ///
    /// The host (the `Widget` itself for a host), or `None` if it was not drawn.
    fn host_of(&self, id: WidgetId) -> Option<WidgetId> {
        self.host_of.get(id as usize).copied().flatten()
    }

    /// Returns the members painted into a host's texture.
    ///
    /// # Arguments
    ///
    /// * `host` - The host.
    ///
    /// # Returns
    ///
    /// The members in drawing order; empty for a host without members.
    fn members_of(&self, host: WidgetId) -> &[Member] {
        self.members.get(&host).map_or(&[], Vec::as_slice)
    }
}

/// A texture the cache knows a host has.
#[derive(Debug, Clone)]
struct TextureEntry {
    /// The texture's size in bytes, at four bytes per physical pixel.
    bytes: u64,
    /// The pass on which the texture was last drawn.
    last_drawn: u64,
    /// The members painted into the texture, and where.
    members: Vec<Member>,
}

/// What the cache remembers between passes about layers and textures.
#[derive(Debug)]
pub(super) struct LayerState {
    /// The number of the current pass of [`WidgetCache::draw_loop`].
    pass: u64,
    /// The pass on which each `Widget` was last invalidated for painting.
    last_dirty: HashMap<WidgetId, u64>,
    /// `Widget`s whose painting a shared texture could not reproduce (see [`MergedPainter`]);
    /// they always keep a texture of their own.
    pinned: HashSet<WidgetId>,
    /// The previous pass's layers.
    pub(super) plan: Plan,
    /// The textures painted and not yet released, by host.
    textures: HashMap<WidgetId, TextureEntry>,
    /// The most bytes of texture to keep, or `None` for no limit.
    budget: Option<u64>,
    /// The hosts repainted since [`WidgetCache::draw_loop`] last took them, for the dirty
    /// rectangle (see the `dirty` module).
    pub(super) painted: HashSet<WidgetId>,
}

impl Default for LayerState {
    /// Creates the state of a new cache: no textures, and the default budget.
    ///
    /// # Returns
    ///
    /// The state.
    fn default() -> Self {
        Self {
            pass: 0,
            last_dirty: HashMap::new(),
            pinned: HashSet::new(),
            plan: Plan::default(),
            textures: HashMap::new(),
            budget: Some(DEFAULT_TEXTURE_BUDGET),
            painted: HashSet::new(),
        }
    }
}

impl WidgetCache {
    /// Returns how many textures the `Widget`s of this cache hold: one per host painted and not
    /// released or evicted since.
    ///
    /// # Returns
    ///
    /// The number of `Widget` textures.
    pub fn texture_count(&self) -> usize {
        self.layers.textures.len()
    }

    /// Returns the memory the `Widget` textures of this cache use, at four bytes per physical
    /// pixel.
    ///
    /// # Returns
    ///
    /// The total size in bytes.
    pub fn texture_memory(&self) -> u64 {
        self.layers.textures.values().map(|t| t.bytes).sum()
    }

    /// Returns the texture memory budget.
    ///
    /// # Returns
    ///
    /// The most bytes of `Widget` texture kept, or `None` for no limit; [`DEFAULT_TEXTURE_BUDGET`]
    /// by default.
    pub fn texture_budget(&self) -> Option<u64> {
        self.layers.budget
    }

    /// Sets the texture memory budget.
    ///
    /// After each pass of [`draw_loop`](WidgetCache::draw_loop), while the `Widget` textures use
    /// more than the budget, the texture that was drawn least recently is freed, as long as it
    /// was not drawn on this pass (a hidden `Widget`'s, for example).  Each emits
    /// [`EngineEvent::TextureEvicted`].  The `Widget` is repainted when it is next shown.
    /// Textures drawn on this pass are never freed, so the budget can be exceeded while they
    /// alone use more.
    ///
    /// # Arguments
    ///
    /// * `budget` - The most bytes to keep, or `None` for no limit.
    pub fn set_texture_budget(&mut self, budget: Option<u64>) {
        self.layers.budget = budget;
    }

    /// Returns whether a `Widget` kept a texture of its own on the last pass of
    /// [`draw_loop`](WidgetCache::draw_loop).
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    ///
    /// # Returns
    ///
    /// `true` if it was drawn from its own texture; `false` if it was painted into an
    /// ancestor's texture, was not drawn, or does not exist.
    pub fn has_own_texture(&self, id: WidgetId) -> bool {
        self.layers.plan.is_host(id)
    }

    /// Forgets the texture of a removed `Widget`.
    ///
    /// # Arguments
    ///
    /// * `id` - The removed `Widget`.
    pub(super) fn forget_texture(&mut self, id: WidgetId) {
        self.layers.textures.remove(&id);
        self.layers.last_dirty.remove(&id);
        self.layers.pinned.remove(&id);
    }

    /// Starts a pass of [`draw_loop`](WidgetCache::draw_loop): counts it, and records which
    /// visible `Widget`s are invalidated, for [`CacheHint::Auto`].
    ///
    /// # Arguments
    ///
    /// * `layers` - The pass's drawing layers.
    pub(super) fn start_layer_pass(&mut self, layers: &[DrawLayer]) {
        self.layers.pass += 1;

        let pass = self.layers.pass;

        for &id in layers.iter().flat_map(|layer| &layer.ids) {
            if self.cache[id as usize].is_invalidated() || self.animating.contains(&id) {
                self.layers.last_dirty.insert(id, pass);
            }
        }
    }

    /// Returns whether a `Widget` may paint into its parent's host's texture.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget`.
    /// * `host` - The host of its parent's layer.
    ///
    /// # Returns
    ///
    /// `true` if its [`CacheHint`] allows it and nothing rules it out.
    fn may_merge(&self, id: WidgetId, host: WidgetId) -> bool {
        let widget = &self.cache[id as usize];
        let host_size = self.cache[host as usize].get_size();

        // An overlay is drawn outside its ancestors, and an empty host paints nothing.
        if widget.behavior().contains(Behavior::OVERLAY) || host_size.w == 0 || host_size.h == 0 {
            return false;
        }

        // A `Widget` whose painting a shared texture could not reproduce keeps its own.
        if self.layers.pinned.contains(&id) {
            return false;
        }

        match widget.cache_hint() {
            CacheHint::Own => false,
            CacheHint::Parent => true,
            _ => {
                let size = widget.get_size();
                let area = u64::from(size.w) * u64::from(size.h);
                let settled = self
                    .layers
                    .last_dirty
                    .get(&id)
                    .is_none_or(|&dirty| self.layers.pass - dirty >= AUTO_SETTLE_PASSES);

                // Scrolling moves the children within their parent, so they keep their own
                // textures and a scroll only copies them again.
                let parent = &self.cache[widget.get_parent() as usize];
                let scrolls =
                    parent.child_area().is_some() || parent.child_offset() != Point::new(0, 0);

                settled
                    && area <= AUTO_MAX_AREA
                    && !scrolls
                    && self.children_of(id).is_empty()
                    && !self.animating.contains(&id)
            }
        }
    }

    /// Splits the visible `Widget`s into layers.
    ///
    /// # Arguments
    ///
    /// * `layers` - The pass's drawing layers.
    ///
    /// # Returns
    ///
    /// The plan.
    fn plan_layers(&self, layers: &[DrawLayer]) -> Plan {
        let count = self.cache.len();
        let mut plan = Plan {
            host_of: vec![None; count],
            ..Plan::default()
        };
        // Each drawn `Widget`'s origin and visible part in window coordinates, worked out from
        // its parent's, which is always drawn first: the same as `absolute_origin` and
        // `visible_rect`, without walking the ancestors of every `Widget`.
        let mut origins = vec![Point::new(0, 0); count];
        let mut visible: Vec<Option<Rect>> = vec![None; count];

        for layer in layers {
            // The host of the `Widget` drawn just before; a layer's first `Widget` is a host.
            let mut previous: Option<WidgetId> = None;

            for &id in &layer.ids {
                let widget = &self.cache[id as usize];
                let parent = widget.get_parent();
                let parent_host = if parent == id {
                    None
                } else {
                    plan.host_of(parent)
                };
                let (origin, area) = match parent_host {
                    Some(_) => {
                        let base = origins[parent as usize];
                        let offset = self.cache[parent as usize].child_offset();
                        let own = widget.get_origin();
                        let origin =
                            Point::new(base.x + own.x - offset.x, base.y + own.y - offset.y);
                        let size = widget.get_size();
                        let full = Rect::new(origin.x, origin.y, size.w, size.h);
                        let area = if widget.behavior().contains(Behavior::OVERLAY) {
                            Some(full)
                        } else {
                            visible[parent as usize].and_then(|p| full.intersection(&p))
                        };

                        (origin, area)
                    }
                    None => (self.absolute_origin(id), self.visible_rect(id)),
                };

                origins[id as usize] = origin;
                visible[id as usize] = area;

                let host = match (previous, parent_host) {
                    (Some(previous), Some(parent_host))
                        if previous == parent_host && self.may_merge(id, parent_host) =>
                    {
                        parent_host
                    }
                    _ => id,
                };

                plan.host_of[id as usize] = Some(host);
                plan.drawn += 1;

                if host == id {
                    plan.hosts.push(id);
                } else {
                    let base = origins[host as usize];

                    plan.members.entry(host).or_default().push(Member {
                        id,
                        offset: Point::new(origin.x - base.x, origin.y - base.y),
                        clip: area
                            .filter(|r| r.w > 0 && r.h > 0)
                            .map(|r| Rect::new(r.x - base.x, r.y - base.y, r.w, r.h)),
                    });
                }

                previous = Some(host);
            }
        }

        plan
    }

    /// Renders a `Widget` and its descendants to an [`Image`], without the window.
    ///
    /// The `Widget` and each visible descendant (parents first, siblings in the order they were
    /// added) are painted the way they are painted into the window, state overlays included,
    /// each cropped to its ancestors within the subtree.  A hidden descendant, and everything
    /// below it, is left out.  The `Widget` itself is rendered even when it is hidden or lies
    /// outside the window.  Nothing is invalidated, and no texture is touched.
    ///
    /// # Arguments
    ///
    /// * `id` - The `Widget` to render.
    /// * `scale` - Physical pixels per logical pixel; a value that is not finite and above zero
    ///   counts as `1.0`.
    /// * `backend` - The backend that draws the picture.
    ///
    /// # Returns
    ///
    /// The picture, `size * scale` pixels in each dimension.
    ///
    /// # Errors
    ///
    /// Returns [`Error::UnknownWidget`] if `id` does not exist, [`Error::Image`] if the `Widget`
    /// has no area, or the backend's error.
    pub fn render_to_image(
        &mut self,
        id: WidgetId,
        scale: f32,
        backend: &mut dyn Backend,
    ) -> Result<Image, Error> {
        let root = self.get(id).ok_or(Error::UnknownWidget { id })?;
        let size = root.get_size();

        if size.w == 0 || size.h == 0 {
            return Err(Error::image(
                format!("widget {id}"),
                "the widget has no area to render",
            ));
        }

        let scale = sanitize_scale(scale);
        let origin = self.absolute_origin(id);
        let mut members = Vec::new();
        let mut clips: HashMap<WidgetId, Rect> = HashMap::new();
        let mut stack: Vec<WidgetId> = self.children_of(id).iter().rev().copied().collect();

        clips.insert(id, Rect::new(0, 0, size.w, size.h));

        while let Some(current) = stack.pop() {
            let widget = self.cache[current as usize].as_ref();

            if widget.is_hidden() {
                continue;
            }

            let at = self.absolute_origin(current);
            let offset = Point::new(at.x - origin.x, at.y - origin.y);
            let own = Rect::new(offset.x, offset.y, widget.get_size().w, widget.get_size().h);
            let parent_clip = clips.get(&widget.get_parent()).copied();
            let Some(clip) = parent_clip.and_then(|clip| clip.intersection(&own)) else {
                continue;
            };

            if clip.w == 0 || clip.h == 0 {
                continue;
            }

            clips.insert(current, clip);
            members.push((current, offset, clip));
            stack.extend(self.children_of(current).iter().rev());
        }

        let cache = &self.cache;
        let widget: &dyn Widget = cache[id as usize].as_ref();
        let adjust = self.paint_adjust();
        let image = backend.render_to_image(size, scale, &mut |p| {
            // High contrast and the text scale apply to the picture as to the window.
            adjust.run(p, |p| {
                paint::with_painting_direction(widget.is_rtl(), || {
                    widget.paint(p);
                    paint::state_overlay(p, widget);
                });

                for &(member, offset, clip) in &members {
                    let part: &dyn Widget = cache[member as usize].as_ref();
                    let mut merged = MergedPainter::new(p, offset, part.get_size(), clip);

                    paint::with_painting_direction(part.is_rtl(), || {
                        part.paint(&mut merged);
                        paint::state_overlay(&mut merged, part);
                    });
                }

                p.clip(None);
            });
        })?;

        self.queue_event(Event::Engine(EngineEvent::WidgetRendered { id }));

        Ok(image)
    }

    /// Paints the hosts that need it after the layers change or `Widget`s are invalidated, frees
    /// the textures of `Widget`s that now paint into a host, and enforces the texture budget.
    ///
    /// # Arguments
    ///
    /// * `layers` - The pass's drawing layers.
    /// * `backend` - The backend that owns the textures.
    ///
    /// # Returns
    ///
    /// `true` if anything was painted, or a texture changed hands, so the frame must be drawn.
    pub(super) fn paint_layers(&mut self, layers: &[DrawLayer], backend: &mut dyn Backend) -> bool {
        let previous = std::mem::take(&mut self.layers.plan);
        let mut plan = self.plan_layers(layers);
        let mut changed = self.release_merged(&previous, &plan, backend);
        let mut painted = false;
        let mut repaint = self.hosts_to_repaint(&plan);

        // A member that painted something a shared texture cannot reproduce is pinned to a
        // texture of its own, and the layers are planned again: at most once more per pass.
        for _ in 0..2 {
            let mut inexact = Vec::new();

            for &host in &plan.hosts {
                if repaint.contains(&host) {
                    inexact.extend(self.paint_host(host, plan.members_of(host), backend));
                    painted = true;
                }
            }

            if inexact.is_empty() {
                break;
            }

            self.layers.pinned.extend(inexact);

            let replanned = self.plan_layers(layers);

            changed |= self.release_merged(&plan, &replanned, backend);
            repaint = self.hosts_to_repaint(&replanned);
            plan = replanned;
        }

        #[cfg(all(feature = "devtools", debug_assertions))]
        {
            let mut hosts = vec![false; plan.host_of.len()];

            for &host in &self.layers.painted {
                if let Some(painted) = hosts.get_mut(host as usize) {
                    *painted = true;
                }
            }

            self.note_devtools_paint(&plan, &hosts);
        }

        // Every member painted with its host, so none is still waiting to be painted.
        for (id, host) in plan.host_of.iter().enumerate() {
            if host.is_some() {
                self.cache[id].set_invalidated(false);
            }
        }

        let pass = self.layers.pass;

        for host in &plan.hosts {
            if let Some(texture) = self.layers.textures.get_mut(host) {
                texture.last_drawn = pass;
            }
        }

        if changed {
            self.queue_event(Event::Engine(EngineEvent::LayersChanged {
                own: plan.hosts.len(),
                merged: plan.drawn - plan.hosts.len(),
            }));
        }

        self.layers.plan = plan;
        self.enforce_texture_budget(backend);

        painted || changed
    }

    /// Frees the textures of `Widget`s that kept one on the previous pass and now paint into a
    /// host.
    ///
    /// # Arguments
    ///
    /// * `previous` - The previous layers.
    /// * `plan` - The new layers.
    /// * `backend` - The backend that owns the textures.
    ///
    /// # Returns
    ///
    /// `true` if a `Widget` drawn on both passes moved to another layer.
    fn release_merged(&mut self, previous: &Plan, plan: &Plan, backend: &mut dyn Backend) -> bool {
        let mut changed = false;

        for (id, host) in plan.host_of.iter().enumerate() {
            let (id, Some(host)) = (id as WidgetId, *host) else {
                continue;
            };

            if previous.host_of(id).is_some_and(|before| before != host) {
                changed = true;
            }

            if host != id && self.layers.textures.remove(&id).is_some() {
                backend.release_widget(id);
            }
        }

        changed
    }

    /// Lists the hosts whose texture must be painted again: those invalidated themselves, those
    /// with an invalidated member, those without a texture, and those whose texture holds other
    /// members, or holds them in other places.  Empty hosts are never painted.
    ///
    /// # Arguments
    ///
    /// * `plan` - The new layers.
    ///
    /// # Returns
    ///
    /// The hosts to paint.
    fn hosts_to_repaint(&self, plan: &Plan) -> HashSet<WidgetId> {
        plan.hosts
            .iter()
            .copied()
            .filter(|&host| {
                let members = plan.members_of(host);
                let size = self.cache[host as usize].get_size();

                // An empty `Widget` has nothing to paint, and never gets a texture.
                if size.w == 0 || size.h == 0 {
                    return false;
                }

                self.cache[host as usize].is_invalidated()
                    || self
                        .layers
                        .textures
                        .get(&host)
                        .is_none_or(|texture| texture.members != members)
                    || members
                        .iter()
                        .any(|m| self.cache[m.id as usize].is_invalidated())
            })
            .collect()
    }

    /// Paints a host, then its members, into the host's texture.
    ///
    /// # Arguments
    ///
    /// * `host` - The host.
    /// * `members` - Its members, in drawing order.
    /// * `backend` - The backend that owns the texture.
    ///
    /// # Returns
    ///
    /// The members whose painting the shared texture could not reproduce.
    fn paint_host(
        &mut self,
        host: WidgetId,
        members: &[Member],
        backend: &mut dyn Backend,
    ) -> Vec<WidgetId> {
        let size = self.cache[host as usize].get_size();
        let mut inexact = Vec::new();

        if size.w == 0 || size.h == 0 {
            return inexact;
        }

        let cache = &self.cache;
        let widget: &dyn Widget = cache[host as usize].as_ref();
        let adjust = self.paint_adjust();

        backend.paint_widget(host, size, &mut |p| {
            // High contrast and the text scale (see the `preferences` module) adjust every call.
            adjust.run(p, |p| {
                paint::with_painting_direction(widget.is_rtl(), || {
                    widget.paint(p);
                    paint::state_overlay(p, widget);
                });

                for member in members {
                    let Some(clip) = member.clip else {
                        continue;
                    };
                    let part: &dyn Widget = cache[member.id as usize].as_ref();
                    let mut merged = MergedPainter::new(p, member.offset, part.get_size(), clip);

                    paint::with_painting_direction(part.is_rtl(), || {
                        part.paint(&mut merged);
                        paint::state_overlay(&mut merged, part);
                    });

                    if merged.inexact {
                        inexact.push(member.id);
                    }
                }

                if !members.is_empty() {
                    p.clip(None);
                }
            });
        });

        let physical = to_physical_size(size, backend.scale_factor());

        self.layers.painted.insert(host);
        self.layers.textures.insert(
            host,
            TextureEntry {
                bytes: u64::from(physical.w) * u64::from(physical.h) * 4,
                last_drawn: self.layers.pass,
                members: members.to_vec(),
            },
        );

        inexact
    }

    /// Frees the least recently drawn textures not drawn on this pass while the textures use
    /// more than the budget, emitting [`EngineEvent::TextureEvicted`] for each.
    ///
    /// # Arguments
    ///
    /// * `backend` - The backend that owns the textures.
    fn enforce_texture_budget(&mut self, backend: &mut dyn Backend) {
        let Some(budget) = self.layers.budget else {
            return;
        };
        let mut total = self.texture_memory();

        if total <= budget {
            return;
        }

        let pass = self.layers.pass;
        let mut candidates: Vec<(u64, WidgetId, u64)> = self
            .layers
            .textures
            .iter()
            .filter(|(_, t)| t.last_drawn < pass)
            .map(|(&id, t)| (t.last_drawn, id, t.bytes))
            .collect();

        candidates.sort_unstable();

        for (_, id, bytes) in candidates {
            if total <= budget {
                break;
            }

            self.layers.textures.remove(&id);
            backend.release_widget(id);
            total -= bytes;
            self.queue_event(Event::Engine(EngineEvent::TextureEvicted { id, bytes }));
        }
    }
}

/// The [`Painter`] a member paints through: it moves every call to the member's place in the
/// host's texture, and keeps it inside the member's visible part.
///
/// A few calls can't be reproduced in a shared texture: making pixels transparent after
/// something was drawn (they would show the host, not what is beneath it), translucent fills
/// (they replace the host's pixels instead of blending over them), and the washes, dithers and
/// inverted images that depend on what is beneath or on pixel parity.  Those mark the painter
/// `inexact`, and the member is given a texture of its own.
struct MergedPainter<'a> {
    /// The host's painter.
    inner: &'a mut dyn Painter,
    /// The member's upper left-hand corner in the host's texture.
    offset: Point,
    /// The member's whole area in the host's texture.
    area: Rect,
    /// The member's visible part in the host's texture.
    clip: Rect,
    /// `false` while the current clip leaves nothing to draw.
    open: bool,
    /// Whether anything was drawn yet.
    drawn: bool,
    /// Whether a call could not be reproduced exactly.
    inexact: bool,
}

impl<'a> MergedPainter<'a> {
    /// Creates the painter, clipped to the member's visible part.
    ///
    /// # Arguments
    ///
    /// * `inner` - The host's painter.
    /// * `offset` - The member's upper left-hand corner in the host's texture.
    /// * `size` - The member's size.
    /// * `clip` - The member's visible part in the host's texture.
    ///
    /// # Returns
    ///
    /// The painter.
    fn new(inner: &'a mut dyn Painter, offset: Point, size: Size, clip: Rect) -> Self {
        inner.clip(Some(clip));

        Self {
            inner,
            offset,
            area: Rect::new(offset.x, offset.y, size.w, size.h),
            clip,
            open: true,
            drawn: false,
            inexact: false,
        }
    }

    /// Moves a rectangle from the member's coordinates to the host's.
    ///
    /// # Arguments
    ///
    /// * `r` - A rectangle relative to the member.
    ///
    /// # Returns
    ///
    /// The rectangle relative to the host.
    fn moved(&self, r: Rect) -> Rect {
        Rect::new(r.x + self.offset.x, r.y + self.offset.y, r.w, r.h)
    }

    /// Moves a point from the member's coordinates to the host's.
    ///
    /// # Arguments
    ///
    /// * `p` - A point relative to the member.
    ///
    /// # Returns
    ///
    /// The point relative to the host.
    fn moved_point(&self, p: Point) -> Point {
        Point::new(p.x + self.offset.x, p.y + self.offset.y)
    }

    /// Records a drawing call, and returns whether it should reach the host's painter.
    ///
    /// # Returns
    ///
    /// `true` unless the clip leaves nothing to draw.
    fn draw(&mut self) -> bool {
        self.drawn = true;
        self.open
    }

    /// Paints a fill that may not be opaque.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The area, relative to the host.
    /// * `color` - The fill color.
    fn fill_area(&mut self, bounds: Rect, color: Color) {
        if color.a == 255 {
            if self.draw() {
                self.inner.fill_rect(bounds, color);
            }
        } else if color.a > 0 || self.drawn {
            // Transparent before anything is drawn shows the host, as a texture of its own would.
            self.inexact = true;
        }
    }
}

impl Painter for MergedPainter<'_> {
    /// Returns the host painter's cache policy.
    ///
    /// # Returns
    ///
    /// The policy.
    fn cache_policy(&self) -> CachePolicy {
        self.inner.cache_policy()
    }

    /// Returns the host painter's scale factor.
    ///
    /// # Returns
    ///
    /// The scale factor.
    fn scale_factor(&self) -> f32 {
        self.inner.scale_factor()
    }

    /// Fills the member's area.
    ///
    /// # Arguments
    ///
    /// * `color` - The fill color.
    fn fill(&mut self, color: Color) {
        self.fill_area(self.area, color);
    }

    /// Fills a rectangle of the member.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle, relative to the member.
    /// * `color` - The fill color.
    fn fill_rect(&mut self, bounds: Rect, color: Color) {
        self.fill_area(self.moved(bounds), color);
    }

    /// Makes a rectangle transparent: nothing to do before anything is drawn.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle, relative to the member.
    fn erase_rect(&mut self, bounds: Rect) {
        self.fill_area(self.moved(bounds), Color::RGBA(0, 0, 0, 0));
    }

    /// Outlines a rectangle of the member.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle, relative to the member.
    /// * `color` - The line color.
    fn rect(&mut self, bounds: Rect, color: Color) {
        if self.draw() {
            self.inner.rect(self.moved(bounds), color);
        }
    }

    /// Draws a line in the member.
    ///
    /// # Arguments
    ///
    /// * `from` - The start, relative to the member.
    /// * `to` - The end, relative to the member.
    /// * `color` - The line color.
    fn line(&mut self, from: Point, to: Point, color: Color) {
        if self.draw() {
            self.inner
                .line(self.moved_point(from), self.moved_point(to), color);
        }
    }

    /// Draws text in the member.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The text's area, relative to the member.
    /// * `style` - The font and alignment.
    /// * `color` - The text color.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The size of the drawn text.
    fn text(&mut self, bounds: Rect, style: &TextStyle, color: Color, msg: &str) -> Size {
        if self.draw() {
            self.inner.text(self.moved(bounds), style, color, msg)
        } else {
            Size::new(
                self.inner.text_width(style, msg),
                self.inner.line_height(style),
            )
        }
    }

    /// Measures a line of text with the host's painter.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    ///
    /// # Returns
    ///
    /// The line height in pixels.
    fn line_height(&mut self, style: &TextStyle) -> u32 {
        self.inner.line_height(style)
    }

    /// Measures text with the host's painter.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `msg` - The text.
    ///
    /// # Returns
    ///
    /// The width in pixels.
    fn text_width(&mut self, style: &TextStyle, msg: &str) -> u32 {
        self.inner.text_width(style, msg)
    }

    /// Asks the host's painter whether a font has a glyph.
    ///
    /// # Arguments
    ///
    /// * `style` - The font.
    /// * `c` - The character.
    ///
    /// # Returns
    ///
    /// `true` if the font can draw `c`.
    fn has_glyph(&mut self, style: &TextStyle, c: char) -> bool {
        self.inner.has_glyph(style, c)
    }

    /// Draws an image in the member.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    /// * `bounds` - Where to draw it, relative to the member.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns the host painter's error.
    fn image(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        if self.draw() {
            self.inner.image(path, self.moved(bounds))
        } else {
            Ok(())
        }
    }

    /// Measures an image with the host's painter.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    ///
    /// # Returns
    ///
    /// The image's size.
    ///
    /// # Errors
    ///
    /// Returns the host painter's error.
    fn image_size(&mut self, path: &str) -> Result<Size, Error> {
        self.inner.image_size(path)
    }

    /// Draws part of an image in the member.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    /// * `source` - The part of the image, or `None` for all of it.
    /// * `bounds` - Where to draw it, relative to the member.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns the host painter's error.
    fn image_part(&mut self, path: &str, source: Option<Rect>, bounds: Rect) -> Result<(), Error> {
        if self.draw() {
            self.inner.image_part(path, source, self.moved(bounds))
        } else {
            Ok(())
        }
    }

    /// Marks the member as needing a texture of its own; an inverted image depends on what is
    /// beneath it.
    ///
    /// # Arguments
    ///
    /// * `path` - The image.
    /// * `bounds` - Where to draw it, relative to the member.
    ///
    /// # Returns
    ///
    /// `Ok(())`.
    ///
    /// # Errors
    ///
    /// Never fails.
    fn image_inverted(&mut self, path: &str, bounds: Rect) -> Result<(), Error> {
        let _ = (path, bounds);

        self.inexact = true;
        Ok(())
    }

    /// Marks the member as needing a texture of its own; a dither's pattern depends on where
    /// the texture starts.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The area, relative to the member.
    /// * `first` - The first color.
    /// * `second` - The second color.
    fn dither(&mut self, bounds: Rect, first: Color, second: Color) {
        let _ = (bounds, first, second);

        self.inexact = true;
    }

    /// Marks the member as needing a texture of its own; the overlay depends on what is
    /// beneath it.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The area, relative to the member.
    /// * `color` - The color.
    fn dither_overlay(&mut self, bounds: Rect, color: Color) {
        let _ = (bounds, color);

        self.inexact = true;
    }

    /// Marks the member as needing a texture of its own; a wash depends on what is beneath it.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The area, relative to the member.
    /// * `color` - The color.
    fn wash(&mut self, bounds: Rect, color: Color) {
        let _ = (bounds, color);

        self.inexact = true;
    }

    /// Limits drawing to a rectangle of the member, always within its visible part.
    ///
    /// # Arguments
    ///
    /// * `bounds` - The rectangle relative to the member, or `None` for the whole visible part.
    fn clip(&mut self, bounds: Option<Rect>) {
        let clip = match bounds {
            Some(bounds) => self.moved(bounds).intersection(&self.clip),
            None => Some(self.clip),
        };

        self.open = clip.is_some();

        if let Some(clip) = clip {
            self.inner.clip(Some(clip));
        }
    }

    /// Marks the member as needing a texture of its own, and offers no native target: native
    /// drawing would not be moved to the member's place in the host's texture.
    ///
    /// # Returns
    ///
    /// `None`.
    fn native_target(&mut self) -> Option<&mut dyn std::any::Any> {
        self.inexact = true;
        None
    }

    /// Draws a mesh in the member, every corner moved to the member's place.  A mesh blends
    /// over what is beneath, as it would over the member's own texture, so it is reproduced
    /// exactly.
    ///
    /// # Arguments
    ///
    /// * `vertices` - The corners, relative to the member.
    /// * `indices` - Three per triangle.
    /// * `texture` - The texture, or `None`.
    ///
    /// # Returns
    ///
    /// `Ok(())` once drawn.
    ///
    /// # Errors
    ///
    /// Returns the host painter's error.
    fn draw_mesh(
        &mut self,
        vertices: &[MeshVertex],
        indices: &[u32],
        texture: Option<MeshTexture>,
    ) -> Result<(), Error> {
        if !self.draw() {
            return Ok(());
        }

        let shift = crate::geometry::Vector::from(self.offset);
        let moved: Vec<MeshVertex> = vertices
            .iter()
            .map(|v| MeshVertex::new(v.position + shift, v.color, v.uv))
            .collect();

        self.inner.draw_mesh(&moved, indices, texture)
    }

    /// Creates a mesh texture with the host's painter.
    ///
    /// # Arguments
    ///
    /// * `size` - Its size.
    /// * `rgba` - Its pixels.
    ///
    /// # Returns
    ///
    /// The texture.
    ///
    /// # Errors
    ///
    /// Returns the host's painter's error.
    fn create_mesh_texture(&mut self, size: Size, rgba: &[u8]) -> Result<MeshTexture, Error> {
        self.inner.create_mesh_texture(size, rgba)
    }

    /// Replaces part of a mesh texture with the host's painter.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    /// * `area` - The part to replace, in texels.
    /// * `rgba` - The new pixels.
    ///
    /// # Returns
    ///
    /// `Ok(())` once replaced.
    ///
    /// # Errors
    ///
    /// Returns the host's painter's error.
    fn update_mesh_texture(
        &mut self,
        texture: MeshTexture,
        area: Rect,
        rgba: &[u8],
    ) -> Result<(), Error> {
        self.inner.update_mesh_texture(texture, area, rgba)
    }

    /// Frees a mesh texture with the host's painter.
    ///
    /// # Arguments
    ///
    /// * `texture` - The texture.
    fn free_mesh_texture(&mut self, texture: MeshTexture) {
        self.inner.free_mesh_texture(texture);
    }
}
