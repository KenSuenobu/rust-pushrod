# pushrod-egui

[egui](https://www.egui.rs) inside a [Pushrod](https://pushrod.nobudata.com) widget: an
immediate-mode panel in a window that is otherwise made of Pushrod widgets.

```rust
use pushrod::engine::Engine;
use pushrod::geometry::{point, size};
use pushrod_egui::{EguiWidget, egui};

let mut engine: Engine = Engine::new(size(320, 200), 60);
let panel = EguiWidget::with_data(point(10, 10), size(300, 180), 5.0, |ui, volume: &mut f32| {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("Sound");
        ui.add(egui::Slider::new(volume, 0.0..=10.0).text("Volume"));
    });
});

engine.add_widget(panel);
```

The panel takes the pointer, keys, typed text, input methods, scrolling and the clipboard, and is
drawn flat in Pushrod's style and font. It draws through `Painter::draw_mesh`, so it looks the same
with `pushrod-sdl2`, `pushrod-sdl3`, and the headless backend used in tests.

- Guide: [Canvases: SDL, egui and 3D](https://pushrod.nobudata.com/guides/canvases#egui)
- Example: `cargo run -p pushrod-sdl2 --example egui_panel`, or
  `cargo run -p pushrod-sdl3 --example egui_panel_sdl3`

Licensed under the Apache License, Version 2.0 (see [LICENSE](LICENSE)). The crate is not released
yet; it is built and tested in the workspace.
