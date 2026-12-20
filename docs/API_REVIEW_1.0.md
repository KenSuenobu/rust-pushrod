# API freeze review for Pushrod 1.0

The review that closes Pushrod 1.0 ([#485](https://github.com/KenSuenobu/rust-pushrod/issues/485)).
From 1.0 on, Pushrod follows semantic versioning: nothing public in `pushrod`, `pushrod-widgets`
or `pushrod-sdl2`, and nothing in the form file format, breaks until 2.0. This document lists
every public item that changed for 1.0 and why, the items deliberately left frozen, and how each
planned 1.x addition fits without a breaking change.

The rules that follow from it (semver, the minimum Rust version, the form format promise) are on
the documentation site's [Stability and versioning](../pushrod-docs/docs/stability-and-versioning.md)
page.

```mermaid
flowchart LR
    A[Public item] --> B{Will it grow in 1.x?}
    B -->|No: a complete set| C[Frozen as is]
    B -->|Yes, enum| D["#[non_exhaustive]"]
    B -->|Yes, struct| E["#[non_exhaustive] + constructor or with_* builders"]
    A --> F{Implemented outside Pushrod?}
    F -->|Not supported| G[Sealed trait]
    F -->|Supported: Backend, Widget, Layout...| H[New methods only with defaults]
```

## How the rules are applied

- **Enums that will grow** are `#[non_exhaustive]`: a `match` outside the crate needs a `_` arm,
  so a 1.x variant doesn't break it.
- **Structs that will grow** are `#[non_exhaustive]`: their fields stay public to read and assign,
  but code outside the crate builds them with a constructor (`new`), `Default` plus field
  assignments, or `with_*` builders, so a 1.x field (with a default) doesn't break it.
- **Traits that only Pushrod implements** are sealed.
- **Traits that others implement** (`Backend`, `Widget`, `Composite`, `Layout`, `Painter`,
  `Controller`, `Command`, `Persist`, `ListModel`, `TableModel`, `Validator`, `TextLayout`,
  `TextGeometry`) grow only through methods with default implementations.
- **Dependency types** that appear in the public API are re-exported, so callers name the same
  version Pushrod was built with.
- **`cargo semver-checks`** runs in CI on every pull request and push, against the latest release
  on crates.io (the `semver` job in `.github/workflows/ci.yml`).

## Items changed for 1.0

The crates' version goes from 0.4.18 to 0.5.0 for these changes, because they break code that
built the structs with literals or matched the enums exhaustively.

### `pushrod` (core)

| Item | Change | Why |
|---|---|---|
| `registry::PropertyValue`, `properties::PropertyKind` | `#[non_exhaustive]` | New property value kinds (bindings #98, theming) |
| `properties::Property` | `#[non_exhaustive]`; `Property::new` and the typed constructors already build it | A property may gain a range or a read-only flag |
| `action::ActionGroup` | `#[non_exhaustive]`; built only by `Actions::add_group` | A group may gain settings, such as allowing none checked |
| `registry::EventInfo`, `registry::PayloadField` | `#[non_exhaustive]`; new `const fn` `EventInfo::new`, `EventInfo::default_event`, `EventInfo::with_callback`, `PayloadField::new` | Introspection may describe more about an event (callback handles #99) |
| `form::FormValue`, `form::Property`, `form::SymbolKind` | `#[non_exhaustive]` | The form format may add value kinds, property tags and symbol kinds in 1.x |
| `form::ObjectRecord`, `ValidatorRecord`, `ValidationSettingsRecord`, `ChildLayout`, `FormEntry`, `ImageEntry`, `Symbol`, `FormFile` | `#[non_exhaustive]` | New optional record data in 1.x (layers #113, right-to-left #471); `ObjectRecord::new`, `ChildLayout::default` and `FormFile::new` already build them |
| `form::LayoutSpec` | `#[non_exhaustive]`; new `LayoutSpec::new` | Layout kinds may take more settings |
| `form::Resources`, `ResourceEntry` | `#[non_exhaustive]` | New resource tables (theming) |
| `form::IconResource`, `FileResource`, `MenuResource`, `AlertResource` | `#[non_exhaustive]`; new `new` constructor each | Resources may gain optional data (an alert's default button, a menu's mnemonic) |
| `form::MenuItem`, `form::MenuKind`, `form::AlertKind` | `#[non_exhaustive]`; `MenuItem::Command` and `MenuItem::Submenu` are `#[non_exhaustive]` variants too, with new `MenuItem::submenu`, `MenuItem::with_shortcut` and `MenuItem::with_enabled` | Context menus and checkable items may add variants; a menu item may gain a mnemonic, a checked state or an icon |
| `form::validation::Rule`, `When`, `Message` | `#[non_exhaustive]` | Form validation (#466) gains rules and timings |
| `form::validation::ValidationError` | `#[non_exhaustive]`; new `ValidationError::new` | Errors may gain a severity |
| `form::validation::FieldValidation` | `#[non_exhaustive]` | Fields may gain settings |
| `state::StateValue` | `#[non_exhaustive]` | Remembered state may store more kinds of value |
| `accessibility::AccessAction`, `AccessActionKind` | `#[non_exhaustive]` | Platform screen-reader adapters (1.x) bring more actions |
| `accessibility::AccessInfo`, `AccessNode`, `AccessUpdate` | `#[non_exhaustive]` | The adapters may need more node data; see [Accessibility](#accessibility) |
| `animation::Easing` | `#[non_exhaustive]` | More curves |
| `layout::Align` | `#[non_exhaustive]` | A baseline alignment may come with right-to-left layout (#471) |
| `drawing_mode::DrawingMode`, `DrawingModeReason` | `#[non_exhaustive]` | More feedback modes and reasons |
| `appearance::StateStyle` | `#[non_exhaustive]`; new `with_background`, `with_foreground`, `with_border_color`, `with_border_width`, `with_font` | Theming (Epic 8) adds style fields |
| `appearance::Appearance` | `#[non_exhaustive]` | Theming may add states |
| `cache::ModalStyle` | `#[non_exhaustive]`; new `with_shade`, `with_blur`, `with_border`, `with_outlined`, `with_gap` | Theming |
| `action::Action` | `#[non_exhaustive]` | Bindings (#98) and callback handles (#99) |
| `backend::headless::HeadlessBackend`, `RecordingPainter` | `#[non_exhaustive]` | They record one more thing for each new `Backend` or `Painter` method; build them with `new` or `default` |
| `resource::ResourceKind` | Sealed | Only Pushrod's resource ID types implement it, so a resource kind or method can be added |
| `pushrod::regex` | New re-export | `Rule::Pattern` holds a `regex::Regex` |
| `pushrod::accesskit` | New re-export (with the `accesskit` feature) | `AccessUpdate::to_accesskit` returns an `accesskit::TreeUpdate` |
| `backend::Backend` | Documented growth rule | See [The backend trait](#the-backend-trait) |

### `pushrod-widgets`

| Item | Change | Why |
|---|---|---|
| `AlertParts`, `ContainerParts`, `FileChooserParts`, `ImageButtonParts`, `ListViewParts`, `MenuBarParts`, `MenuParts`, `ScrollBarParts`, `SplitViewParts`, `StatusBarParts`, `TabViewParts`, `TableViewParts`, `ToolbarParts` | `#[non_exhaustive]` | A composite may gain a part; only the widget builds its parts |
| `list_view::RowStyle` | `#[non_exhaustive]`; new `with_font`, `with_color`, `with_background`, `with_icon`, `with_indent` | Rows may gain style fields (theming) |
| `table_view::TableColumn`, `SortChanged`, `ColumnResized` | `#[non_exhaustive]` | Columns and their events may carry more |
| `alert::AlertKind`, `file_chooser::FileChooserMode`, `container::ContentSize`, `menu::MenuItemKind`, `text_field::Accessory` | `#[non_exhaustive]` | More alert kinds, a folder chooser, more content sizing, checkable menu items, more accessory buttons |
| `AlertExt`, `FileChooserExt` | Sealed | Only `Ui` implements them, so methods can be added |

### `pushrod-sdl2`

| Item | Change | Why |
|---|---|---|
| `ImageLimits` | `#[non_exhaustive]`; new `with_scale_oversized`, `with_max_decode_pixels` | More limits (texture budget, #113) |
| `font::FontCacheStats` | `#[non_exhaustive]` | More counters |
| `pushrod_sdl2::sdl2` | New re-export | The painter and the image and texture caches take and return `sdl2` types |

## Items frozen as they are

These are complete sets or plain values; they stay exhaustive, so applications can match and build
them directly. Changing one waits for 2.0.

- Geometry and color: `Point`, `Vector`, `Size`, `Rect`, `Color`, `Margin`, `Alignment`,
  `SizeHint`, `LayoutParams`, `ChildInfo`.
- Typed IDs: `ActionId`, `ActionGroupId`, `AnimationId`, `CallbackId`, `FilterId`, `TimerId`,
  `FormIndex`, `FormId`, `StringId`, `ImageId`, `IconId`, `FileId`, `MenuId`, `AlertId`.
- Complete sets: `Weekday`, `DateOrder`, `LayoutDirection`, `SplitDirection`, `Toggled`,
  `design::Handle`, `AccessorySide`, `Validity`, `PasteLineBreaks`, `PasteOverflow`,
  `ScrollBars`.
- Plain data: `NumericValue`, `TextSelection`, `Shortcut`, `CustomEvent`, `PointerBitmap`,
  `IconHandle`, `WindowPlacement` (see the multi-window review), `TextEdit`, `Snap`, `Placement`,
  `TextStyle`, `PaneState`, `file_chooser::listing::Entry`, and the text layout data
  (`FontData`, `PositionedGlyph`, `GlyphRun`, `Line`, `LaidOut`, `GlyphBitmap`, `AtlasSlot`,
  `GlyphBlock`).
- Enums that were already `#[non_exhaustive]`: `Event`, `EventKind`, `InputEvent`, `EngineEvent`,
  `EngineEventKind`, `Error`, `FormError`, `Key`, `MouseButton`, `PointerShape`, `Role`, and the
  rest marked before this review.

## The backend trait

`Backend` grows only through methods with default implementations, so `pushrod-sdl3`
(10.5, #135) can arrive in a 1.x without breaking `pushrod-sdl2` or any other 1.0 backend. The rule
is written on the trait (`src/backend/mod.rs`, "Growing the trait"), and
`tests/backend_required_only.rs` implements only the required methods: a required method added by
mistake stops it compiling. No SDL type appears in `pushrod` or `pushrod-widgets`; `pushrod-sdl2`
converts at its edge.

## The form file format

Version 1 is frozen at 1.0 (`docs/FORM_FORMAT.md`, "Compatibility promise"). The committed samples
in `tests/forms/v1/` are read by `tests/form_v1_samples.rs` (into a `FormFile`, compared with what
they were written from) and by `pushrod-widgets/tests/form_loader.rs` (loaded into widgets). The
record structs are `#[non_exhaustive]` above, so a 1.x record can carry a new optional field.

## Planned 1.x additions

| Addition | Fits without a breaking change? | How |
|---|---|---|
| Multiple windows (#82, shape in #484) | Yes | Shipped; the "1.0 API review" table in [`docs/specs/windows.md`](specs/windows.md) |
| Context menus, text area (if they slip) | Yes | New widgets and `MenuKind::Context` exist; `MenuItem` and `MenuItemKind` are `#[non_exhaustive]` |
| Combo box (#53) | Yes | Shipped as a new widget type, with a new `open_passive_popup` |
| Spin box (#49) | Yes | Shipped as a new widget type and registry name; `PropertyValue` is `#[non_exhaustive]` |
| Event filters (#95) | Yes | Shipped; `FilterTarget` is `#[non_exhaustive]` |
| Callback handles (#99) | Yes | `CallbackId` exists; new `Engine` methods are additions; `EventInfo` is `#[non_exhaustive]` |
| Bindings (#98) | Yes | Shipped as new `Engine` and `Ui` methods; `Action` and `PropertyValue` are `#[non_exhaustive]` |
| Layers and texture budget (#113) | Yes | `CacheHint` was `#[non_exhaustive]`; `ImageLimits` now is; `Backend::release_widget` has a default |
| Form validation (#466) | Yes | `Rule`, `When`, `Message`, `ValidationError`, `FieldValidation` and the validator records are `#[non_exhaustive]` |
| Right-to-left layout (#471) | Yes | `LayoutDirection` exists; `Align` and `ChildLayout` are `#[non_exhaustive]` |
| Theming (Epic 8) | Yes | `StateStyle`, `Appearance`, `ModalStyle`, `RowStyle` are `#[non_exhaustive]` with builders; all drawing goes through `paint` |
| `pushrod-sdl3` (#135) | Yes | A new crate implementing `Backend`; see [The backend trait](#the-backend-trait) |

## Accessibility

The screen-reader adapters for each platform come in 1.x. They fit the 1.0 API: a backend
receives an `AccessUpdate` through `Backend::publish_accessibility` (a default method), converts it
with `AccessUpdate::to_accesskit` (re-exported `accesskit`), and reports requests as
`InputEvent::AccessibilityActivated` and `InputEvent::AccessAction`. `AccessInfo`, `AccessNode`,
`AccessUpdate`, `AccessAction` and `AccessActionKind` are now `#[non_exhaustive]`, so an adapter
that needs more node data or more actions adds them in a minor release.

## Out of scope

A `no_std` core (#107) is dropped: the core requires `std`.
