# How to add a widget

Built-in widgets allocate ids with the crate-local `next_id` helper. A widget outside the crate can pick a stable `WidgetId`.

```rust
use sylumo::prelude::*;
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

pub struct Dot {
    id: WidgetId,
    bounds: Rect,
}

impl Dot {
    pub fn new() -> Self {
        Self {
            id: WidgetId(1),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for Dot {
    fn id(&self) -> WidgetId { self.id }

    fn layout(&mut self, cx: &mut sylumo::layout::LayoutCx<'_>, c: Constraints) -> Size {
        let size = c.constrain(Size::new(8.0, 8.0));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &sylumo::paint::PaintCx<'_>, painter: &mut sylumo::paint::Painter) {
        painter.fill_rounded_rect(self.bounds, 4.0, cx.theme.accent);
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _e: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect { self.bounds }
}
```

Notes:

- `LayoutCx` and `PaintCx` expose `safe_insets` and `ime_insets`. Wrap phone roots in `SafeArea` / `KeyboardAvoiding` instead of reading those fields in every leaf.
- Handle `Pointer*` for clicks. Android, iOS, and `NullPlatform::push_touch_*` also synthesize those events for the primary finger. `Touch*` is available when you need the raw contact.
- Containers should implement `child_widgets` so a11y and tooling can walk the tree.
- `flex_factor` is how `Expand` / `Flexible` claim leftover space in `Column` / `Row`. Fill only finite maxima.
- `Density::Touch` raises control height to at least 44. `AppBar` uses at least 56 on touch density.
- Re-export the widget from `crates/sylumo-ui/src/widget/mod.rs` and, if it belongs in the common set, from the facade prelude.
