---
sidebar_position: 13
title: System preferences
description: Follow the operating system's high contrast, reduced motion, text size, and dark mode, or opt out of any of them.
---

# System preferences

People set display preferences in their operating system because they need them: higher contrast, less motion, larger text, a dark appearance. A Pushrod application follows them by default, and draws every one of them itself, so it looks the same on every system.

![The Showcase's System Preferences page: a form with a Name field holding Jane Doe, a checked Subscribe box and an OK button on a light gray panel, the note "PreferencesChanged: none yet" under it, a Slide button with a black square, and check boxes to pretend the system asks for high contrast, reduced motion, larger text or dark mode, and to choose which the application follows.](/img/screenshots/showcase-page-system-preferences.png)

With high contrast on, the same window is drawn with 2-pixel borders in pure black and white, and a checked box shows a solid square:

![The same page in high contrast: every border is 2 pixels and black, the gray panels and text are pure white and black, the check boxes are marked with solid squares, and the note reads PreferencesChanged(high_contrast).](/img/screenshots/system-preferences-high-contrast.png)

The Showcase's **System Preferences** page draws the form above. **Tick *High contrast***, ***Reduced motion*** or ***Larger text (150%)*** to pretend the system changed; **untick *Its high contrast*** (or another) to make the application ignore it.

## What Pushrod follows

| Preference | Flag | What Pushrod does |
|---|---|---|
| High contrast | `Preferences::HIGH_CONTRAST` | Borders become 2 pixels, every color is drawn pure black or white, and the focus outline is solid. |
| Reduced motion | `Preferences::REDUCED_MOTION` | Turns on [reduced motion](../concepts/animation.md#reduced-motion): animations finish at once and scrolling never coasts. |
| Text size | `Preferences::TEXT_SCALE` | Multiplies every font size (50 to 400 percent) and lays every layout out again, so forms grow to fit. |
| Dark appearance | `Preferences::DARK` | Reported only, until themes exist. Read `engine.system_preferences().dark`. |

```mermaid
flowchart LR
    OS[Operating system] -- read at start-up, then every 2 s --> B[Backend]
    B -- InputEvent::PreferencesChanged --> E[Engine]
    E -- followed? --> A[Apply: repaint, lay out, reduced motion]
    E --> V[EngineEvent::PreferencesChanged]
```

Changes apply while the application runs: there is nothing to restart. Every change of the reading is reported with `EngineEvent::PreferencesChanged { changed, preferences }`, whether the application follows that preference or not; `changed` names the preferences that changed (`Preferences::HIGH_CONTRAST`, and so on) and `preferences` is the whole new reading.

## Where the preferences come from

The backend reads them when the run loop starts and watches for changes. `pushrod-sdl2` and `pushrod-sdl3` ask each platform's own settings:

| Platform | Source |
|---|---|
| macOS | Accessibility ▸ Display: *Increase contrast* and *Reduce motion*; Appearance: *Dark*. macOS has no system text size. |
| Windows | Accessibility: *Contrast themes*, *Animation effects*, and *Text size*; Personalization ▸ Colors: *Dark*. |
| Linux and BSD | The XDG desktop portal (`org.freedesktop.appearance`: color scheme, contrast, reduced motion) and GNOME's *Large text* and *Animations*, read with `gdbus`. |

A setting that can't be read keeps its default: no high contrast, full motion, 100 percent text, light appearance. With `pushrod-sdl3`, light or dark comes from SDL3 (`SDL_GetSystemTheme`) wherever SDL3 knows it.

## Opting out

Every preference can be ignored. `Engine::follow_preferences` takes the set to follow; `Preferences::all()` is the default:

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::geometry::size;
use pushrod::preferences::{Preferences, SystemPreferences};

fn main() {
    let mut engine: Engine = Engine::new(size(400, 300), 60);

    // This application keeps its own text size, and follows the rest.
    engine.follow_preferences(Preferences::all() - Preferences::TEXT_SCALE);

    // What the backend reports when the user turns on high contrast and larger text.
    engine.set_system_preferences(
        SystemPreferences::new()
            .with_high_contrast(true)
            .with_text_scale_percent(150),
    );

    assert!(engine.high_contrast());
    assert_eq!(engine.text_scale_percent(), 100);
    assert_eq!(engine.system_preferences().text_scale_percent, 150);
}
```

A preference no longer followed goes back to Pushrod's default at once (no high contrast, 100 percent text); following it again applies the system's value. Reduced motion is the application's to set with `set_reduced_motion` while it isn't followed, so it is left as it is. Call `follow_preferences(Preferences::empty())` before the run loop starts and the system isn't read at all.

From a callback, such as a settings page, `ui.follow_preferences(..)` and `ui.set_system_preferences(..)` do the same.

## Reacting to a change

Listen for `PreferencesChanged`, for example to switch your own colors to dark ones until themes exist:

```rust checked title="src/main.rs"
use pushrod::engine::Engine;
use pushrod::event::EngineEvent;
use pushrod::geometry::size;
use pushrod::preferences::Preferences;

fn main() {
    let mut engine: Engine<bool> = Engine::new(size(400, 300), 60);

    engine.on_engine_event(|dark, _ui, event| {
        if let EngineEvent::PreferencesChanged {
            changed,
            preferences,
        } = event
            && changed.contains(Preferences::DARK)
        {
            *dark = preferences.dark;
        }
    });
}
```

## Drawing in high contrast

Pushrod adjusts every widget, including your own, while high contrast is on:

- **Colors** are drawn pure black or white: a light color becomes white and a dark one black, and text is black unless it is nearly white already (white text on a pressed button stays white). Images are drawn as they are.
- **Borders** come from `Widget::style()`: while `Widget::is_high_contrast()` is `true`, a style that sets no border gets a black border `HIGH_CONTRAST_BORDER` (2) pixels wide. A border your [per-state appearance](../concepts/per-state-appearance.md#system-preferences) sets still wins, so a borderless list stays borderless.
- **The focus outline** is solid instead of dotted.

A custom widget gets all of this by reading its border from `self.style()`. It reads `self.is_high_contrast()` for anything else; the standard check box draws a solid square for its mark:

```rust checked title="src/marker.rs"
use pushrod::color::Color;
use pushrod::geometry::Rect;
use pushrod::paint::{self, Painter};
use pushrod::widget::{Widget, WidgetCore};

struct Marker {
    core: WidgetCore,
}

impl Widget for Marker {
    fn core(&self) -> &WidgetCore {
        &self.core
    }

    fn core_mut(&mut self) -> &mut WidgetCore {
        &mut self.core
    }

    fn paint(&self, p: &mut dyn Painter) {
        let style = self.style();
        let size = self.get_size();

        paint::fill(p, style.background.unwrap_or(Color::WHITE));
        // One pixel normally, two in high contrast.
        paint::border(
            p,
            size,
            style.border_color.unwrap_or(Color::BLACK),
            style.border_width.unwrap_or(1),
        );

        if self.is_high_contrast() {
            p.fill_rect(Rect::new(4, 4, size.w.saturating_sub(8), size.h.saturating_sub(8)), Color::BLACK);
        }
    }
}
```

## Trying it without changing the system

`set_system_preferences` applies a reading as if the backend had reported it, which is how the Showcase page and tests pretend the system changed. In tests, `HeadlessBackend::system_preferences` is what the backend reports when the run loop starts, and `HeadlessBackend::set_system_preferences` delivers a change while it runs.

## See also

- [Per-state appearance](../concepts/per-state-appearance.md): the styles high contrast falls back beneath.
- [Animation](../concepts/animation.md#reduced-motion): reduced motion.
- [Engine events](../events/engine-events.md): `PreferencesChanged`.
- API reference: `pushrod::preferences` (`Preferences`, `SystemPreferences`, `high_contrast_color`, `high_contrast_text_color`, `scaled_font_size`, `HIGH_CONTRAST_BORDER`), `Engine::follow_preferences`, `Engine::set_system_preferences`, `Engine::system_preferences`, `Engine::high_contrast`, `Engine::text_scale_percent`, `Widget::is_high_contrast`, `Backend::watch_system_preferences`, `InputEvent::PreferencesChanged`, `pushrod_sdl2::preferences`.
