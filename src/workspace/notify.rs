//! macOS notifications through `UNUserNotificationCenter`, which only works inside the app's `.app`.
use std::ptr;

use block2::RcBlock;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{MainThreadOnly, define_class, msg_send};
use objc2_foundation::{MainThreadMarker, NSBundle, NSObjectProtocol, NSString};

#[link(name = "UserNotifications", kind = "framework")]
unsafe extern "C" {}

// UNAuthorizationOptionBadge | Sound | Alert
const OPTIONS: usize = 1 | 2 | 4;

// UNNotificationPresentationOptionSound | List | Banner: macOS hides notifications from the app in front unless it asks.
const PRESENT: usize = 2 | 8 | 16;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct Presenter;

    unsafe impl NSObjectProtocol for Presenter {}

    impl Presenter {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(&self, _center: &AnyObject, _notification: &AnyObject, done: &block2::Block<dyn Fn(usize)>) {
            done.call((PRESENT,));
        }
    }
);

/// Shows a notification. Does nothing outside the `.app` (for example `cargo run`) or without permission.
pub(crate) fn post(title: &str, body: &str) {
    if NSBundle::mainBundle().bundleIdentifier().is_none() {
        return;
    }
    let (Some(center_class), Some(content_class), Some(request_class)) = (
        AnyClass::get(c"UNUserNotificationCenter"),
        AnyClass::get(c"UNMutableNotificationContent"),
        AnyClass::get(c"UNNotificationRequest"),
    ) else {
        return;
    };
    unsafe {
        let center: *mut AnyObject = msg_send![center_class, currentNotificationCenter];
        if center.is_null() {
            return;
        }
        // The center keeps its delegate weakly, so this one lives as long as the app.
        if let Some(mtm) = MainThreadMarker::new() {
            let presenter: objc2::rc::Retained<Presenter> = msg_send![Presenter::alloc(mtm), init];
            let _: () = msg_send![center, setDelegate: &*presenter];
            std::mem::forget(presenter);
        }
        // Asks once; afterwards the system answers from what the user chose.
        let asked = RcBlock::new(|_granted: Bool, _error: *mut AnyObject| {});
        let _: () = msg_send![center, requestAuthorizationWithOptions: OPTIONS, completionHandler: &*asked];

        let content: *mut AnyObject = msg_send![content_class, new];
        let _: () = msg_send![content, setTitle: &*NSString::from_str(title)];
        let _: () = msg_send![content, setBody: &*NSString::from_str(body)];
        let request: *mut AnyObject = msg_send![
            request_class,
            requestWithIdentifier: &*NSString::from_str(&format!("potterdeck-{title}-{body}")),
            content: content,
            trigger: ptr::null::<AnyObject>()
        ];
        let added = RcBlock::new(|_error: *mut AnyObject| {});
        let _: () = msg_send![center, addNotificationRequest: request, withCompletionHandler: &*added];
    }
}
