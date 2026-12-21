---
sidebar_position: 11
title: Image lists and icons
description: An image list is a named set of icons at one size, stored in the resource file. Buttons, menu items, toolbar actions, and list rows take an icon from it by name with icon("save"), and the bundled pushrod-icons set supplies the common actions and arrows.
---

# Image lists and icons

Visual Basic and Delphi had an **image list**: one component holding a form's icons, which buttons, menus, toolbars, and tree views referred to. Pushrod has the same thing. An `ImageList` is a named, ordered set of icons at one logical size, each with a 1x image and an optional 2x image for high-DPI displays. It is stored in the resource file and loaded by typed ID, or built in code.

Once a list is **installed**, any widget that takes an image path takes an icon by name: `icon("save")`. The bundled **`pushrod-icons`** crate is a ready-made list of the common actions and arrows, so an application has icons from the first line.

![The Image List and Icons page of the Showcase: a toolbar of icon buttons, an Edit menu, Save, Edit (checked, so its icon is white), and a disabled Remove button, a tree of list rows with icons, five icons at 24 pixels, and the icon set with every name](/img/screenshots/image-list-and-icons.png)

```mermaid
flowchart LR
    F["Resource file<br/>image_lists table"] -->|"Resources::image_list(ImageListId)"| L["ImageList"]
    P["pushrod-icons<br/>image_list(16)"] --> L
    L -->|"install()"| R["Installed icons, by name"]
    W["ImageButton / MenuItem /<br/>Action / RowStyle"] -->|"icon(&quot;save&quot;)"| R
    R -->|"1x or 2x, tinted to<br/>the text color"| D["Painter"]
```

## Icons by name

`pushrod::resource::icon(name)` makes an **icon reference**, `"icon:save"`. Pass it wherever a widget takes an image path:

| Widget | How it takes the icon |
| --- | --- |
| `ImageButton` | `ImageButton::new(icon("save"), "Save")` |
| `MenuItem` | `MenuItem::new("_Save").icon(icon("save"))`, drawn in the gutter where a check mark goes; `MenuItem::from_action` copies the action's icon |
| `Toolbar` | `Action::new("Save").icon(&icon("save"))`; the toolbar's button shows it |
| `ListView` rows | `RowStyle::default().with_icon(icon("save"))` from a `row_style` callback |
| Trees | List rows with an indent per level and an icon each (`with_indent`, `with_icon`) |

```rust checked title="src/main.rs"
use pushrod::action::Action;
use pushrod::resource::icon;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::list_view::RowStyle;
use pushrod_widgets::menu::MenuItem;

fn main() {
    // Make the bundled icons available by name, at 16 logical pixels.
    pushrod_icons::install(16);

    let button = ImageButton::new(icon("save"), "Save");
    let item = MenuItem::new("_Open...").icon(icon("open"));
    let action = Action::new("Find").icon(&icon("find"));
    let row = RowStyle::default().with_indent(22).with_icon(icon("info"));

    assert_eq!(button.image(), "icon:save");
    assert_eq!(item.get_icon(), "icon:open");
    assert_eq!(action.icon.as_deref(), Some("icon:find"));
    assert_eq!(row.icon.as_deref(), Some("icon:info"));
}
```

When the widget paints, the reference is resolved:

- On a display with a scale factor above 1, the icon's **2x image** is drawn, if it has one.
- A **monochrome** list's icons are masks drawn in the **widget's text color**. Black text gives a black icon, a dark theme's light text gives a light icon, a pressed button or selected row (white on black) gives a white icon, and the disabled look washes the icon with the text. The tinted copy is made once per color and cached.
- A list that is not monochrome draws its icons in their own colors, inverted on a pressed button or selected row, like any image.

A name that no installed list has draws nothing; the widget's text still shows. Installing a list again, or another list with an icon of the same name, replaces that name.

Loading a form (`Engine::load_form`, `loader::load`) installs every image list of its file, so a property saved as `icon:save` draws with no code. `pushrod::form::loader::install_image_lists(&file)` does the same without loading a form. In Chassis, the [icon picker](../chassis/inspector.md#the-icon-picker) adds bundled icons to a list for you.

## Image lists in the resource file

The `image_lists` table of `FormFile::resources` holds `ImageListResource` entries: the logical size (1 to 256 pixels), whether the icons are monochrome, and the icons in order, each an `ImageListIcon` with a name and the IDs of its 1x and 2x images in the image table. The format is in [Form file format](form-file-format.md).

```rust checked title="src/main.rs"
use pushrod::form::{FormFile, ImageListIcon, ImageListResource, ObjectRecord};
use pushrod::resource::{ImageListId, Resources, icon};

fn main() {
    let mut file = FormFile::new();
    let root = file.add_object(None, ObjectRecord::new("pushrod.panel"));

    file.add_form("Main", root);

    // The images are PNG files: white line art on a transparent background.
    let png = |pixels| pushrod_icons::render("save", pixels).unwrap().encode_png().unwrap();
    let one = file.resources.images.add("SAVE_16", png(16)).unwrap();
    let two = file.resources.images.add("SAVE_32", png(32)).unwrap();

    file.resources
        .image_lists
        .add(
            "TOOLBAR",
            ImageListResource::new(16, true, vec![ImageListIcon::new("save", one, Some(two))]),
        )
        .unwrap();

    // Load the file and install the list by its typed ID.
    let resources = Resources::from_bytes(&file.to_bytes().unwrap()).unwrap();
    let id: ImageListId = resources.find("TOOLBAR").unwrap();
    let list = resources.image_list(id).unwrap();

    list.install();
    assert_eq!(list.index_of("save"), Some(0));
    assert_eq!(icon("save"), "icon:save");
}
```

`generate_ids` writes an `image_lists` module of `ImageListId` constants, so code says `image_lists::TOOLBAR` (see [Generate ID constants from a form file](generate-id-constants-from-a-form-file.md)). An `ImageList` also answers by position, as Visual Basic's `ListImages(index)` did: `get(index)`, `index_of(name)`, `by_name(name)`, `len()`, and `iter()`.

A list can be built in code too: `ImageList::new(name, size, monochrome)`, then `push(name, png_1x, Some(png_2x))` for each icon.

## The bundled icon set

The `pushrod-icons` crate draws 22 icons flat, in Pushrod's style ([design philosophy](../design-philosophy.md)): one-weight lines and plain fills, with no bevels, gradients, shadows, glass, or rounded corners. Every icon is monochrome and comes at **16 and 24 logical pixels**, each with a 1x and a 2x image.

![The pushrod-icons set drawn at 16, 24, 32, and 48 pixels: new, open, save, cut, copy, paste, undo, redo, find, settings, add, remove, edit, refresh, info, warning, error, help, and the four arrows](/img/screenshots/pushrod-icons.png)

| Names |
| --- |
| `new`, `open`, `save`, `cut`, `copy`, `paste`, `undo`, `redo`, `find`, `settings`, `add`, `remove`, `edit`, `refresh`, `info`, `warning`, `error`, `help` |
| `arrow-up`, `arrow-down`, `arrow-left`, `arrow-right` |

| Function | What it does |
| --- | --- |
| `pushrod_icons::install(size)` | Builds the set at `size` logical pixels and installs it; returns the list |
| `pushrod_icons::image_list(size)` | Builds the set as a monochrome `ImageList` named `pushrod-icons-<size>`, without installing it |
| `pushrod_icons::render(name, pixels)` | Draws one icon as a white mask image, for example to store in a resource file |
| `pushrod_icons::NAMES`, `pushrod_icons::SIZES` | Every icon name in list order, and the sizes the set is drawn for (`[16, 24]`) |

The icons are original drawings under the Apache License, Version 2.0, like the rest of Pushrod. The license file ships in the crate (`pushrod-icons/LICENSE`), and `cargo deny check` checks the crate's license with every other dependency.

## Try it

Run the Showcase (`cargo run -p pushrod-showcase`) and open **Image List and Icons** under *Forms and resources*. The page loads an image list from a resource file, uses icons by name in a toolbar, a menu, buttons, and a tree, and lists every icon of the set with its name.

## See also

- [Resources](resources.md): loading a resource file and getting resources by typed ID.
- [Form file format](form-file-format.md): the `image_lists` table on disk.
