/// Keeps the installed app up to date. Builds without one simply never update.
pub trait Updater {
    /// Looks for a new version and shows the result to the user.
    fn check(&self);
    /// Whether a check or a download runs in the background.
    fn busy(&self) -> bool;
    /// The time of the last check, in milliseconds.
    fn last_check(&self) -> Option<i64>;
    fn automatic(&self) -> bool;
    fn set_automatic(&self, on: bool);
}

#[cfg(not(target_os = "macos"))]
pub fn start() -> Option<std::rc::Rc<dyn Updater>> {
    None
}

#[cfg(target_os = "macos")]
pub use sparkle::start;

#[cfg(target_os = "macos")]
mod sparkle {
    use std::rc::Rc;

    use objc2::msg_send;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSBundle, NSDate, NSString};

    use super::Updater;

    struct Sparkle {
        controller: Retained<AnyObject>,
        updater: Retained<AnyObject>,
    }

    /// Starts the framework inside the app bundle. It then checks for updates
    /// on its own, as configured in `Info.plist`. Call this on the main thread.
    pub fn start() -> Option<Rc<dyn Updater>> {
        let frameworks = NSBundle::mainBundle().privateFrameworksPath()?;
        let path = NSString::from_str(&format!("{frameworks}/Sparkle.framework"));
        let framework = NSBundle::bundleWithPath(&path)?;
        // SAFETY: The class exists only after loading, and the selectors and
        // types below are those of SPUStandardUpdaterController in Sparkle 2.
        let controller: Retained<AnyObject> = unsafe {
            if !framework.load() {
                return None;
            }
            let class = AnyClass::get(c"SPUStandardUpdaterController")?;
            let controller: Allocated<AnyObject> = msg_send![class, alloc];
            msg_send![
                controller,
                initWithStartingUpdater: true,
                updaterDelegate: None::<&AnyObject>,
                userDriverDelegate: None::<&AnyObject>,
            ]
        };
        // SAFETY: A readonly property of the controller, which is never nil.
        let updater = unsafe { msg_send![&*controller, updater] };
        Some(Rc::new(Sparkle {
            controller,
            updater,
        }))
    }

    impl Updater for Sparkle {
        fn check(&self) {
            // SAFETY: An action method that accepts any sender.
            unsafe { msg_send![&*self.controller, checkForUpdates: None::<&AnyObject>] }
        }

        // SAFETY (all below): Properties of SPUUpdater with these types.
        fn busy(&self) -> bool {
            let ready: bool = unsafe { msg_send![&*self.updater, canCheckForUpdates] };
            !ready
        }

        fn last_check(&self) -> Option<i64> {
            let date: Option<Retained<NSDate>> =
                unsafe { msg_send![&*self.updater, lastUpdateCheckDate] };
            date.map(|date| (date.timeIntervalSince1970() * 1000.) as i64)
        }

        fn automatic(&self) -> bool {
            unsafe { msg_send![&*self.updater, automaticallyChecksForUpdates] }
        }

        fn set_automatic(&self, on: bool) {
            unsafe { msg_send![&*self.updater, setAutomaticallyChecksForUpdates: on] }
        }
    }
}
