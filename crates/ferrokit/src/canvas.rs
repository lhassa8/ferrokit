//! A drawing canvas: draw shapes and text with a [`Painter`]. The drawing
//! is recorded and replayed by a native view, and recorded again when the
//! signals it reads change or the canvas resizes. Charts
//! ([`bar_chart`](crate::bar_chart), [`line_chart`](crate::line_chart)) are
//! built on it.
//!
//! Coordinates are points from the top-left corner. Colours are
//! [`Color`]s: the system's (they follow Dark Mode) or fixed sRGB.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ferrokit_core::text::Color;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2::AnyThread;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{
    NSAccessibility, NSBezierPath, NSDragOperation, NSDraggingContext, NSDraggingItem, NSDraggingSession, NSDraggingSource, NSEvent, NSFont, NSImage, NSColor, NSColorSpace,
    NSResponder, NSTrackingArea, NSTrackingAreaOptions, NSView,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

use crate::signal::{Effect, Signal, untrack};
use crate::view::{Align, Cx, Node, Size, View};

/// One drawing operation (recorded, then replayed when AppKit draws).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Op {
    Fill { shape: Shape, color: Color, opacity: f64 },
    Stroke { shape: Shape, color: Color, opacity: f64, width: f64 },
    Text { x: f64, y: f64, text: String, size: f64, bold: bool, color: Color, opacity: f64, align: Align },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Shape {
    Rect { x: f64, y: f64, w: f64, h: f64, radius: f64 },
    Ellipse { x: f64, y: f64, w: f64, h: f64 },
    Path { points: Vec<(f64, f64)>, closed: bool },
    /// Part of a circle, clockwise from `start` to `end` degrees (0 at the
    /// top), drawn with round ends.
    Arc { cx: f64, cy: f64, r: f64, start: f64, end: f64 },
}

/// Draws on a [`canvas`]: shapes and text, in points from the top-left
/// corner.
pub struct Painter {
    pub(crate) ops: Vec<Op>,
    width: f64,
    height: f64,
    opacity: f64,
}

impl Painter {
    pub(crate) fn new(width: f64, height: f64) -> Self {
        Painter { ops: Vec::new(), width, height, opacity: 1.0 }
    }

    /// The canvas's width in points.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The canvas's height in points.
    pub fn height(&self) -> f64 {
        self.height
    }

    /// The opacity (0–1) of what's drawn next.
    pub fn set_opacity(&mut self, opacity: f64) {
        self.opacity = opacity.clamp(0.0, 1.0);
    }

    fn fill(&mut self, shape: Shape, color: Color) {
        self.ops.push(Op::Fill { shape, color, opacity: self.opacity });
    }

    fn stroke(&mut self, shape: Shape, color: Color, width: f64) {
        self.ops.push(Op::Stroke { shape, color, opacity: self.opacity, width });
    }

    /// Fills a rectangle.
    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Color) {
        self.fill(Shape::Rect { x, y, w, h, radius: 0.0 }, color);
    }

    /// Fills a rectangle with rounded corners.
    pub fn fill_rounded_rect(&mut self, x: f64, y: f64, w: f64, h: f64, radius: f64, color: Color) {
        self.fill(Shape::Rect { x, y, w, h, radius }, color);
    }

    /// Outlines a rectangle.
    pub fn stroke_rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Color, width: f64) {
        self.stroke(Shape::Rect { x, y, w, h, radius: 0.0 }, color, width);
    }

    /// Fills a circle around `cx, cy`.
    pub fn fill_circle(&mut self, cx: f64, cy: f64, r: f64, color: Color) {
        self.fill(Shape::Ellipse { x: cx - r, y: cy - r, w: 2.0 * r, h: 2.0 * r }, color);
    }

    /// Outlines a circle around `cx, cy`.
    pub fn stroke_circle(&mut self, cx: f64, cy: f64, r: f64, color: Color, width: f64) {
        self.stroke(Shape::Ellipse { x: cx - r, y: cy - r, w: 2.0 * r, h: 2.0 * r }, color, width);
    }

    /// Part of a circle around `cx, cy`, clockwise through `degrees` with 0
    /// at the top, with round ends: progress rings and gauges.
    /// `stroke_arc(cx, cy, r, 0.0..360.0 * done, ..)` is a ring `done` full.
    pub fn stroke_arc(&mut self, cx: f64, cy: f64, r: f64, degrees: std::ops::Range<f64>, color: Color, width: f64) {
        let (start, end) = (degrees.start, degrees.end);
        if end > start {
            self.stroke(Shape::Arc { cx, cy, r, start, end: end.min(start + 360.0) }, color, width);
        }
    }

    /// A straight line.
    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, color: Color, width: f64) {
        self.stroke(Shape::Path { points: vec![(x1, y1), (x2, y2)], closed: false }, color, width);
    }

    /// Lines through `points`.
    pub fn polyline(&mut self, points: &[(f64, f64)], color: Color, width: f64) {
        if points.len() >= 2 {
            self.stroke(Shape::Path { points: points.to_vec(), closed: false }, color, width);
        }
    }

    /// Fills the polygon through `points`.
    pub fn fill_polygon(&mut self, points: &[(f64, f64)], color: Color) {
        if points.len() >= 3 {
            self.fill(Shape::Path { points: points.to_vec(), closed: true }, color);
        }
    }

    /// Text in the system font at `size` points. `x` is its start, centre
    /// or end (`align`); `y` is its top.
    pub fn text(&mut self, x: f64, y: f64, text: &str, size: f64, color: Color, align: Align) {
        self.ops.push(Op::Text { x, y, text: text.into(), size, bold: false, color, opacity: self.opacity, align });
    }

    /// Bold text (see [`text`](Self::text)).
    pub fn bold_text(&mut self, x: f64, y: f64, text: &str, size: f64, color: Color, align: Align) {
        self.ops.push(Op::Text { x, y, text: text.into(), size, bold: true, color, opacity: self.opacity, align });
    }

    /// The width and height of `text` at `size` points.
    pub fn measure(&self, text: &str, size: f64) -> (f64, f64) {
        measure(text, size, false)
    }
}

fn font(size: f64, bold: bool) -> Retained<NSFont> {
    if bold { NSFont::boldSystemFontOfSize(size) } else { NSFont::systemFontOfSize(size) }
}

fn attributes(size: f64, bold: bool, color: Option<(Color, f64)>) -> Retained<objc2_foundation::NSDictionary<NSString, AnyObject>> {
    use objc2_app_kit::{NSFontAttributeName, NSForegroundColorAttributeName};
    let font: Retained<AnyObject> = Retained::into_super(Retained::into_super(font(size, bold)));
    // SAFETY: the standard attribute keys, with a font and a colour.
    unsafe {
        match color {
            Some((c, opacity)) => {
                let c: Retained<AnyObject> = Retained::into_super(Retained::into_super(faded(c, opacity)));
                objc2_foundation::NSDictionary::from_retained_objects(&[NSFontAttributeName, NSForegroundColorAttributeName], &[font, c])
            }
            None => objc2_foundation::NSDictionary::from_retained_objects(&[NSFontAttributeName], &[font]),
        }
    }
}

pub(crate) fn measure(text: &str, size: f64, bold: bool) -> (f64, f64) {
    let attrs = attributes(size, bold, None);
    // SAFETY: measuring a string with font attributes.
    let s = unsafe { objc2_app_kit::NSStringDrawing::sizeWithAttributes(&*NSString::from_str(text), Some(&attrs)) };
    (s.width, s.height)
}

fn path(shape: &Shape) -> Retained<NSBezierPath> {
    match shape {
        Shape::Rect { x, y, w, h, radius } if *radius > 0.0 => {
            NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(NSRect::new(NSPoint::new(*x, *y), NSSize::new(*w, *h)), *radius, *radius)
        }
        Shape::Rect { x, y, w, h, .. } => NSBezierPath::bezierPathWithRect(NSRect::new(NSPoint::new(*x, *y), NSSize::new(*w, *h))),
        Shape::Ellipse { x, y, w, h } => NSBezierPath::bezierPathWithOvalInRect(NSRect::new(NSPoint::new(*x, *y), NSSize::new(*w, *h))),
        Shape::Arc { cx, cy, r, start, end } => {
            // Points every 2 degrees (or closer): smooth at any ring size.
            let steps = (((end - start) / 2.0).ceil() as usize).max(2);
            let p = NSBezierPath::bezierPath();
            for i in 0..=steps {
                let a = (start + (end - start) * i as f64 / steps as f64).to_radians();
                // Flipped: y grows down, so the top is cy - r.
                let pt = NSPoint::new(cx + r * a.sin(), cy - r * a.cos());
                if i == 0 { p.moveToPoint(pt) } else { p.lineToPoint(pt) }
            }
            p.setLineCapStyle(objc2_app_kit::NSLineCapStyle::Round);
            p
        }
        Shape::Path { points, closed } => {
            let p = NSBezierPath::bezierPath();
            for (i, &(x, y)) in points.iter().enumerate() {
                if i == 0 {
                    p.moveToPoint(NSPoint::new(x, y));
                } else {
                    p.lineToPoint(NSPoint::new(x, y));
                }
            }
            if *closed {
                p.closePath();
            }
            p
        }
    }
}

/// The colour at `opacity`, on top of its own alpha: system colours such as
/// the separator are partly transparent, and `colorWithAlphaComponent`
/// alone would make them solid. Resolved in the current drawing appearance.
fn faded(color: Color, opacity: f64) -> Retained<NSColor> {
    let c = color.ns();
    if opacity >= 1.0 {
        return c;
    }
    let c = c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()).unwrap_or(c);
    let alpha = c.alphaComponent() * opacity;
    c.colorWithAlphaComponent(alpha)
}

fn replay(ops: &[Op]) {
    for op in ops {
        match op {
            Op::Fill { shape, color, opacity } => {
                faded(*color, *opacity).setFill();
                path(shape).fill();
            }
            Op::Stroke { shape, color, opacity, width } => {
                faded(*color, *opacity).setStroke();
                let p = path(shape);
                p.setLineWidth(*width);
                p.setLineJoinStyle(objc2_app_kit::NSLineJoinStyle::Round);
                p.stroke();
            }
            Op::Text { x, y, text, size, bold, color, opacity, align } => {
                let attrs = attributes(*size, *bold, Some((*color, *opacity)));
                let s = NSString::from_str(text);
                // SAFETY: drawing a string in the current (flipped) context.
                unsafe {
                    let w = objc2_app_kit::NSStringDrawing::sizeWithAttributes(&*s, Some(&attrs)).width;
                    let x = match align {
                        Align::Start => *x,
                        Align::Center => x - w / 2.0,
                        Align::End => x - w,
                    };
                    objc2_app_kit::NSStringDrawing::drawAtPoint_withAttributes(&*s, NSPoint::new(x, *y), Some(&attrs));
                }
            }
        }
    }
}

type Draw = Rc<dyn Fn(&mut Painter)>;
type Hover = Rc<dyn Fn(Option<(f64, f64)>)>;
type Click = Rc<dyn Fn(f64, f64)>;
/// Scrolled by `dx, dy` points with the pointer at `x, y`; true if used.
type Scroll = Rc<dyn Fn(f64, f64, f64, f64) -> bool>;
/// Pinched by `amount` (0.1 is 10% larger) at `x, y`; true if used.
type Magnify = Rc<dyn Fn(f64, f64, f64) -> bool>;

type Drag = Rc<dyn Fn() -> Option<crate::DragItem>>;
type Move = Rc<dyn Fn(CanvasDrag)>;

/// A drag inside a canvas (see [`Canvas::on_drag`]), in the canvas's
/// coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CanvasDrag {
    /// The drag started: where the mouse went down (x, y).
    Began(f64, f64),
    /// The pointer moved, the button still down.
    Moved(f64, f64),
    /// The button came up.
    Ended(f64, f64),
}

pub(crate) struct CanvasState {
    ops: RefCell<Vec<Op>>,
    size: Cell<Option<Signal<(f64, f64)>>>,
    hover: RefCell<Option<Hover>>,
    click: RefCell<Option<Click>>,
    double_click: RefCell<Option<Click>>,
    scroll: RefCell<Option<Scroll>>,
    magnify: RefCell<Option<Magnify>>,
    drag: RefCell<Option<Drag>>,
    moved: RefCell<Option<Move>>,
    /// Whether a drag inside the canvas is under way.
    dragging: Cell<bool>,
    /// Where the mouse went down, until a drag starts.
    down: Cell<Option<NSPoint>>,
    /// Drawing for an image: on the content background, not transparent.
    opaque: Cell<bool>,
    /// Where the pointer is over the canvas (for its hover), if it is.
    pointer: Cell<Option<NSPoint>>,
    /// The drawing, for recording it again outside its effect (an export
    /// inside a batch can't wait for the effect to run).
    draw: RefCell<Option<Draw>>,
}

define_class!(
    // Replays the recorded drawing; reports its size, hover and clicks.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "FerrokitCanvas"]
    #[ivars = CanvasState]
    pub(crate) struct CanvasView;

    impl CanvasView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            crate::failure::guard("a canvas (draw_rect)", (), || {
                if self.ivars().opaque.get() {
                    Color::Background.ns().setFill();
                    NSBezierPath::fillRect(self.bounds());
                }
                replay(&self.ivars().ops.borrow());
            })
        }

        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            crate::failure::guard("a canvas (set_frame_size)", (), || {
                let _: () = unsafe { msg_send![super(self), setFrameSize: size] };
                if let Some(s) = self.ivars().size.get() {
                    s.set_if_changed((size.width, size.height));
                }
            })
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            crate::failure::guard("a canvas (appearance_changed)", (), || {
                // Named colours resolve when drawn: draw again in the new look.
                self.setNeedsDisplay(true);
            })
        }

        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            // Kept for the call: a handler may remove the canvas.
            let _keep = objc2::Message::retain(self);
            let p = self.convertPoint_fromView(event.locationInWindow(), None);
            self.ivars().pointer.set(Some(p));
            let hover = self.ivars().hover.borrow().clone();
            if let Some(f) = hover {
                crate::failure::entry("a canvas's hover", (), || f(Some((p.x, p.y))));
            }
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            let _keep = objc2::Message::retain(self);
            self.ivars().pointer.set(None);
            let hover = self.ivars().hover.borrow().clone();
            if let Some(f) = hover {
                crate::failure::entry("a canvas's hover", (), || f(None));
            }
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let _keep = objc2::Message::retain(self);
            let p = self.convertPoint_fromView(event.locationInWindow(), None);
            self.ivars().down.set(Some(p));
            let click = self.ivars().click.borrow().clone();
            if let Some(f) = click {
                crate::failure::entry("a canvas's click", (), || f(p.x, p.y));
            }
            // The second click of a double click: the click ran too (it
            // selects, as in the Finder), then the double click (it opens).
            let double = self.ivars().double_click.borrow().clone();
            if let Some(f) = double.filter(|_| event.clickCount() == 2) {
                crate::failure::entry("a canvas's double click", (), || f(p.x, p.y));
            }
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            let _keep = objc2::Message::retain(self);
            let p = self.convertPoint_fromView(event.locationInWindow(), None);
            let moved = self.ivars().moved.borrow().clone();
            if let Some(f) = moved {
                if self.ivars().dragging.get() {
                    crate::failure::entry("a canvas's drag", (), || f(CanvasDrag::Moved(p.x, p.y)));
                    return;
                }
                let Some(start) = self.ivars().down.get() else { return };
                if (p.x - start.x).hypot(p.y - start.y) >= 4.0 {
                    self.ivars().dragging.set(true);
                    crate::failure::entry("a canvas's drag", (), || {
                        f(CanvasDrag::Began(start.x, start.y));
                        f(CanvasDrag::Moved(p.x, p.y));
                    });
                }
                return;
            }
            let Some(start) = self.ivars().down.get() else { return };
            if (p.x - start.x).hypot(p.y - start.y) < 4.0 {
                return;
            }
            self.ivars().down.set(None);
            let drag = self.ivars().drag.borrow().clone();
            if let Some(item) = drag.and_then(|f| crate::failure::guard("a canvas's drag item", None, || f())) {
                self.begin_drag(&item, event);
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            let _keep = objc2::Message::retain(self);
            let p = self.convertPoint_fromView(event.locationInWindow(), None);
            self.ivars().down.set(None);
            if self.ivars().dragging.replace(false) {
                let moved = self.ivars().moved.borrow().clone();
                if let Some(f) = moved {
                    crate::failure::entry("a canvas's drag", (), || f(CanvasDrag::Ended(p.x, p.y)));
                }
            }
        }

        // Scrolling the canvas goes to its handler; what it doesn't use (or
        // all of it, without one) goes on to an enclosing scroll view.
        // ⌘-scroll zooms, for a mouse without pinch.
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            let _keep = objc2::Message::retain(self);
            let p = self.convertPoint_fromView(event.locationInWindow(), None);
            let scale = if event.hasPreciseScrollingDeltas() { 1.0 } else { 10.0 };
            let (dx, dy) = (event.scrollingDeltaX() * scale, event.scrollingDeltaY() * scale);
            let used = if event.modifierFlags().contains(objc2_app_kit::NSEventModifierFlags::Command) {
                let magnify = self.ivars().magnify.borrow().clone();
                magnify.is_some_and(|f| crate::failure::entry("a canvas's pinch", false, || f(dy / 200.0, p.x, p.y)))
            } else {
                let scroll = self.ivars().scroll.borrow().clone();
                scroll.is_some_and(|f| crate::failure::entry("a canvas's scroll", false, || f(dx, dy, p.x, p.y)))
            };
            if !used {
                // SAFETY: NSResponder's own handling (passes it up the chain).
                let _: () = unsafe { msg_send![super(self), scrollWheel: event] };
            }
        }

        #[unsafe(method(magnifyWithEvent:))]
        fn magnify_with(&self, event: &NSEvent) {
            let _keep = objc2::Message::retain(self);
            let p = self.convertPoint_fromView(event.locationInWindow(), None);
            let magnify = self.ivars().magnify.borrow().clone();
            if !magnify.is_some_and(|f| crate::failure::entry("a canvas's pinch", false, || f(event.magnification(), p.x, p.y))) {
                // SAFETY: as for scrolling.
                let _: () = unsafe { msg_send![super(self), magnifyWithEvent: event] };
            }
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        // Without a description a canvas is decoration (a tinted circle
        // behind a symbol): hidden from VoiceOver, as an image without one is.
        #[unsafe(method(isAccessibilityElement))]
        fn is_ax_element(&self) -> bool {
            let view: &NSView = self;
            objc2_app_kit::NSAccessibility::accessibilityLabel(view).is_some_and(|l| l.length() > 0)
        }
    }

    unsafe impl NSObjectProtocol for CanvasView {}

    unsafe impl NSDraggingSource for CanvasView {
        #[unsafe(method(draggingSession:sourceOperationMaskForDraggingContext:))]
        fn operation_mask(&self, _session: &NSDraggingSession, _context: NSDraggingContext) -> NSDragOperation {
            NSDragOperation::Copy
        }
    }
);

impl CanvasView {
    fn begin_drag(&self, item: &crate::DragItem, event: &NSEvent) {
        let dragging = NSDraggingItem::initWithPasteboardWriter(NSDraggingItem::alloc(), &item.writer());
        // The drag shows the canvas as it looks.
        let image = png(self).and_then(|png| NSImage::initWithData(NSImage::alloc(), &objc2_foundation::NSData::with_bytes(&png)));
        // SAFETY: an image (or none) as the dragged item's picture.
        unsafe { dragging.setDraggingFrame_contents(self.bounds(), image.as_deref().map(|i| i.as_ref())) };
        let items = objc2_foundation::NSArray::from_retained_slice(&[dragging]);
        self.beginDraggingSessionWithItems_event_source(&items, event, ProtocolObject::from_ref(self));
    }
}

/// The canvas as a PNG, on the content background (2× on Retina), drawn as
/// it looks without the pointer over it (no hover readout in an export).
pub(crate) fn png(view: &NSView) -> Option<Vec<u8>> {
    let canvas = view.downcast_ref::<CanvasView>()?;
    let hover = canvas.ivars().hover.borrow().clone().zip(canvas.ivars().pointer.get());
    if let Some((f, _)) = &hover {
        crate::failure::entry("a canvas's hover", (), || f(None));
        record(canvas);
    }
    canvas.ivars().opaque.set(true);
    let rep = view.bitmapImageRepForCachingDisplayInRect(view.bounds());
    if let Some(rep) = &rep {
        view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), rep);
    }
    canvas.ivars().opaque.set(false);
    if let Some((f, p)) = &hover {
        crate::failure::entry("a canvas's hover", (), || f(Some((p.x, p.y))));
        record(canvas);
    }
    // SAFETY: encoding a bitmap as PNG with no options.
    let data = unsafe { rep?.representationUsingType_properties(objc2_app_kit::NSBitmapImageFileType::PNG, &objc2_foundation::NSDictionary::new()) }?;
    Some(data.to_vec())
}

/// Records the drawing again now, with the signals' current values.
fn record(canvas: &CanvasView) {
    let Some(draw) = canvas.ivars().draw.borrow().clone() else { return };
    let size = canvas.bounds().size;
    let mut painter = Painter::new(size.width, size.height);
    if size.width > 0.0 && size.height > 0.0 {
        untrack(|| draw(&mut painter));
    }
    *canvas.ivars().ops.borrow_mut() = painter.ops;
    canvas.setNeedsDisplay(true);
}

/// A drawing canvas, made by [`canvas`].
pub struct Canvas {
    draw: Draw,
    hover: Option<Hover>,
    click: Option<Click>,
    double_click: Option<Click>,
    scroll: Option<Scroll>,
    magnify: Option<Magnify>,
    description: Option<Rc<dyn Fn() -> String>>,
    min: Size,
    drag: Option<Drag>,
    moved: Option<Move>,
    export: Option<String>,
    /// Whether it takes extra width and height (both, unless a chart says).
    grows: (bool, bool),
}

impl Canvas {
    /// Drags inside the canvas: moving something it draws (a card on a
    /// diagram). `f` gets [`CanvasDrag::Began`] once the pointer has moved a
    /// few points with the button down, then `Moved` and `Ended`. A canvas
    /// with `on_drag` doesn't start [`draggable`](Self::draggable)'s drag out.
    pub fn on_drag(mut self, f: impl Fn(CanvasDrag) + 'static) -> Self {
        self.moved = Some(Rc::new(f));
        self
    }

    /// Called with the pointer's position as it moves over the canvas, and
    /// `None` when it leaves (while the app is active).
    pub fn on_hover(mut self, f: impl Fn(Option<(f64, f64)>) + 'static) -> Self {
        self.hover = Some(Rc::new(f));
        self
    }

    /// Called with the position of a click.
    pub fn on_click(mut self, f: impl Fn(f64, f64) + 'static) -> Self {
        self.click = Some(Rc::new(f));
        self
    }

    /// Called with the position of a double click, after
    /// [`on_click`](Self::on_click) runs for its second click (so a click
    /// can select a tile and a double click open it, as in the Finder).
    /// The interval is the user's double-click setting.
    pub fn on_double_click(mut self, f: impl Fn(f64, f64) + 'static) -> Self {
        self.double_click = Some(Rc::new(f));
        self
    }

    /// Called with how far the user scrolls over the canvas (`dx, dy` in
    /// points, positive to the right and down… as the content would move)
    /// and the pointer's position; returns whether it used the scroll.
    /// What it doesn't use scrolls an enclosing scroll view.
    pub fn on_scroll(mut self, f: impl Fn(f64, f64, f64, f64) -> bool + 'static) -> Self {
        self.scroll = Some(Rc::new(f));
        self
    }

    /// Called as the user pinches (or ⌘-scrolls) over the canvas: how much
    /// larger (0.1 is 10%; negative is smaller) and the pointer's position;
    /// returns whether it used it.
    pub fn on_magnify(mut self, f: impl Fn(f64, f64, f64) -> bool + 'static) -> Self {
        self.magnify = Some(Rc::new(f));
        self
    }

    /// What VoiceOver reads for the canvas (an image to it), kept up to
    /// date as the signals `f` reads change.
    pub fn description(mut self, f: impl Fn() -> String + 'static) -> Self {
        self.description = Some(Rc::new(f));
        self
    }

    /// Dragging the canvas carries what `f` returns (nothing if `None`):
    /// text, an image, a file, or a file written where it's dropped.
    pub fn draggable(mut self, f: impl Fn() -> Option<crate::DragItem> + 'static) -> Self {
        self.drag = Some(Rc::new(f));
        self
    }

    /// The canvas as an image: a right-click menu with Copy Image and Save
    /// Image…, and dragging it out gives `name`.png (to the Finder, Mail,
    /// a document). Charts use this for exporting.
    pub fn exportable(mut self, name: &str) -> Self {
        self.export = Some(name.into());
        self
    }

    /// The smallest size it's laid out at (default 200 × 120); it takes the
    /// room it's given beyond that.
    pub fn min_size(mut self, width: f64, height: f64) -> Self {
        self.min = Size { w: width, h: height };
        self
    }

    /// Takes extra width but keeps its height (a sparkline in a row).
    pub(crate) fn fixed_height(mut self) -> Self {
        self.grows = (true, false);
        self
    }
}

/// A canvas drawn by `draw`, again whenever the signals it reads change or
/// the canvas resizes:
///
/// ```no_run
/// use ferrokit::*;
///
/// let level = Signal::new(0.4);
/// let meter = canvas(move |p| {
///     let w = p.width() * level.get();
///     p.fill_rounded_rect(0.0, 0.0, p.width(), p.height(), 6.0, Color::Separator);
///     p.fill_rounded_rect(0.0, 0.0, w, p.height(), 6.0, Color::Green);
///     p.text(p.width() / 2.0, 4.0, &format!("{:.0}%", level.get() * 100.0), 12.0, Color::Primary, Align::Center);
/// })
/// .description(move || format!("Level {:.0}%", level.get() * 100.0));
/// # let _ = meter;
/// ```
pub fn canvas(draw: impl Fn(&mut Painter) + 'static) -> Canvas {
    Canvas { draw: Rc::new(draw), hover: None, click: None, double_click: None, scroll: None, magnify: None, description: None, min: Size { w: 200.0, h: 120.0 }, drag: None, moved: None, export: None, grows: (true, true) }
}

impl View for Canvas {
    fn build(self, cx: &mut Cx) -> Node {
        let mtm = cx.mtm;
        // The frame it's made with: laid out at that same size, AppKit never
        // calls setFrameSize:, and it must still draw (issue #8).
        let size = Signal::new((self.min.w, self.min.h));
        let view = CanvasView::alloc(mtm).set_ivars(CanvasState {
            ops: RefCell::new(Vec::new()),
            size: Cell::new(Some(size)),
            hover: RefCell::new(self.hover.clone()),
            click: RefCell::new(self.click),
            double_click: RefCell::new(self.double_click),
            scroll: RefCell::new(self.scroll),
            magnify: RefCell::new(self.magnify),
            drag: RefCell::new(self.drag),
            moved: RefCell::new(self.moved),
            dragging: Cell::new(false),
            down: Cell::new(None),
            opaque: Cell::new(false),
            pointer: Cell::new(None),
            draw: RefCell::new(Some(self.draw.clone())),
        });
        // SAFETY: NSView's designated initialiser.
        let view: Retained<CanvasView> = unsafe { msg_send![super(view), initWithFrame: NSRect::new(NSPoint::ZERO, NSSize::new(self.min.w, self.min.h))] };
        view.setAccessibilityRole(Some(unsafe { objc2_app_kit::NSAccessibilityImageRole }));
        if self.hover.is_some() {
            // SAFETY: a tracking area owned by the view, following its bounds.
            let area = unsafe {
                NSTrackingArea::initWithRect_options_owner_userInfo(
                    NSTrackingArea::alloc(),
                    NSRect::ZERO,
                    NSTrackingAreaOptions::MouseMoved
                        | NSTrackingAreaOptions::MouseEnteredAndExited
                        | NSTrackingAreaOptions::ActiveInActiveApp
                        | NSTrackingAreaOptions::InVisibleRect,
                    Some(&view),
                    None,
                )
            };
            view.addTrackingArea(&area);
        }
        let ns: Retained<NSView> = Retained::into_super(view.clone());
        let (mut node, _) = Node::leaf(cx, ns, self.grows, self.min);
        // Record the drawing again when what it reads changes, or the size.
        let (v, draw) = (view.clone(), self.draw);
        node.own(Effect::new(move || {
            let (w, h) = size.get();
            let mut painter = Painter::new(w, h);
            if w > 0.0 && h > 0.0 {
                draw(&mut painter);
            }
            untrack(|| {
                *v.ivars().ops.borrow_mut() = painter.ops;
                v.setNeedsDisplay(true);
            });
        }));
        if let Some(name) = self.export {
            export(&mut node, &view, &name, cx.mtm);
        }
        if let Some(describe) = self.description {
            let v = view.clone();
            node.own(Effect::new(move || {
                let label = describe();
                v.setAccessibilityLabel(Some(&NSString::from_str(&label)));
            }));
        }
        node
    }
}

/// Copy Image / Save Image… and dragging out `name`.png.
fn export(node: &mut Node, view: &Retained<CanvasView>, name: &str, mtm: objc2::MainThreadMarker) {
    let file = format!("{name}.png");
    if view.ivars().drag.borrow().is_none() {
        let (v, file) = (objc2::rc::Weak::from_retained(view), file.clone());
        *view.ivars().drag.borrow_mut() = Some(Rc::new(move || {
            // Rendered now (main thread); written when the drop lands.
            let view = v.load()?;
            let png = std::sync::Arc::new(png(&view)?);
            Some(crate::DragItem::promise(&file, move |path| std::fs::write(path, &*png)))
        }));
    }
    let (copy, save) = (objc2::rc::Weak::from_retained(view), objc2::rc::Weak::from_retained(view));
    let items = vec![
        crate::chrome::menu_item(crate::t("Copy Image"), move || {
            if let Some(png) = copy.load().and_then(|v| png(&v)) {
                crate::Clipboard::general().set_png(&png);
            }
        }),
        crate::chrome::menu_item(crate::t("Save Image…"), move || {
            let Some(v) = save.load() else { return };
            let (Some(png), Some(window)) = (png(&v), v.window()) else { return };
            let window = crate::WindowRef::from_ns(&window);
            let w = window.clone();
            crate::dialogs::save_panel(&window, &file, None, move |path| {
                if let Some(path) = path
                    && let Err(e) = std::fs::write(&path, &png)
                {
                    // Said to the user, once the panel is away.
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let title = crate::t("The document “{name}” couldn't be saved.").replace("{name}", &name);
                    crate::later(move || crate::alert(&w, crate::Alert::new(&title, &e.to_string()).warning(), |_| {}));
                }
            });
        }),
    ];
    let ns: Retained<NSView> = Retained::into_super(view.clone());
    for t in <crate::platform::Native as crate::platform::Platform>::set_context_menu(mtm, &[ns], items) {
        node.keep(t);
    }
}

/// Runs a canvas's click handler at `x, y` (points from its top left), as
/// a click there would; false if it has none.
pub(crate) fn click_at(view: &NSView, x: f64, y: f64) -> bool {
    let Some(f) = view.downcast_ref::<CanvasView>().and_then(|c| c.ivars().click.borrow().clone()) else { return false };
    crate::signal::batch(|| f(x, y));
    true
}

/// Runs a canvas's scroll handler, as a scroll there would; false if it
/// has none or didn't use it.
pub(crate) fn scroll_at(view: &NSView, dx: f64, dy: f64, x: f64, y: f64) -> bool {
    let Some(f) = view.downcast_ref::<CanvasView>().and_then(|c| c.ivars().scroll.borrow().clone()) else { return false };
    crate::signal::batch(|| f(dx, dy, x, y))
}

/// Runs a canvas's pinch handler, as a pinch there would.
pub(crate) fn magnify_at(view: &NSView, amount: f64, x: f64, y: f64) -> bool {
    let Some(f) = view.downcast_ref::<CanvasView>().and_then(|c| c.ivars().magnify.borrow().clone()) else { return false };
    crate::signal::batch(|| f(amount, x, y))
}

/// What dragging a canvas would carry now (for checks).
pub(crate) fn drag_item(view: &NSView) -> Option<crate::DragItem> {
    let drag = view.downcast_ref::<CanvasView>()?.ivars().drag.borrow().clone()?;
    drag()
}

/// What a canvas drew last, one line per operation: `fill rect 10,20 30x40
/// Blue`, `stroke path 120 points Orange`, `text "Jan" 11pt`. `None` if
/// `view` isn't a canvas.
pub(crate) fn describe(view: &NSView) -> Option<Vec<String>> {
    let c = view.downcast_ref::<CanvasView>()?;
    let shape = |s: &Shape| match s {
        Shape::Rect { x, y, w, h, .. } => format!("rect {x:.0},{y:.0} {w:.0}x{h:.0}"),
        Shape::Ellipse { x, y, w, h } => format!("ellipse {:.0},{:.0} {w:.0}x{h:.0}", x + w / 2.0, y + h / 2.0),
        Shape::Path { points, .. } => format!("path {} points", points.len()),
        Shape::Arc { cx, cy, r, start, end } => format!("arc {cx:.0},{cy:.0} r{r:.0} {start:.0}-{end:.0}"),
    };
    Some(
        c.ivars()
            .ops
            .borrow()
            .iter()
            .map(|op| match op {
                Op::Fill { shape: s, color, .. } => format!("fill {} {color:?}", shape(s)),
                Op::Stroke { shape: s, color, .. } => format!("stroke {} {color:?}", shape(s)),
                Op::Text { text, size, .. } => format!("text {text:?} {size:.0}pt"),
            })
            .collect(),
    )
}

/// A drag inside a canvas from `from` to `to`, as its `on_drag` gets one
/// (for checks); false without `on_drag`.
pub(crate) fn move_on(view: &NSView, from: (f64, f64), to: (f64, f64)) -> bool {
    let Some(canvas) = view.downcast_ref::<CanvasView>() else { return false };
    let moved = canvas.ivars().moved.borrow().clone();
    let Some(f) = moved else { return false };
    let mid = ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    f(CanvasDrag::Began(from.0, from.1));
    f(CanvasDrag::Moved(mid.0, mid.1));
    f(CanvasDrag::Moved(to.0, to.1));
    f(CanvasDrag::Ended(to.0, to.1));
    true
}
