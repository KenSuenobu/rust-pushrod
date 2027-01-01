---
sidebar_position: 8
title: Resources
description: Load a resource file from disk or embed it in the executable, then get strings, images, icons, files, menus, alerts, and forms by typed ID. Stack sets so an application overrides a library's defaults.
---

# Resources

An application's text, pictures, icons, and data files belong with its user interface, not scattered across the disk or hard-coded. You **load a resource file once** and ask for each piece **by ID**, the way GEM, the Macintosh, and Windows applications do. A `Resources` value holds the loaded file (a *set*), and the `Engine` owns the one you give it.

```mermaid
flowchart LR
    F["app.prsc<br/>(file or include_bytes!)"] --> R["Resources"]
    L["library.prsc"] -->|"with_fallback"| R
    R --> E["Engine::set_resources"]
    E -->|"ResourcesLoaded"| EV["Engine event"]
    E --> G["engine.resources() / ui.resources()"]
    G --> S["string(StringId)"]
    G --> I["image(ImageId)"]
    G --> B["form(FormId) / load_resource_form"]
```

## Loading

```rust
use pushrod::resource::Resources;

// From a file ...
let from_file = Resources::load("app.prsc")?;

// ... or embedded in the executable: one binary, nothing to install beside it.
let embedded = Resources::from_bytes(include_bytes!("app.prsc"))?;
# Ok::<(), pushrod::error::Error>(())
```

Both give the same results. The data is checked once at load and returns `Result`: a missing file, a wrong magic, a truncated or inconsistent file is an `Error::FormFile`, never a panic. Dropping the set frees it.

Give the set to the engine so callbacks can reach it:

```rust,ignore
engine.set_resources(embedded);

// In a callback:
let text = ui.resources().string(strings::HELLO);
```

`Engine::set_resources` queues `EngineEvent::ResourcesLoaded { sets }`, and, if it replaced sets, `EngineEvent::ResourcesFreed { sets }` first. `Engine::clear_resources` frees them. See [Engine events](../events/engine-events.md).

## Reading the file from disk while developing

`Resources::load_dev(path, embedded)` reads the file from `path` in a debug build, so an edit reaches the application without a rebuild, and uses the `embedded` bytes when the file is missing (after logging a warning) and in every release build. It returns the resources and a `ResourceSource` that says which one it used. The `PUSHROD_RESOURCES` environment variable replaces `path` in a debug build. Chassis's generated code calls it: see [Hot reload](../chassis/hot-reload.md).

```rust,ignore
use pushrod::resource::{ResourceSource, Resources};

let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("app.prsc");
let (resources, source) = Resources::load_dev(path, include_bytes!("../app.prsc"))?;

if let ResourceSource::Disk(path) = source {
    println!("forms read from {}", path.display());
}
```

## Choosing the language at startup

A resource file can carry its strings in several languages (see [Translations](./form-file-format.md#translations)). Load it in one language with `Resources::load_localized` or `Resources::from_bytes_localized`: every string, alert, and form from the set then shows that language's text, and a string with no translation shows its default text.

```rust,ignore
use pushrod::resource::Resources;

// The language of the user's locale, such as "fr".
let language = engine.locale().language().to_string();
let resources = Resources::from_bytes_localized(include_bytes!("app.prsc"), &language)?;

engine.set_resources(resources);
```

To change the language later, load the set again in the new language and give it to the engine.

## Getting resources by ID

One typed getter per kind. Each returns `None` when no set has that ID.

| Getter | Returns |
| --- | --- |
| `string(StringId)` | `&str` |
| `image(ImageId)` | `ImageHandle` (shared bytes and a texture cache key) |
| `icon(IconId)` | `IconHandle` (`image`, `mask`, `selected`, `caption`) |
| `file(FileId)` | `&[u8]` |
| `menu(MenuId)` | `&MenuResource`; build its widgets with [`menu_bar_from_resource`](../widgets/menu-bar-and-menus.md#loading-a-menu-from-resources) |
| `alert(AlertId)` | `&AlertResource` |
| `image_list(ImageListId)` | `&ImageList`: icons by name at one size; see [Image lists and icons](./image-lists-and-icons.md) |
| `form(FormId)` | the set and form name; build it with `Engine::load_resource_form(FormId)` |

IDs are [typed per kind](./generate-id-constants-from-a-form-file.md), so `resources.image(strings::HELLO)` does not compile.

`engine.load_resource_form(forms::MAIN)` builds the widget tree through the [widget registry](./widget-registry-and-factory.md) and returns a [`FormHandle`](./loading-forms.md).

### Images

`image` returns the same shared handle every time: cloning it shares the bytes, `ImageHandle::is_same` tells whether two handles are one image, and `ImageHandle::key` is the name a backend caches its GPU texture under, so an image used by many widgets is uploaded once.

The key is also an image path: any widget that takes one draws the resource when given the key, because every painter looks a path up in `pushrod::image_data` (images held in memory) before opening a file.

```rust
use pushrod::resource::{ImageId, Resources};
use pushrod_widgets::image_widget::ImageWidget;

fn logo(resources: &Resources, id: ImageId) -> Option<ImageWidget> {
    resources.image(id).map(|handle| ImageWidget::new(handle.key()))
}
```

`pushrod::image_data::register(bytes)` stores any encoded image in memory and returns its key, made from the bytes, so the same picture always gets the same key and a changed picture a new one.

## Stacking sets

`Resources::with_fallback(other)` appends the sets of `other` after this manager's own. Lookups search the sets in order, so an application set overrides a library set that ships defaults:

```rust
use pushrod::resource::Resources;

fn build(app: &[u8], library: &[u8]) -> pushrod::error::Result<Resources> {
    Ok(Resources::from_bytes(app)?.with_fallback(Resources::from_bytes(library)?))
}
```

IDs are numbers in each file, so a library and an application that use the same ID are the same slot: the application's wins.

## Finding by name

`resources.find::<ImageId>("LOGO")` returns an ID from a resource's name, for tools and debugging. Applications use the generated constants.

## Example

`cargo run --example resources` loads two sets, stacks them, and prints a string, an image's key, and a file.

## Not yet

Hot reload is a later addition. Form properties can refer to a string, an image, or an icon by ID (the **String**, **Image resource**, and **Icon resource** value kinds); see [Loading forms](./loading-forms.md).
