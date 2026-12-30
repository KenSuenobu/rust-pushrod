//! The `BadgesPage` form: a count on image buttons (capped at 99+), a dot on a tab, and counts on
//! list rows.
//!
//! The form holds the buttons, the tabs, and the rows.  Badges are not properties, so [`setup`]
//! sets them.

use crate::app::{AppState, rebuild};
use crate::generated::ids::badges_page as w;
use pushrod::engine::Engine;
use pushrod::form::FormHandle;
use pushrod::paint::Badge;
use pushrod_widgets::image_button::ImageButton;
use pushrod_widgets::list_view::{ListView, RowStyle, VecModel};
use pushrod_widgets::tab_view::TabView;

/// Gives the buttons, the Drafts tab, and the rows their badges, and selects the second row.
pub fn setup(engine: &mut Engine<AppState>, _state: &mut AppState, form: &FormHandle) {
    let cache = engine.widgets();

    for (index, badge) in [(w::COUNT, Badge::Count(3)), (w::CAPPED, Badge::Count(240))] {
        if let Some(button) = form
            .widget(index)
            .and_then(|id| cache.get_as_mut::<ImageButton>(id))
        {
            button.set_badge(Some(badge));
        }
    }

    if let Some(tabs) = form.widget(w::TABS) {
        let _ = TabView::set_page_badge(cache, tabs, 1, Some(Badge::Dot));
    }

    if let Some(rows) = form.widget(w::ROWS) {
        let spare = ListView::new(VecModel::new([""; 0]));

        rebuild(cache, rows, spare, |mut rows| {
            rows.select(1);
            rows.row_style(|row| match row {
                0 => RowStyle::default().with_badge(Badge::Count(12)),
                1 => RowStyle::default().with_badge(Badge::Count(3)),
                _ => RowStyle::default().with_badge(Badge::Count(0)),
            })
        });
    }
}
