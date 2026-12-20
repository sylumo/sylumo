//! Layout containers: Row, Column, Stack, Padding, Center, Align, and SizedBox.

use crate::event::{Event, EventCx, EventResult};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::{BoxedWidget, Widget};
use sylumo_core::geometry::{Insets, Point, Rect, Size};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Align, Constraints, Justify, LayoutCx, align_cross, flex_main_offsets};

/// Fixed-size box around an optional child.
pub struct SizedBox {
    id: WidgetId,
    width: Option<f32>,
    height: Option<f32>,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl SizedBox {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            width: None,
            height: None,
            child: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn exact(width: f32, height: f32) -> Self {
        Self {
            id: next_id(),
            width: Some(width),
            height: Some(height),
            child: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }
}

impl Default for SizedBox {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for SizedBox {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let mut child_c = constraints;
        if let Some(w) = self.width {
            child_c =
                child_c.with_tight_width(w.clamp(constraints.min_width, constraints.max_width));
        }
        if let Some(h) = self.height {
            child_c =
                child_c.with_tight_height(h.clamp(constraints.min_height, constraints.max_height));
        }
        let size = if let Some(child) = self.child.as_mut() {
            let mut child_cx = cx.child(cx.origin);
            child.layout(&mut child_cx, child_c)
        } else {
            Size::new(
                self.width.unwrap_or(constraints.min_width),
                self.height.unwrap_or(constraints.min_height),
            )
        };
        let size = constraints.constrain(Size {
            width: self.width.unwrap_or(size.width),
            height: self.height.unwrap_or(size.height),
        });
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}

/// Swap left and right insets when `rtl` is true.
pub(crate) fn mirror_insets(insets: Insets, rtl: bool) -> Insets {
    if rtl {
        Insets {
            left: insets.right,
            right: insets.left,
            ..insets
        }
    } else {
        insets
    }
}

/// Padding around a child widget.
///
/// In RTL mode (`Theme::rtl` or [`Padding::rtl`]), left and right insets are swapped.
pub struct Padding {
    id: WidgetId,
    insets: Insets,
    rtl: Option<bool>,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl Padding {
    pub fn new(insets: Insets) -> Self {
        Self {
            id: next_id(),
            insets,
            rtl: None,
            child: None,
            bounds: Rect::ZERO,
        }
    }

    /// Force RTL (`true`) or LTR (`false`) mirroring independently of the theme.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = Some(rtl);
        self
    }

    fn effective_insets(&self, theme_rtl: bool) -> Insets {
        mirror_insets(self.insets, self.rtl.unwrap_or(theme_rtl))
    }

    pub fn all(v: f32) -> Self {
        Self::new(Insets::all(v))
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.child = Some(Box::new(child));
        self
    }
}

impl Widget for Padding {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let insets = self.effective_insets(cx.is_rtl());
        let inner = constraints.deflate(insets.horizontal(), insets.vertical());
        let origin = cx.origin.translate(insets.left, insets.top);
        let child_size = if let Some(child) = self.child.as_mut() {
            let mut child_cx = cx.child(origin);
            child.layout(&mut child_cx, inner)
        } else {
            Size::ZERO
        };
        let size = constraints.constrain(Size::new(
            child_size.width + insets.horizontal(),
            child_size.height + insets.vertical(),
        ));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}

/// Center a child in the available space.
pub struct Center {
    id: WidgetId,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl Center {
    pub fn new(child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for Center {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = Size::new(
            if constraints.max_width.is_finite() {
                constraints.max_width
            } else {
                constraints.min_width
            },
            if constraints.max_height.is_finite() {
                constraints.max_height
            } else {
                constraints.min_height
            },
        );
        let size = constraints.constrain(size);
        self.bounds = Rect::new(cx.origin, size);
        if let Some(child) = self.child.as_mut() {
            let loose = Constraints::loose(size);
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            let cs = child.layout(&mut probe, loose);
            let ox = cx.origin.x + ((size.width - cs.width) / 2.0).max(0.0);
            let oy = cx.origin.y + ((size.height - cs.height) / 2.0).max(0.0);
            let mut child_cx = cx.child(Point::new(ox, oy));
            child.layout(&mut child_cx, Constraints::tight(cs));
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}

/// Align a child within the maximum constraints.
pub struct AlignBox {
    id: WidgetId,
    align: Align,
    child: Option<BoxedWidget>,
    bounds: Rect,
}

impl AlignBox {
    pub fn new(align: Align, child: impl Widget + 'static) -> Self {
        Self {
            id: next_id(),
            align,
            child: Some(Box::new(child)),
            bounds: Rect::ZERO,
        }
    }
}

impl Widget for AlignBox {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let size = constraints.constrain(Size::new(
            constraints.max_width.min(10_000.0),
            constraints.max_height.min(10_000.0),
        ));
        self.bounds = Rect::new(cx.origin, size);
        if let Some(child) = self.child.as_mut() {
            let mut probe = LayoutCx {
                origin: Point::ZERO,
                theme: cx.theme,
                scale: cx.scale,
                safe_insets: sylumo_core::geometry::Insets::ZERO,
                ime_insets: sylumo_core::geometry::Insets::ZERO,
            };
            let cs = child.layout(&mut probe, Constraints::loose(size));
            let ox = match self.align {
                Align::Start | Align::Stretch => cx.origin.x,
                Align::Center => cx.origin.x + align_cross(Align::Center, cs.width, size.width),
                Align::End => cx.origin.x + align_cross(Align::End, cs.width, size.width),
            };
            let oy = match self.align {
                Align::Start | Align::Stretch => cx.origin.y,
                Align::Center => cx.origin.y + align_cross(Align::Center, cs.height, size.height),
                Align::End => cx.origin.y + align_cross(Align::End, cs.height, size.height),
            };
            let child_c = if self.align == Align::Stretch {
                Constraints::tight(size)
            } else {
                Constraints::tight(cs)
            };
            let mut child_cx = cx.child(Point::new(ox, oy));
            child.layout(&mut child_cx, child_c);
        }
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        if let Some(child) = &self.child {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if let Some(child) = self.child.as_mut() {
            return child.event(cx, event);
        }
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.child.iter().map(|c| c.as_ref()).collect()
    }
}

fn layout_flex(
    vertical: bool,
    children: &mut [BoxedWidget],
    cx: &mut LayoutCx<'_>,
    constraints: Constraints,
    gap: f32,
    justify: Justify,
    align: Align,
    mirror: bool,
) -> (Size, Rect) {
    let max_main = if vertical {
        constraints.max_height
    } else {
        constraints.max_width
    };
    let max_cross = if vertical {
        constraints.max_width
    } else {
        constraints.max_height
    };

    let child_constraint = if vertical {
        Constraints {
            min_width: 0.0,
            max_width: max_cross,
            min_height: 0.0,
            max_height: f32::INFINITY,
        }
    } else {
        Constraints {
            min_width: 0.0,
            max_width: f32::INFINITY,
            min_height: 0.0,
            max_height: max_cross,
        }
    };

    let mut sizes = Vec::with_capacity(children.len());
    let mut probe = LayoutCx {
        origin: Point::ZERO,
        theme: cx.theme,
        scale: cx.scale,
        safe_insets: sylumo_core::geometry::Insets::ZERO,
        ime_insets: sylumo_core::geometry::Insets::ZERO,
    };
    for child in children.iter_mut() {
        sizes.push(child.layout(&mut probe, child_constraint));
    }

    let mut main_sizes: Vec<f32> = sizes
        .iter()
        .map(|s| if vertical { s.height } else { s.width })
        .collect();
    let flex_total: f32 = children
        .iter()
        .map(|c| c.flex_factor().unwrap_or(0.0).max(0.0))
        .sum();
    if flex_total > 0.0 && max_main.is_finite() {
        let gaps = gap * children.len().saturating_sub(1) as f32;
        let rigid: f32 = children
            .iter()
            .zip(main_sizes.iter())
            .filter(|(c, _)| c.flex_factor().is_none())
            .map(|(_, m)| *m)
            .sum();
        let leftover = (max_main - rigid - gaps).max(0.0);
        for (child, main) in children.iter().zip(main_sizes.iter_mut()) {
            if let Some(weight) = child.flex_factor() {
                *main = leftover * (weight.max(0.0) / flex_total);
            }
        }
        for (size, main) in sizes.iter_mut().zip(main_sizes.iter()) {
            if vertical {
                size.height = *main;
            } else {
                size.width = *main;
            }
        }
    }
    let cross_needed = sizes
        .iter()
        .map(|s| if vertical { s.width } else { s.height })
        .fold(0.0_f32, f32::max);

    let content_main =
        main_sizes.iter().sum::<f32>() + gap * children.len().saturating_sub(1) as f32;
    let main_total = if max_main.is_finite() {
        max_main.max(content_main)
    } else {
        content_main
    };
    let cross_total = if max_cross.is_finite() && align == Align::Stretch {
        max_cross
    } else if max_cross.is_finite() {
        max_cross.max(cross_needed)
    } else {
        cross_needed
    };

    let offsets = flex_main_offsets(&main_sizes, gap, main_total, justify);
    // RTL rows: mirror main-axis positions inside the final main extent.
    let main_extent = main_total.min(max_main);
    for (i, child) in children.iter_mut().enumerate() {
        let main_off = if mirror && !vertical {
            main_extent - offsets[i] - main_sizes[i]
        } else {
            offsets[i]
        };
        let cross_off = align_cross(
            align,
            if vertical {
                sizes[i].width
            } else {
                sizes[i].height
            },
            cross_total,
        );
        let origin = if vertical {
            Point::new(cx.origin.x + cross_off, cx.origin.y + main_off)
        } else {
            Point::new(cx.origin.x + main_off, cx.origin.y + cross_off)
        };
        let child_size = sizes[i];
        let mut c = Constraints::tight(child_size);
        if align == Align::Stretch {
            if vertical {
                c = c.with_tight_width(cross_total);
            } else {
                c = c.with_tight_height(cross_total);
            }
        }
        let mut child_cx = cx.child(origin);
        child.layout(&mut child_cx, c);
    }

    let size = if vertical {
        constraints.constrain(Size::new(cross_total, main_total.min(max_main)))
    } else {
        constraints.constrain(Size::new(main_total.min(max_main), cross_total))
    };
    let bounds = Rect::new(cx.origin, size);
    (size, bounds)
}

fn event_children(
    children: &mut [BoxedWidget],
    cx: &mut EventCx<'_>,
    event: &Event,
) -> EventResult {
    // Paint order is front-to-back; hit testing walks the reverse order.
    for child in children.iter_mut().rev() {
        let r = child.event(cx, event);
        if r == EventResult::Handled {
            return EventResult::Handled;
        }
    }
    EventResult::Ignored
}

/// Horizontal flex container.
///
/// In RTL mode (`Theme::rtl` or [`Row::rtl`]), children are laid out from the right edge, so the first child is the rightmost.
pub struct Row {
    id: WidgetId,
    children: Vec<BoxedWidget>,
    gap: f32,
    justify: Justify,
    align: Align,
    rtl: Option<bool>,
    bounds: Rect,
}

impl Row {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            children: Vec::new(),
            gap: 0.0,
            justify: Justify::Start,
            align: Align::Start,
            rtl: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn justify(mut self, justify: Justify) -> Self {
        self.justify = justify;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Force RTL (`true`) or LTR (`false`) order independently of the theme.
    pub fn rtl(mut self, rtl: bool) -> Self {
        self.rtl = Some(rtl);
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Box::new(child));
        self
    }

    /// Append a child through a mutable reference.
    pub fn add(&mut self, child: impl Widget + 'static) {
        self.children.push(Box::new(child));
    }
}

impl Default for Row {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Row {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let (size, bounds) = layout_flex(
            false,
            &mut self.children,
            cx,
            constraints,
            self.gap,
            self.justify,
            self.align,
            self.rtl.unwrap_or(cx.is_rtl()),
        );
        self.bounds = bounds;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        for child in &self.children {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        event_children(&mut self.children, cx, event)
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }
}

pub struct Column {
    id: WidgetId,
    children: Vec<BoxedWidget>,
    gap: f32,
    justify: Justify,
    align: Align,
    bounds: Rect,
}

impl Column {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            children: Vec::new(),
            gap: 0.0,
            justify: Justify::Start,
            align: Align::Start,
            bounds: Rect::ZERO,
        }
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn justify(mut self, justify: Justify) -> Self {
        self.justify = justify;
        self
    }

    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Box::new(child));
        self
    }

    pub fn add(&mut self, child: impl Widget + 'static) {
        self.children.push(Box::new(child));
    }
}

impl Default for Column {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Column {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let (size, bounds) = layout_flex(
            true,
            &mut self.children,
            cx,
            constraints,
            self.gap,
            self.justify,
            self.align,
            false,
        );
        self.bounds = bounds;
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        for child in &self.children {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        event_children(&mut self.children, cx, event)
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }
}

/// Overlay layers, with later children painted on top.
pub struct Stack {
    id: WidgetId,
    children: Vec<BoxedWidget>,
    bounds: Rect,
}

impl Stack {
    pub fn new() -> Self {
        Self {
            id: next_id(),
            children: Vec::new(),
            bounds: Rect::ZERO,
        }
    }

    pub fn child(mut self, child: impl Widget + 'static) -> Self {
        self.children.push(Box::new(child));
        self
    }
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Stack {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let mut max = Size::ZERO;
        for child in &mut self.children {
            let mut child_cx = cx.child(cx.origin);
            let s = child.layout(&mut child_cx, constraints);
            max = max.max(s);
        }
        let size = constraints.constrain(max);
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        for child in &self.children {
            child.paint(cx, painter);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        event_children(&mut self.children, cx, event)
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn child_widgets(&self) -> Vec<&dyn Widget> {
        self.children.iter().map(|c| c.as_ref()).collect()
    }
}

#[cfg(test)]
mod rtl_tests {
    use super::*;
    use sylumo_core::style::Theme;

    fn layout(w: &mut dyn Widget, theme: &Theme) -> Size {
        let mut cx = LayoutCx {
            origin: Point::ZERO,
            theme,
            scale: 1.0,
            safe_insets: sylumo_core::geometry::Insets::ZERO,
            ime_insets: sylumo_core::geometry::Insets::ZERO,
        };
        w.layout(&mut cx, Constraints::tight(Size::new(100.0, 20.0)))
    }

    fn row() -> Row {
        Row::new()
            .gap(4.0)
            .child(SizedBox::exact(10.0, 10.0))
            .child(SizedBox::exact(20.0, 10.0))
    }

    #[test]
    fn row_ltr_default() {
        let mut r = row();
        layout(&mut r, &Theme::util_light());
        let b: Vec<_> = r
            .child_widgets()
            .iter()
            .map(|c| c.bounds().left())
            .collect();
        assert_eq!(b, vec![0.0, 14.0]);
    }

    #[test]
    fn row_rtl_reverses_children() {
        let mut r = row();
        layout(&mut r, &Theme::util_light().with_rtl(true));
        let b: Vec<_> = r
            .child_widgets()
            .iter()
            .map(|c| c.bounds().left())
            .collect();
        assert_eq!(b, vec![90.0, 66.0]);
    }

    #[test]
    fn row_explicit_override_beats_theme() {
        let mut r = row().rtl(false);
        layout(&mut r, &Theme::util_light().with_rtl(true));
        assert_eq!(r.child_widgets()[0].bounds().left(), 0.0);
    }

    #[test]
    fn padding_mirrors_insets() {
        let ins = Insets {
            top: 1.0,
            right: 2.0,
            bottom: 3.0,
            left: 4.0,
        };
        let mut p = Padding::new(ins).child(SizedBox::exact(10.0, 10.0));
        layout(&mut p, &Theme::util_light().with_rtl(true));
        assert_eq!(p.child_widgets()[0].bounds().left(), 2.0);
        let mut p = Padding::new(ins).child(SizedBox::exact(10.0, 10.0));
        layout(&mut p, &Theme::util_light());
        assert_eq!(p.child_widgets()[0].bounds().left(), 4.0);
    }

    #[test]
    fn theme_locale_flag() {
        assert!(
            Theme::util_light()
                .with_locale(&sylumo_core::locale::Locale::new("ar"))
                .rtl
        );
        assert!(
            !Theme::util_light()
                .with_locale(&sylumo_core::locale::Locale::new("en"))
                .rtl
        );
    }
}
