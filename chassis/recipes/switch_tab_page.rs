// title: Switch pages in a tab view
// summary: Shows another page of a tab view, as a click on its tab does; pages count from 0.
// use: pushrod_widgets::tab_view::TabView
// widget: tabs pushrod.tab_view SettingsTabs
// helper: widget_named
if let Some(tabs) = widget_named(ui.widgets(), "{{tabs}}").and_then(|id| ui.get_mut::<TabView>(id)) {
    let next = tabs.selected_page().map_or(0, |page| page + 1);

    if !tabs.select_page(next) {
        tabs.select_page(0);
    }
}
