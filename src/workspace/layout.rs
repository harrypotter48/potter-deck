//! Construct and size a native split tree.
use super::DELEGATE;
use crate::terminal_view::rect;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, msg_send};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSSplitView, NSSplitViewDividerStyle, NSView};
use objc2_foundation::NSRect;

pub(crate) fn fit(parent: &NSView, child: &NSView) {
    child.setFrame(parent.bounds());
    child.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    parent.addSubview(child);
}

pub(crate) fn divider(
    mtm: MainThreadMarker,
    frame: NSRect,
    vertical: bool,
) -> Retained<NSSplitView> {
    let view: Retained<NSSplitView> =
        unsafe { msg_send![NSSplitView::alloc(mtm), initWithFrame: frame] };
    view.setVertical(vertical);
    view.setDividerStyle(NSSplitViewDividerStyle::Thin);
    DELEGATE.with(|slot| {
        if let Some(delegate) = slot.get() {
            view.setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&**delegate)));
        }
    });
    view
}

pub(super) fn divider_margin(view: &NSSplitView) -> f64 {
    72.0_f64.min((split_extent(view) - view.dividerThickness()).max(0.0) / 2.0)
}

pub(super) fn split_extent(view: &NSSplitView) -> f64 {
    let size = view.bounds().size;
    if view.isVertical() {
        size.width
    } else {
        size.height
    }
}

pub(super) fn half_frame(frame: NSRect, vertical: bool) -> NSRect {
    if vertical {
        rect(0.0, 0.0, frame.size.width / 2.0, frame.size.height)
    } else {
        rect(0.0, 0.0, frame.size.width, frame.size.height / 2.0)
    }
}

pub(super) fn equalize(split: &NSSplitView) {
    split.adjustSubviews();
    if split.arrangedSubviews().count() == 2 {
        split.setPosition_ofDividerAtIndex(
            (split_extent(split) - split.dividerThickness()) / 2.0,
            0,
        );
    }
}

pub(super) fn container(mtm: MainThreadMarker, frame: NSRect, child: &NSView) -> Retained<NSView> {
    let view = NSView::initWithFrame(NSView::alloc(mtm), frame);
    fit(&view, child);
    view
}
