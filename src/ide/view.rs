//! The host viewport used while Fresh is preparing or running.
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{NSAutoresizingMaskOptions, NSButton, NSTextField, NSView};
use objc2_foundation::{NSRect, NSString};

use crate::terminal_view::{TerminalView, rect};
use crate::workspace::fit;

pub(super) struct Elements {
    origin: u64,
    body: Retained<NSView>,
    status: Retained<NSTextField>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Elements]
    pub(super) struct EditorView;

    impl EditorView {
        #[unsafe(method(potterReturnFromIde:))]
        fn return_to_splits(&self, _sender: Option<&AnyObject>) {
            super::request_return(self.ivars().origin);
        }
    }
);

impl EditorView {
    pub(super) fn new(mtm: MainThreadMarker, origin: u64, frame: NSRect) -> Retained<Self> {
        let body = NSView::initWithFrame(
            NSView::alloc(mtm),
            rect(
                0.0,
                0.0,
                frame.size.width,
                (frame.size.height - 36.0).max(1.0),
            ),
        );
        let status =
            NSTextField::wrappingLabelWithString(&NSString::from_str("Preparando Fresh…"), mtm);
        status.setFrame(rect(
            16.0,
            (body.bounds().size.height - 95.0).max(0.0),
            (body.bounds().size.width - 32.0).max(1.0),
            80.0,
        ));
        status.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        body.addSubview(&status);

        let view = Self::alloc(mtm).set_ivars(Elements {
            origin,
            body: body.clone(),
            status,
        });
        let view: Retained<Self> = unsafe { msg_send![super(view), initWithFrame: frame] };
        body.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        view.addSubview(&body);

        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str("Volver a los splits"),
                Some(&view),
                Some(sel!(potterReturnFromIde:)),
                mtm,
            )
        };
        button.setFrame(rect(10.0, frame.size.height - 30.0, 150.0, 26.0));
        button.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        view.addSubview(&button);
        view
    }

    pub(super) fn editor_frame(&self) -> NSRect {
        self.ivars().body.bounds()
    }

    pub(super) fn show_editor(&self, editor: &TerminalView) {
        self.ivars().status.setHidden(true);
        fit(&self.ivars().body, editor);
    }

    pub(super) fn show_error(&self, error: &str) {
        self.ivars()
            .status
            .setStringValue(&NSString::from_str(error));
        self.ivars().status.setSelectable(true);
    }
}
