//! Lets the app refuse to quit. An update, the Dock or a logout ends the app
//! without the `Quit` action, and GPUI only reports that when it is too late.

#[cfg(not(target_os = "macos"))]
pub fn install(_may_quit: impl Fn() -> bool + 'static) {}

#[cfg(target_os = "macos")]
pub use macos::install;

#[cfg(target_os = "macos")]
mod macos {
    use std::cell::RefCell;

    use objc2::ffi::class_addMethod;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{class, msg_send, sel};

    type MayQuit = Box<dyn Fn() -> bool>;

    thread_local! {
        static MAY_QUIT: RefCell<Option<MayQuit>> = const { RefCell::new(None) };
    }

    extern "C-unwind" fn should_terminate(_: &AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        const CANCEL: usize = 0;
        const NOW: usize = 1;
        MAY_QUIT.with_borrow(|may_quit| match may_quit {
            Some(may_quit) if !may_quit() => CANCEL,
            _ => NOW,
        })
    }

    /// Call this on the main thread while the app runs.
    pub fn install(may_quit: impl Fn() -> bool + 'static) {
        MAY_QUIT.set(Some(Box::new(may_quit)));
        // SAFETY: GPUI's delegate does not implement this method, and the
        // function has the signature that `applicationShouldTerminate:` needs.
        unsafe {
            let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
            let delegate: Option<Retained<AnyObject>> = msg_send![&*app, delegate];
            let Some(delegate) = delegate else { return };
            let class: *const AnyClass = delegate.class();
            class_addMethod(
                class.cast_mut(),
                sel!(applicationShouldTerminate:),
                std::mem::transmute::<
                    extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject) -> usize,
                    Imp,
                >(should_terminate),
                c"Q@:@".as_ptr(),
            );
        }
    }
}
