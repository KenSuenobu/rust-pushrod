---
sidebar_position: 1
title: Projects and resources
description: How Chassis models a project, which files it owns and which are yours, and how it finds forms, resources, and handlers without ever overwriting your code.
---

# Projects and resources

A Chassis **project** is an ordinary Cargo crate. Chassis has to know which of its files it may write and which are yours, so it can never overwrite your code. The `chassis` crate's `Project` type holds that knowledge. It has no window and is fully unit-tested.

```mermaid
flowchart LR
    M["Cargo.toml<br/>(yours, read only)"] --> P[Project]
    R["app.prsc<br/>(Chassis, via Pushrod)"] --> P
    H["src/forms/&lt;form&gt;.rs<br/>(yours, parsed)"] --> P
    G["src/generated/<br/>(Chassis)"] --> P
    P --> F[Forms]
    P --> C[Resource counts]
    P --> D[Handlers]
```

## What a project contains

| Path | Owner | What Chassis may do |
|---|---|---|
| `Cargo.toml` | You | Read it. Write only the backend feature, `[features] default`, when you choose **SDL2** or **SDL3** ([Choosing the backend](./getting-started.md#choosing-the-backend-sdl2-or-sdl3)), and the `file_chooser` setting and the Flatpak's filesystem access, when you change them in the project settings ([File chooser](#file-chooser), [Packaging for Linux](./packaging-for-linux.md)). |
| `*.prsc` (the resource file) | Chassis | Read and write it, through Pushrod's form reader and writer. |
| `src/forms/<form>.rs` | You | Create a starter stub once, when the file does not exist. Write what you type in the [Code tab](./events-and-code.md) when you save; never overwrite a change made elsewhere. |
| `src/generated/**` | Chassis | Write and replace freely; it is regenerated. |
| `packaging/flatpak/**` | Chassis, until you make a file yours | Write and replace the files it generated, when you [package the project as a Flatpak](./packaging-for-linux.md#the-files); never replace a text file without its mark, or [an icon you drew](./packaging-for-linux.md#the-files) with the plain one. |
| Everything else | You | Read it. |

The resource file holds the forms, strings, images, icons, files, menus, and alerts. Its name comes from `[package.metadata.chassis] resources` in `Cargo.toml`; without that key, the project's only `*.prsc` file is used. A project with no resource file simply has no forms yet, and several `*.prsc` files without a named choice is an error.

A form's handler file is its name in lowercase words: `MainWindow` is `src/forms/main_window.rs`.

## Loading a project

```rust
use chassis::Project;

let project = Project::load("path/to/project")?;

println!("{} {}", project.package().name, project.package().version);

for form in project.forms() {
    for handler in project.handlers_for(&form.name) {
        println!("{}: {}", form.name, handler.signature);
    }
}
# Ok::<(), chassis::ProjectError>(())
```

`Project::load` reads `Cargo.toml` (with `toml_edit`), the resource file, and every `.rs` file in `src/forms` (with tree-sitter). A **handler** is a top-level `fn` in a handler file: its name, its signature as written, the file, and the line. The model reads the code on disk each time it loads, never a cached copy, so it matches what you wrote. `reload_handlers` re-reads the files after an edit. A handler file with syntax errors is reported as `ProjectError::Handlers`, naming the file.

Every file is read and written through the project's storage: a folder on disk for `Project::load`, or any storage, such as memory, for `Project::load_from`. See [Project storage](project-storage.md).

## Windows and dialogs

A form is either a **window**, a separate operating-system window with its own engine, or a **dialog**, shown inside a window (with `Ui::open_modal`, for example). Two settings in `Cargo.toml` say which forms are windows and which one opens when the application starts:

```toml
[package.metadata.chassis]
resources = "demo.prsc"
windows = ["MainWindow", "Palette"]
startup = "MainWindow"
```

| Setting | Meaning | Without it |
|---|---|---|
| `windows` | The forms that open as separate windows, as a list of form names. Every other form is a dialog. | The first form is the only window, and `src/main.rs` opens it. |
| `startup` | The window that opens first; it must be one of `windows`. | The first form named in `windows`. |

Chassis reads these two settings and never writes them; edit them by hand. The **Two windows** template ([Start from a template](./getting-started.md#start-from-a-template)) starts with both set.

When `windows` is set, code generation also writes `src/generated/windows.rs`. It holds:

| Item | What it does |
|---|---|
| `WINDOWS`, `STARTUP` | The window forms' IDs, and the one that opens first. |
| `is_window(form)` | Whether a form opens as a window of its own. |
| `window(form)` | Builds a window's engine: the form loaded, its handlers wired, and the light gray background of the designer. |
| `App` | The application: `App::new(state)`, then `open_window(form)` for each window to open, then `run()` until the last window closes. |
| `open_window(ui, form)` | Opens a window from a handler, after the handler returns. |

Every window shares the one `AppState`. The startup window takes the package's name as its title, and every other window its form's name. A window opens by its form ID:

```rust
// src/main.rs
let mut app = generated::windows::App::new(AppState::default())?;

app.open_window(generated::windows::STARTUP)?;
app.run();

// a handler in src/forms/main_window.rs
windows::open_window(ui, ids::forms::PALETTE)?;
```

```mermaid
flowchart LR
    settings["Cargo.toml: windows, startup"] --> plan[Project::window_plan]
    plan --> generated[src/generated/windows.rs]
    generated --> app["App::open_window(form ID)"]
    app --> engine[A new engine per window]
```

A setting that names a form the resource file does not have, names a form twice, or a `startup` that is not one of the windows stops code generation; `chassis check` reports it. Renaming a form in the designer does not change `Cargo.toml`, so rename it there too.

## File chooser

A project decides in one place whether its application's Open and Save dialogs are Pushrod's own [file chooser](../widgets/file-chooser.md) or the system's. **Choose Project ▸ Project Settings…**, pick a **File chooser** under **Platform**, and **click OK**:

![The Project Settings dialog: a Platform group with the File chooser choice, Pushrod (same on every platform) selected above Native on Windows and macOS, Pushrod elsewhere; help text under the choice; then Filesystem access in a Flatpak, with Home folder selected above Whole system, Specific folders with a field, and None; then a field for why the application needs it; OK and Cancel buttons](/img/screenshots/chassis-project-file-chooser.png)

| Choice | Windows and macOS | Linux and other systems | In `Cargo.toml` |
|---|---|---|---|
| **Pushrod (same on every platform)**, the default | Pushrod's chooser | Pushrod's chooser | no setting |
| **Native on Windows and macOS, Pushrod elsewhere** | the system's dialog | Pushrod's chooser | `file_chooser = "native"` |

```toml
[package.metadata.chassis]
resources = "demo.prsc"
file_chooser = "native"
```

**OK** saves the choice and regenerates `src/generated/`: each form's `wire` function then calls `set_file_chooser_style`, which counts for every window of the application.

```rust
engine.set_file_chooser_style(FileChooserStyle::NativeWhereAvailable);
```

- **Your code is never changed.** The call is in generated code only. Your `ui.file_chooser(..)` calls stay as they are.
- **Command line.** `chassis generate` writes the same call, so you can also edit `Cargo.toml` by hand.
- **SDL3.** The system's dialogs come with the SDL2 backend. A project that runs on SDL3 always shows Pushrod's chooser.
- **Designer and preview.** Chassis's own dialogs are always Pushrod's chooser. The form preview runs no handlers, so it opens no chooser.
- **Flatpak.** Linux always uses Pushrod's chooser, so a Flatpak build of the application needs a filesystem permission for it to see your user's files. Choose it in the same dialog; see [Packaging for Linux](./packaging-for-linux.md#filesystem-access).
- **Pushrod version.** The call needs a Pushrod release later than 1.1.0. A project whose `Cargo.lock` holds an older one needs `cargo update`.
- **Templates.** Every new project starts with Pushrod's chooser.

## The project drawer

The **Project** section at the top of the window's left drawer shows everything in the resource file, one double-click from its editor.

![The project drawer: PROJECT with contacts.prsc on the right; Forms (2) expanded with MainForm and the selected ContactDialog; Menus (1) and Strings (12) collapsed; Images (1) expanded with logo.png; and Icons (4) collapsed](/img/screenshots/chassis-window.png)

- The resource file's name sits on the right of the `PROJECT` caption.
- Below it is one section per kind of resource, in this order: **Forms**, **Menus**, **Strings**, **Images**, **Icons**, and **Files**. Each title shows how many entries the section holds, such as `Strings (12)`.
- **Click a section's title** to expand or collapse it; the sections below move up or down. Forms starts expanded. A section shows up to six entries and scrolls the rest.
- Each entry has an icon for its kind: a window for a form, a menu, quoted text for a string, a picture for an image, an icon with a caption, and a page for a file.
- **Double-click an entry** (or select it and press **Return**) to open it. A form opens in the **Designer**, a string opens the [string table editor](#the-string-table), an image or an icon opens the [image or icon editor](#images-and-icons), a file opens the [file editor](#files), and a menu opens the [menu editor](#menus).
- **Drop PNG files from your file manager onto the Images section** to import them (see [Images and icons](#images-and-icons)), and **any files onto the Files section** (see [Files](#files)).
- **The selection follows the open form.** Opening a project selects its first form, and opening a form selects it in Forms. One entry is selected at a time across the drawer.

There is no tree view. To move through the widgets inside a form, use the Designer's breadcrumb.

```mermaid
flowchart LR
    open[Open or New] --> show["Drawer shows the file name,<br/>counts, and entries"]
    show --> first[First form opens and is selected]
    dbl[Double-click an entry] --> kind{Kind?}
    kind -->|Form| designer[Opens in the Designer]
    kind -->|String| strings[Opens the string table]
    kind -->|Image or icon| pictures[Opens the image or icon editor]
    kind -->|File| files[Opens the file editor]
    kind -->|Menu| menus[Opens the menu editor]
    designer --> select[Selected in Forms]
```

## Source control status

When the project is in a Git repository, Chassis shows what changed since the last commit, as a file list in an editor does:

- The project drawer puts a small **`M`** after the name of a resource or form that changed, and an **`A`** after one that is new. A form is also marked when its handler file, `src/forms/<form>.rs`, changed or is new.
- The status bar shows the **branch** after the resource file's name, such as `hello.prsc · main`. A detached head shows its short commit ID.

The marks follow your edits: they compare the resource file as it is open, with unsaved changes, against the committed one, and they update again after each Save.

Outside a Git repository, nothing is marked and the status bar has no branch. Chassis only reads Git's state. It never stages, commits, or checks out: committing stays in your own tools.

```mermaid
flowchart LR
    open[Project open or saved] --> repo{In a Git repository?}
    repo -->|no| none[Nothing marked, no branch]
    repo -->|yes| compare[Compare with the committed resource file and handler files]
    compare --> marks[M and A in the drawer, branch in the status bar]
```

## Managing resources

The **Project** menu adds, renames, copies, and deletes resources, and copies the ID constant your code uses for one. The commands are also in the command palette (**Ctrl+Shift+P**).

![The Project menu open: Add Form…, Add Menu…, Add String…, Add Image…, Add Icon…, Add File…, then Rename… (F2), Duplicate, Delete Resource…, then Copy ID Constant, then Generate Code and Check Project, then Project Settings…, Package as Flatpak, and Check Flatpak Permissions](/img/screenshots/chassis-project-menu.png)

| Command | Works on | What it does |
|---|---|---|
| **Add Form…** … **Add File…** | the project | Asks for a name, then adds an empty resource of that kind and selects it. A form is an empty 640 by 480 panel. An icon shows the first image, so add an image first. |
| **Add Derived Form…** | the open form | Asks for a name, then adds a form derived from the open form: it shows the open form's widgets, follows its changes, and adds its own. See [Form inheritance](./designing-forms.md#form-inheritance). |
| **Rename…** (**F2**) | the entry selected in the drawer | Asks for the new name, starting from the old one. |
| **Duplicate** | the selected entry | Adds a copy named `<name>Copy` (or `<NAME>_COPY` for a name in capitals, then `…Copy2` and so on). A form's copy has the same widgets and widget IDs, and no handler file. |
| **Delete Resource…** | the selected entry | Asks first. For a form it says what happens to its handler file: it is **kept**, because Chassis never deletes your code. An image an icon or a widget shows, an icon a widget shows, a string an alert or a widget uses, or a form another form derives from, cannot be deleted; the status bar names what uses it, and for a string a warning lists every user (see [The string table](#the-string-table)). |
| **Copy ID Constant** | the selected entry | Puts its generated constant on the clipboard, such as `ids::images::LOGO` or `ids::forms::CONTACT_DIALOG`, and says so in the status bar. |
| **Project Settings…** | the project | Opens the project's platform settings (see [File chooser](#file-chooser)). Not available while a build or the application is running. |
| **Package as Flatpak** | the project | Builds a `.flatpak` file for Linux (see [Packaging for Linux](./packaging-for-linux.md)). |
| **Check Flatpak Permissions** | the project | Lists the Flatpak's permissions and why each is there. |

![The name prompt: Rename form ContactDialog, with PersonDialog typed in the field and the OK and Cancel buttons](/img/screenshots/chassis-rename-prompt.png)

**Names.** The prompt checks the name as you type. A name must be an identifier: a letter, then letters, digits, or `_` (`SAVE_FAILED`, `ContactDialog`). It must be new within its kind, and it must not turn into the same constant as another one (`SaveFailed` and `SAVE_FAILED` are both `SAVE_FAILED`). A form also needs a module name of its own that is not a Rust keyword or one of the generated modules (`forms`, `strings`, `images`, `icons`, `files`, `menus`, `alerts`). While the name cannot be used, the prompt says why and **OK** is dimmed; **Escape** cancels.

**IDs never change.** Every resource, forms included, gets an ID when it is added. The ID is never reused or renumbered: renaming keeps it, and adding or deleting other resources leaves it alone. A deleted resource's ID is retired, so code that still holds it never finds a different resource.

**Undo.** Every add, rename, copy, and delete is one step for **Undo** (**Ctrl+Z**) and **Redo** (**Ctrl+Y**). Opening or creating a project starts a new history.

**Save brings your files along.** The changes stay in Chassis until you save. On **Save**, a renamed form's files follow its new name, and nothing else in them changes:

| File | On Save after renaming `MainWindow` to `ContactList` |
|---|---|
| `src/forms/main_window.rs` | becomes `src/forms/contact_list.rs` |
| `src/forms/mod.rs` | `pub mod main_window;` becomes `pub mod contact_list;` |
| `src/main.rs` | `"MainWindow"` becomes `"ContactList"`, and `main_window_wiring` becomes `contact_list_wiring` |
| `src/generated/` | regenerated; `main_window_wiring.rs` is removed |

The project still builds. If `src/forms/contact_list.rs` already exists, Save stops and changes nothing, because that file is yours. Deleting a form keeps its handler file and removes its generated wiring; **Check Project** then reports the handlers that no form owns.

```mermaid
flowchart LR
    menu[Project menu or F2] --> prompt[Name prompt checks the name]
    prompt -->|OK| change[Resource file changes in Chassis]
    dup[Duplicate] --> change
    del[Delete Resource: confirm] --> change
    change --> undo[Undo and Redo]
    change --> save[Save: handler file, mod.rs, main.rs, generated code]
```

## The string table

Labels, messages, and alert text belong in the resource file, so you can change them (and later translate them) without touching code. **Double-click any entry under Strings** in the project drawer to open the string table. It takes the place of the Designer and Code tabs; opening a form brings them back.

![The string table editor: Add, Rename, and Delete buttons and a Search strings field, with Add Language, Remove Language, and Missing under them, above a table with Name, ID, and Text columns listing the twelve sample strings; SAVE_FAILED (ID 9) is selected and its text, The contact could not be saved., is being edited in place](/img/screenshots/chassis-strings-editor.png)

| To | Do this |
|---|---|
| Find a string | **Type in Search strings.** Only the strings whose name, text, or a translation contains what you typed are listed (case does not matter). Clear the field to see them all. |
| Sort | **Click a column's header** (Name, ID, or Text); click again to reverse. |
| Change a string's text | **Double-click its row** (or select it and press **Return**). A field opens over the Text cell. **Return**, or clicking elsewhere, keeps the change; **Escape** throws it away. |
| Rename a string | Select it and **click Rename**. A field opens over the Name cell. The name follows the same rules as the name prompt (see [Managing resources](#managing-resources)); a name that cannot be used keeps the field open, and the status bar says why. |
| Add a string | **Click Add.** A string named `NEW_STRING` (then `NEW_STRING_2`, and so on) with empty text is added, and its name opens for editing. |
| Delete a string | Select it and **click Delete**. Chassis asks first. |

The ID column is the string's ID: it never changes, even when the string is renamed (see **IDs never change** above). Every add, edit, rename, and delete is one step for **Undo** and **Redo**, and **Save** writes it to the resource file.

**A string in use is kept.** A string that an alert or a widget uses cannot be deleted. Delete shows a warning that lists everything that uses it, such as `alert SAVE_ERROR` or `widget OK_BUTTON (text)`, and nothing is deleted. Change or delete those first.

![A warning over the string table: The string SAVE_FAILED is in use. Used by alert SAVE_ERROR. Change or delete those first. One OK button](/img/screenshots/chassis-string-in-use.png)

```mermaid
flowchart LR
    open[Double-click a string] --> table[String table]
    table -->|Search| filter[Only matching strings]
    table -->|Double-click or Return| text[Edit the text in place]
    table -->|Rename| name[Edit the name in place]
    table -->|Add| add[NEW_STRING, name opens for editing]
    text -->|Return| edit[One undoable change]
    name -->|Return, usable name| edit
    name -->|Return, refused name| stay[Field stays open; status bar says why]
    text -->|Escape| none[No change]
    name -->|Escape| none
    table -->|Delete| used{Used by an alert or a widget?}
    used -->|Yes| warn[Warning lists the users; nothing deleted]
    used -->|No| ask[Delete or Cancel] --> edit
```

### Widgets that use a string

A widget's text property can point at a string instead of holding the text itself. The form file stores the string's ID (the **String** value kind in `docs/FORM_FORMAT.md`), and when the form loads, the widget gets the string's current text. Change the string, and every widget that uses it shows the new text, without changing the form.

Chassis shows such a property as `@strings.` and the string's name, for example `@strings.SAVE_FAILED`. To use a string, type its reference as the property's value in the inspector (see [Referring to resources](./inspector.md#referring-to-resources)). In code, the `chassis::editors::strings` functions make and remove references:

```rust
use chassis::editors::strings;

// The widget with object number 3 shows SAVE_FAILED's text in its `text` property.
strings::set_string_ref(&mut file, 3, "text", "SAVE_FAILED")?;

// Shown as `@strings.SAVE_FAILED`.
let label = strings::reference_label(&file, save_failed_id);

// Lists `widget OK_BUTTON (text)` for each property that uses it.
let users = strings::widget_users(&file, "SAVE_FAILED");

// Back to plain text.
strings::clear_string_ref(&mut file, 3, "text", "Could not save")?;
# Ok::<(), chassis::project::resources::ResourceError>(())
```

### Languages

The **Text** column is your application's default language. To translate it, add the other languages it should speak; each gets a column of its own in the string table.

![The string table with fr and de columns beside Text: French translations for six of the strings, German for one; SAVE_FAILED's French cell is being edited in place, reading Le contact n'a pas pu être enregistré.](/img/screenshots/chassis-strings-languages.png)

| To | Do this |
|---|---|
| Add a language | **Click Add Language** and type its tag: two to eight letters such as `fr`, `de`, or `ja`, then subtags such as `pt-BR` or `zh-Hant`. A tag the project already has, or one that is not a language tag, keeps **OK** disabled and says why. A project can have up to 16 languages. The new column appears, and the designer previews the new language. |
| Translate a string | **Choose the language in View ▸ Preview Language**, then **double-click the string's row** (or select it and press **Return**). A field opens over that language's cell; **Return** keeps the translation, **Escape** throws it away. With **Default Text** previewed, the field opens over the Text cell as before. |
| Leave a string untranslated | Clear its cell and press **Return**. The string then shows its default text in that language, and **Missing** lists it. |
| See what is missing | **Click Missing.** The output panel opens and lists, for each language, the strings it has no translation for, such as `fr: 2 missing: SAVE_FAILED, QUIT_LABEL`, or `de: every string translated`. A string whose default text is empty has nothing to translate and is never listed. |
| Remove a language | **Preview it** (View ▸ Preview Language), then **click Remove Language**. Its column and every translation into it go; **Undo** brings them back. |

The Text column and the language columns share the table's width, so widen the window to give long translations more room. Translations follow their string: renaming a string keeps them, **Duplicate** copies them, and deleting the string deletes them. Every change is one step for **Undo** and **Redo**, and **Save** writes the translations into the resource file (table 9 in `docs/FORM_FORMAT.md`).

#### Previewing a language in the designer

**View ▸ Preview Language** lists **Default Text** and each of the project's languages; the one shown is marked. Choosing a language rebuilds the open form with every string in that language, so a translation that is too long for its label or button shows up while you design. **Form ▸ Preview** opens the form in the same language. The status bar says which language is shown (`Previewing fr`). The resource file is not changed: only the strings' text is swapped while the form is shown.

![The ContactDialog form on the design surface previewed in French: the labels read Nom, Courriel, and Télépho… (cut off), the check box reads M'envoyer les nouveautés d… (cut off), and the buttons read Annuler and OK; the status bar says Previewing fr](/img/screenshots/chassis-preview-language.png)

```mermaid
flowchart LR
    add[Add Language: fr] --> column[fr column in the string table]
    add --> preview[View ▸ Preview Language: fr]
    preview --> surface[Form rebuilt in French]
    preview --> edit[Double-click edits the fr cell]
    edit --> missing[Missing: untranslated strings in the output panel]
    preview --> remove[Remove Language: fr]
```

In code, the `chassis::project::languages` functions do the same work on a resource file:

```rust
use chassis::project::languages;

languages::add_language(&mut file, "fr")?;
languages::set_translation(&mut file, "fr", "SAVE_FAILED", "Le contact n'a pas pu être enregistré.")?;

// One line per language, such as `fr: 11 missing: APP_TITLE, NAME_LABEL, …`.
for line in languages::missing_report(&file) {
    println!("{line}");
}
# Ok::<(), chassis::project::resources::ResourceError>(())
```

At run time, the application chooses its language when it loads the resource file; see [Choosing the language at startup](../forms/resources.md#choosing-the-language-at-startup).

## Images and icons

Pictures and icons travel with your application in the resource file, and every widget that shows one refers to it by ID. **Double-click an entry under Images** (or **Icons**) in the project drawer to open the image (or icon) editor. Like the string table, it takes the place of the Designer and Code tabs.

### Images

![The image editor: Add, Replace, Rename, and Delete buttons above a table with Name, ID, and Size columns listing logo.png (none), DISK (40 × 30, selected), BELL and BELL_PRESSED (16 × 16); on the right, DISK previewed at 1x and 2x, with DISK 40 × 30 under the previews](/img/screenshots/chassis-images-editor.png)

| To | Do this |
|---|---|
| Import PNG files | **Drag them from your file manager onto the Images section** of the project drawer, or onto the image editor. Or **click Add** and choose a file. Each becomes an image named after its file: `app-logo.png` is `APP_LOGO` (a number is added if the name is taken, such as `APP_LOGO_2`). Files that are not PNG files are skipped, and the status bar says so. |
| Preview an image | **Select its row.** The right side shows it at **1x** (its own size) and **2x** (twice that) on a light gray backdrop, with its name and size underneath. A picture larger than 96 pixels is scaled down to fit, keeping its shape. |
| Replace an image's picture | Select it and **click Replace** (or **double-click its row**), then choose a PNG file. The name and **ID stay the same**, so every icon and widget that uses the image shows the new picture. |
| Rename an image | Select it and **click Rename**. The name prompt checks the name as you type (see [Managing resources](#managing-resources)). |
| Delete an image | Select it and **click Delete**. Chassis asks first. An image that an icon or a widget uses is kept, and the status bar names what uses it. |

The Size column shows `none` for an image without a picture yet, such as one added with **Project → Add Image…**; Replace gives it one. Importing several files at once is a single step for **Undo**, and so is every replace, rename, and delete.

### Icons

An icon combines images from the resource file with a caption: its **Image**, an optional **Mask**, an optional **Selected** image (shown while the icon is selected), and its **Caption**.

![The icon editor: Add, Rename, and Delete buttons above a table with Name, ID, and Caption columns listing APP_ICON, CONTACT_ICON (selected, caption Contacts), SAVE_ICON, and DELETE_ICON; on the right, Image BELL, Mask (none), Selected BELL_PRESSED, Caption Contacts, then the bell at 1x and 2x and, below, the selected image at 1x and 2x](/img/screenshots/chassis-icons-editor.png)

| To | Do this |
|---|---|
| Choose an icon's image | **Click the button next to Image.** Each click picks the next image in the resource file. |
| Choose or remove the mask or selected image | **Click the button next to Mask** (or **Selected**). Each click picks the next image; after the last one comes `(none)`. |
| Change the caption | **Type in Caption and press Return.** |
| Add an icon | **Click Add** and name it. The new icon shows the first image, so import an image first. |
| Rename or delete an icon | Select it and **click Rename** or **Delete**. An icon a widget uses is kept. |

The previews show the icon's image (with its caption underneath) and its selected image, each at 1x and 2x. The mask is kept for programs that draw with it. Every change is one step for **Undo**.

```mermaid
flowchart LR
    drop[Drop PNG files on Images] --> import[Images named after their files]
    add[Add: choose a PNG] --> import
    import --> table[Image table: Name, ID, Size]
    table -->|Select| preview[Preview at 1x and 2x]
    table -->|Replace| replace[New picture, same ID]
    replace --> users[Every icon and widget using the ID shows it]
    icons[Icon editor] -->|Click Image, Mask, Selected| pick[Next image, or none]
    icons -->|Caption + Return| caption[New caption]
```

### Widgets that use an image or an icon

A widget's image property (such as an image widget's `path`) can refer to an image or an icon instead of naming a file. The form file stores the ID (the **Image resource** and **Icon resource** value kinds in `docs/FORM_FORMAT.md`). When the form loads, the widget is given a key that draws the image's bytes from memory; for an icon it also gets the icon's caption and selected image. Because the widget holds the ID, replacing the image changes every widget that uses it, without changing the form.

Chassis shows such a property as `@images.` or `@icons.` and the name, for example `@images.APP_LOGO`. To use one, choose it from the property's list in the inspector (see [Referring to resources](./inspector.md#referring-to-resources)). In code, the `chassis::editors::images` and `chassis::editors::icons` functions make references:

```rust
use chassis::editors::{icons, images};

// The image widget with object number 3 shows APP_LOGO.
images::set_image_ref(&mut file, 3, "path", "APP_LOGO")?;

// The icon widget with object number 4 shows SAVE_ICON: its image, selected image, and caption.
icons::set_icon_ref(&mut file, 4, "path", "SAVE_ICON")?;

// Shown as `@images.APP_LOGO`; lists `widget BANNER (path)` for each property that uses it.
let label = images::reference_label(&file, app_logo_id);
let users = images::widget_users(&file, "APP_LOGO");
# Ok::<(), chassis::project::resources::ResourceError>(())
```

## Files

Applications ship data besides pictures and text: a license, a template, a table of rates. Keeping it in the resource file keeps the application a single binary. **Double-click an entry under Files** in the project drawer to open the file editor, in place of the Designer and Code tabs.

![The file editor: Add, Replace, Rename, Export, and Delete buttons above a table with Name, ID, Type, and Size columns listing LICENSE (text/plain, 236 bytes, selected), RATES (text/csv), and CHIME (audio/wav); on the right, Type text/plain, Size 236 bytes, and a preview of the license text](/img/screenshots/chassis-files-editor.png)

| To | Do this |
|---|---|
| Add files | **Drag them from your file manager onto the Files section** of the project drawer, or onto the file editor. Or **click Add** and choose a file. Each becomes a file named after its file name (`LICENSE.txt` is `LICENSE`, `price-list.csv` is `PRICE_LIST`; a number is added if the name is taken), with a MIME type from its extension (`text/plain`, `text/csv`, `application/json`, `image/png`, and so on; `application/octet-stream` for an unknown extension). |
| See a file | **Select its row.** The right side shows its type and size and, for a text file (a `text/…`, JSON, TOML, XML, YAML, or SVG type, or an untyped file that is valid text), a preview of its first 4,000 characters. Other files say `No preview`. |
| Replace a file's contents | Select it and **click Replace** (or **double-click its row**), then choose a file. The type follows the new file's extension; the name and **ID stay the same**. |
| Export a file | Select it and **click Export**. The save chooser suggests the name and its type's extension, such as `LICENSE.txt`; the contents are written exactly as stored, and the status bar says where. |
| Rename or delete a file | Select it and **click Rename** or **Delete**. Delete asks first. |

Adding several files at once is a single step for **Undo**, and so is every replace, rename, and delete. Export changes nothing in the project.

At run time, load a file by its generated ID: `resources.file(ids::files::LICENSE)` returns its bytes, exactly as they were added (see [Resources](../forms/resources.md)).

```rust
use pushrod::resource::Resources;

fn license(resources: &Resources) -> String {
    let bytes = resources.file(ids::files::LICENSE).unwrap_or_default();

    String::from_utf8_lossy(bytes).into_owned()
}
```

```mermaid
flowchart LR
    drop[Drop files on Files] --> import[Name and type from the file]
    add[Add: choose a file] --> import
    import --> table[File table: Name, ID, Type, Size]
    table -->|Select| info[Type, size, text preview]
    table -->|Replace| replace[New contents, same ID]
    table -->|Export| disk[Written to disk]
    replace --> code["resources.file(ids::files::NAME)"]
```

## Menus

Menus are resources too: design them like forms instead of building them in code. A menu is a **menu bar**, whose top-level submenus are its menus (`_File`, `_Edit`), or a **context menu**, which opens where the user right-clicks. **Double-click an entry under Menus** in the project drawer to open the menu editor, in place of the Designer and Code tabs. Add, rename, duplicate, and delete whole menus from the drawer, as for every resource.

The table lists every item of the menu, top to bottom, with each submenu's items indented under it:

| Column | Shows |
|---|---|
| Item | The label, with the `_` that marks its mnemonic (`_Save`); `(separator)` for a separator |
| Key | The mnemonic key, such as `S` |
| Action | The name of the action the item triggers, such as `save`; `(submenu)` for a submenu |
| Shortcut | The shortcut shown beside the item, such as `Ctrl+S` |
| Check | `Checked` or `Unchecked` for a check item, empty for others |

| To | Do this |
|---|---|
| Add an item | **Click Item, Separator, or Submenu.** The new item goes just after the selected one, in the same submenu (at the end of the menu when nothing is selected). A new command is `New item` triggering `new_item`; a new submenu is `New menu`. |
| Change an item | Select it, then **type its Label, Action, or Shortcut and press Return**. A `_` before a letter of the label marks its mnemonic: `Save _As` is chosen with A. An action name has no spaces (`save_as`); an empty shortcut means none. |
| Make a check item | Select a command and **check Check item**; **Checked** sets whether it starts checked. **Enabled** sets whether it can be chosen. |
| Reorder items | Select one and **click Up or Down**: it swaps with its neighbor in the same submenu. |
| Nest items | **Click Indent** to move an item into the submenu just above it, at its end, and **Outdent** to move it out of its submenu, just after it. Menus nest at most 16 levels. |
| Delete an item | Select it and **click Delete**. A submenu goes with its items. |
| Switch the menu's kind | **Click the Menu button** (`Menu bar` or `Context menu`). |

Every change is one step for **Undo**. A change that is refused (an action name with a space, an empty label, Indent with no submenu above) says why in the status bar.

The **Preview** shows the menu as it will appear: for a menu bar, a working menu bar built from it (**click a title** to open its menu); for a context menu, **right-click the preview** to open it. It follows every change.

At run time, load the menu by its generated ID and build it with `menu_bar_from_resource` or `menu_from_resource`; `bind_menu_actions` binds each item to the registered action of its action name (see [Loading a menu from resources](../widgets/menu-bar-and-menus.md#loading-a-menu-from-resources)):

```rust
use pushrod::engine::Engine;
use pushrod::resource::Resources;
use pushrod_widgets::menu::{bind_menu_actions, menu_bar_from_resource};

fn add_menu_bar(engine: &mut Engine, resources: &Resources) {
    if let Some(menu) = resources.menu(ids::menus::MAIN_MENU) {
        let bar = engine.add_widget(menu_bar_from_resource(menu).size(640, 24));

        bind_menu_actions(engine, bar);
    }
}
```

```mermaid
flowchart LR
    open[Double-click a menu] --> table[Item table: Item, Key, Action, Shortcut, Check]
    table -->|Item, Separator, Submenu| add[Added after the selection]
    table -->|Select| side[Label, Action, Shortcut, Check item, Enabled]
    table -->|Up, Down, Indent, Outdent| move[Reordered or nested]
    add --> preview[Preview: the menu as it will appear]
    side --> preview
    move --> preview
    preview --> code["resources.menu(ids::menus::NAME)"]
```

## Ownership is enforced

`Project::ownership(path)` says who owns a path (`User`, `Handler`, `Resource`, or `Generated`). Chassis writes only through these methods, and each refuses what it must not touch with `ProjectError::Ownership`:

- `write_generated` writes under `src/generated` only; a path that leaves the folder (for example `src/generated/../main.rs`) is refused. `remove_generated` removes a file there that is no longer generated.
- `create_stub` creates a form's handler file only if it does not exist. If it exists, it is yours and stays untouched.
- `save_resources` and `create_resource_file` write the resource file, after checking it is valid.
- `rename_form_files` runs on Save for a renamed form (see [Managing resources](#managing-resources)). It moves the handler file, refusing if the new one exists, points its property bindings (`bind_properties`) at the new ID module, and changes only the form's `mod` line in `src/forms/mod.rs` and the form's name in quotes and its `<form>_wiring` module in `src/main.rs`. Those are the only edits Chassis ever makes to `src/main.rs`.

## Code generation rules

Chassis follows written rules when it writes code, and tests in `chassis/tests/codegen.rs` enforce them. The functions live in `chassis::codegen`.

```mermaid
flowchart TD
    A[Designer operation] --> B{Which file?}
    B -->|src/generated/| C["Rewrite, laid out as rustfmt does<br/>write_generated"]
    B -->|src/main.rs| D["Create once<br/>create_main"]
    B -->|src/forms/&lt;form&gt;.rs| E{Exists?}
    E -->|No| F["Create stub once<br/>create_stub"]
    E -->|Yes| G["Append a stub or rename a signature<br/>insert_handler_stub, rename_handler"]
    B -->|Anything else| H[Never written]
```

| Rule | Function |
|---|---|
| Chassis rewrites only `src/generated/`, and lays out what it writes as `rustfmt` does. Chassis does this itself, so `rustfmt` need not be installed, and the code is the same [in the browser](./in-the-browser.md). Source that isn't valid Rust is not written. | `write_generated` |
| `src/main.rs` and `src/forms/<form>.rs` are created once. A file that exists is yours and is never overwritten. | `create_main`, `create_stub` |
| After that, Chassis only appends a handler stub. A function with the same name is never replaced. | `insert_handler_stub` |
| Or it renames a handler in its signature. Only the bytes of the name change; the new name must be a valid identifier that the file does not already use. | `rename_handler` |
| The designer deletes a handler only when you choose to, and Undo brings it back (see [Rename or delete a widget that has handlers](./events-and-code.md#rename-or-delete-a-widget-that-has-handlers)). | `chassis::code::sync` |
| Chassis never edits a function body. Comments, spacing, and code outside the changed name are kept exactly. | all of the above |

A call to the old name inside a body (a recursive call, for example) is not updated; that code is yours. Every edit is parsed again before it is written, and a refused request leaves the file untouched.

## Event wiring

You never write registration code. Name a handler `on_<widget>_<event>` in snake case in the form's handler file, and Chassis wires it. `on_ok_button_clicked` handles the `Clicked` event of the widget whose ID symbol is `OK_BUTTON`; `on_accept_toggled` handles `Toggled` on `ACCEPT`. The widget types and their events come from Pushrod's widget registry (its event metadata), so the generator knows which engine method registers each event.

```mermaid
flowchart LR
    H["src/forms/&lt;form&gt;.rs<br/>on_ok_button_clicked"] --> M[match_handlers]
    R["Widget registry<br/>events per widget type"] --> M
    F["Resource file<br/>ID symbols"] --> M
    M --> G["generate_wiring"]
    G --> W["src/generated/&lt;form&gt;_wiring.rs<br/>wire(engine, form)"]
```

`write_wiring` writes `src/generated/<form>_wiring.rs`, for example `main_window_wiring.rs`:

```rust
pub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {
    if let Some(id) = form.widget(ids::main_window::OK_BUTTON) {
        engine.on_click(id, on_ok_button_clicked);
    }
}
```

Call `wire` once after loading the form. The file starts with a do-not-edit header, is rewritten in full, and is formatted like every generated file. It uses the typed ID constants (`ids`) and imports your handlers from `crate::forms::<form>`, and it expects an `AppState` type at the crate root. The output is deterministic: entries are sorted by handler name, so the same form file, handlers, and registry always give the same file.

| Situation | Result |
|---|---|
| A function whose name matches no widget and event of its own form (a helper, or the handler of a deleted widget) | Ignored. |
| A matching handler that is not `pub` | Refused, naming the handler. |
| An event with no engine registration method (`KeyReleased`, for example) | Refused; handle it with `Engine::on_event`. |
| Two handlers on one widget that use the same registration method (`on_ok_button_focus_gained` and `on_ok_button_focus_lost` both use `on_focus_change`) | Refused; keep one, which receives both. |
| A form with no matching handlers | `wire` is generated empty. |

### Custom checks

A form's custom checks are wired the same way. Each custom check its validators name gets a function in the form's handler file, `check_<name>` in snake case: the check `strong password` is bound to `check_strong_password`. `wire` binds each one:

```rust
pub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {
    if let Some(validation) = engine.widgets().validation_mut(form.root()) {
        validation.bind_custom("strong password", check_strong_password);
    }
}
```

The wiring imports every such function, so **a missing function stops the build**: a check is never left with nothing behind it. Save adds a stub for each new check to the form's handler file, as choosing an event adds a handler. The stub accepts nothing until you write it:

```rust
/// The custom check "strong password": returns `true` when `value` is acceptable.
pub fn check_strong_password(value: &str) -> bool {
    // Nothing is accepted until this check is written.
    let _ = value;
    false
}
```

| Situation | Result |
|---|---|
| A check with no function | Save adds the stub; `chassis check` reports it as `missing`; until then the build stops. |
| A check function that is not `pub` | Refused, naming the function. |
| Two checks that would use one function (`Strong Password` and `strong password`) | Refused; rename one. |
| A check name with no letter or digit | Refused; rename it. |
| A check named `chassis.` (a form made from a struct) | Left to the form's generated binding, which binds it. |

### Property bindings

When the form's handler file has `bind_properties`, the function the inspector's bind buttons write (see [Binding a property](./inspector.md#binding-a-property)), `wire` calls it last:

```rust
pub fn wire(engine: &mut Engine<AppState>, form: &FormHandle) {
    bind_properties(engine, form);
}
```

The converters its lines use, such as `convert::number_to_text`, are generated in `src/generated/convert.rs` while any form has bindings.

The handlers that [common actions](./common-actions.md) write call `src/generated/common_actions.rs`, which is generated while any form's code uses it. Each form's wiring then starts with `super::common_actions::remember(engine, form);`.

## Try it

```bash
cargo run -p pushrod-chassis --example project -- path/to/project
```

prints the project's name, its resource counts, each form with its handler file, and the handlers found in it.

To see the rules work on a copy of your project, add a handler stub to a form with:

```bash
cargo run -p pushrod-chassis --example codegen -- path/to/project MainWindow "pub fn on_close() {}"
```

The example appends the stub to the form's handler file and lists the handlers. Running it again with the same function is refused, because the function already exists.

To see which handlers wire to which widgets, and write the wiring file:

```bash
cargo run -p pushrod-chassis --example wiring -- path/to/project MainWindow
```

The example prints each wired handler with its widget, event, and engine method, then writes `src/generated/main_window_wiring.rs`.

## The command line

The `chassis` command regenerates the generated code without opening the designer, and checks a project for problems. It calls the same function the designer does (`chassis::cli::render`), so the files are byte for byte the same.

```mermaid
flowchart LR
    R["app.prsc"] --> X["chassis::cli::render"]
    H["src/forms/*.rs"] --> X
    X --> G["chassis generate<br/>writes src/generated/"]
    X --> C["chassis check<br/>compares, writes nothing"]
```

```bash
cargo run -p pushrod-chassis -- generate path/to/project
cargo run -p pushrod-chassis -- check path/to/project
cargo run -p pushrod-chassis -- import form-or-folder path/to/project
```

The project defaults to the current directory. `generate` writes `src/generated/ids.rs`, one `<form>_wiring.rs` per form, and `src/generated/mod.rs` (the module list), and prints each path. Nothing is written if any file cannot be produced.

`check` writes nothing. It prints one line per problem and exits non-zero if there are any:

| Kind | Meaning |
|---|---|
| `invalid` | A name that is not a usable Rust identifier, a handler that is not `pub`, a handler that could mean two widgets or events, or a project with no resource file. |
| `orphaned` | A function named `on_...` that matches no widget and event of its form (for example, its widget was deleted; see [Orphaned handlers](./events-and-code.md#orphaned-handlers)), or a file in `src/forms` that belongs to no form. |
| `missing` | A generated file that does not exist or is out of date, so a handler is not wired. Run `chassis generate`. Also a custom check with no `check_<name>` function, which stops the build; Save in Chassis adds it. |

`check` also prints each form's [accessibility and usability problems](./designing-forms.md#accessibility-and-usability-checks) as warnings, one per line, such as `accessibility: ContactDialog ▸ SendButton: mnemonic Alt+S is also SaveButton's`. Warnings don't change the exit code.

`import` adds the forms of a file another tool saved, or of every such file in a folder, saves the project, and prints what came across (see [Import forms](./import-forms.md#from-the-command-line)).

`chassis --mcp-stdio path/to/project` opens the project in the Chassis window and serves MCP on standard input and output, for an AI assistant's client that launches Chassis itself (see [Working with an AI assistant](./assistant.md#over-standard-input-and-output)). It can't be combined with a subcommand.

| Exit code | Meaning |
|---|---|
| `0` | Success; `check` found nothing. |
| `1` | `check` found problems, or `import` could not import some of the files. |
| `2` | Bad arguments, the project could not be loaded or written, or `import` found nothing it could import. |

Use `chassis check` in CI to fail a build whose generated code is out of date. A `build.rs` can call `chassis::cli::generate` (or run the command) to regenerate before compiling.
