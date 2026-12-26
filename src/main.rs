mod policy;
mod system;

use std::cell::RefCell;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSColor,
    NSEventMask, NSEventModifierFlags, NSEventType, NSImage, NSImageSymbolConfiguration, NSMenu,
    NSMenuItem, NSStatusBar, NSStatusItem, NSVariableStatusItemLength,
};
use objc2_foundation::{
    NSActivityOptions, NSArray, NSNotification, NSObject, NSProcessInfo,
    NSProcessInfoThermalState, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer, ns_string,
};

use policy::{Decision, Input, Reason};
use system::{Log, Readings, Watchdog};

const CHECK_SECONDS: f64 = 2.0;
const LOG_EVERY: Duration = Duration::from_secs(60);

fn describe(reason: Reason) -> &'static str {
    match reason {
        Reason::LidOpened => "крышку открыли",
        Reason::Overheated => "перегрев",
        Reason::LowBattery => "заряд ниже 10%",
        Reason::SensorsFailed => "датчики не читаются",
    }
}

/// A switch-off that has not been completed yet. Retried on every check.
struct Pending {
    reason: String,
    /// Battery, heat or sensors: a closed lid means sleep even with an external display.
    cutoff: bool,
}

struct Mode {
    now: Readings,
    /// The real system flag, or its last known value while it cannot be read.
    on: bool,
    lid_was_closed: Option<bool>,
    failures: u32,
    pending: Option<Pending>,
    /// Shown in the menu: why the mode ended or could not start.
    note: Option<String>,
    watchdog: Option<Watchdog>,
    log: Log,
    logged_at: Option<Instant>,
}

impl Mode {
    fn start() -> Self {
        let now = system::read();
        let mut mode = Self {
            now,
            on: now.flag.unwrap_or(false),
            lid_was_closed: now.lid_closed,
            failures: 0,
            pending: None,
            note: None,
            watchdog: None,
            log: Log::open(),
            logged_at: None,
        };
        mode.log.write("запуск");
        if now.flag != Some(false) {
            mode.turn_off("сброс при запуске", false);
        }
        mode
    }

    fn input(&self, lid_was_closed: Option<bool>) -> Input {
        Input {
            lid_was_closed,
            lid_closed: self.now.lid_closed,
            charge: self.now.charge,
            plugged_in: self.now.plugged_in,
            critical_heat: self.now.heat == NSProcessInfoThermalState::Critical,
            failures: self.failures,
        }
    }

    fn refresh(&mut self) {
        self.now = system::read();
        self.on = self.now.flag.unwrap_or(self.on);
    }

    fn check(&mut self) {
        let was_on = self.on;
        self.refresh();
        let lid_was_closed = self.lid_was_closed;
        self.lid_was_closed = self.now.lid_closed.or(lid_was_closed);
        self.failures = if self.now.complete() { 0 } else { self.failures + 1 };

        let decision = policy::decide(&self.input(lid_was_closed));
        if let Some(pending) = &mut self.pending {
            pending.cutoff |= matches!(decision, Decision::OffAndSleep(_));
            self.finish_turning_off();
            return;
        }
        if was_on && !self.on {
            return self.turn_off("флаг снят другой программой", false);
        }
        if !self.on {
            return;
        }
        if !was_on {
            self.note = None;
            self.log.write("включено другой программой");
        }
        if lid_was_closed == Some(false) && self.now.lid_closed == Some(true) {
            self.log.write("крышка закрыта, гашу экран");
            if let Err(e) = system::display_off() {
                self.log.write(&format!("экран не погашен: {e}"));
            }
        }
        match decision {
            Decision::Keep => {}
            Decision::Off(reason) => return self.turn_off(describe(reason), false),
            Decision::OffAndSleep(reason) => return self.turn_off(describe(reason), true),
        }
        if let Err(e) = self.ensure_watchdog() {
            return self.turn_off(&e, true);
        }
        if self.logged_at.is_none_or(|at| at.elapsed() >= LOG_EVERY) {
            self.log_readings();
        }
    }

    fn toggle(&mut self) {
        // Act on the icon the user saw, even if the check changes the state.
        let was_on = self.on;
        self.check();
        if was_on {
            if self.on {
                self.turn_off("вручную", false);
            }
        } else if !self.on {
            self.turn_on();
        }
    }

    fn turn_on(&mut self) {
        let blocker = match policy::decide(&self.input(self.now.lid_closed)) {
            Decision::Off(reason) | Decision::OffAndSleep(reason) => Some(reason),
            Decision::Keep if !self.now.complete() => Some(Reason::SensorsFailed),
            Decision::Keep => None,
        };
        let result = match blocker {
            Some(reason) => Err(describe(reason).to_owned()),
            None => self.ensure_watchdog().and_then(|()| system::set_flag(true)),
        };
        match result {
            Ok(()) => {
                self.on = true;
                self.lid_was_closed = self.now.lid_closed;
                self.note = None;
                self.log.write("включено");
                self.log_readings();
            }
            Err(e) => {
                let note = format!("Не включено: {e}");
                self.log.write(&note);
                self.note = Some(note);
                // The command may have worked even though it was not confirmed.
                if blocker.is_none() && system::flag() != Some(false) {
                    self.turn_off(&format!("включение не подтвердилось, {e}"), false);
                }
            }
        }
    }

    fn turn_off(&mut self, reason: &str, cutoff: bool) {
        self.log.write(&format!("выключаю: {reason}"));
        self.log_readings();
        self.pending = Some(Pending { reason: reason.to_owned(), cutoff });
        self.finish_turning_off();
    }

    fn finish_turning_off(&mut self) {
        let Some(pending) = &self.pending else { return };
        if let Err(e) = system::set_flag(false) {
            let note = Some(format!("Не выключено ({}): {e}", pending.reason));
            // Retried every two seconds: log only a new error.
            if self.note != note {
                self.log.write(&format!("флаг не снят: {e}"));
                self.note = note;
            }
            return;
        }
        self.on = false;
        self.note = Some(format!("Выключено: {}", pending.reason));
        // The lid may have moved while the flag was being cleared.
        let lid_closed = system::read().lid_closed;
        if policy::sleep_after_off(lid_closed, pending.cutoff, system::lid_sleeps()) {
            self.log.write("флаг снят, усыпляю");
            if let Err(e) = system::sleep_now() {
                self.log.write(&format!("сон не начался: {e}"));
                return;
            }
        } else {
            self.log.write("флаг снят");
        }
        self.pending = None;
    }

    /// Refuses to quit while the flag is known to be stuck: the cup would disappear
    /// and nothing would show that the Mac cannot sleep.
    fn may_quit(&mut self) -> bool {
        if system::flag() != Some(false) {
            self.turn_off("выход", false);
        }
        system::flag() != Some(true)
    }

    fn quit(&mut self) {
        self.log.write("выход");
        if system::flag() != Some(false) {
            match system::set_flag(false) {
                Ok(()) => self.log.write("флаг снят"),
                Err(e) => self.log.write(&format!("флаг не снят: {e}")),
            }
        }
    }

    /// One watchdog serves the whole run: a per-switch one could clear the flag late,
    /// after the mode was turned on again.
    fn ensure_watchdog(&mut self) -> Result<(), String> {
        if !self.watchdog.as_mut().is_some_and(Watchdog::alive) {
            self.watchdog = Some(Watchdog::start()?);
        }
        Ok(())
    }

    fn log_readings(&mut self) {
        let Readings { lid_closed, charge, plugged_in, heat, .. } = self.now;
        let yes_no = |v| match v {
            Some(true) => "да",
            Some(false) => "нет",
            None => "?",
        };
        let charge = charge.map_or("?".to_owned(), |c| c.to_string());
        let heat = match heat {
            NSProcessInfoThermalState::Nominal => "nominal",
            NSProcessInfoThermalState::Fair => "fair",
            NSProcessInfoThermalState::Serious => "serious",
            NSProcessInfoThermalState::Critical => "critical",
            _ => "?",
        };
        self.log.write(&format!(
            "заряд {charge}%, зарядка: {}, нагрев: {heat}, крышка закрыта: {}",
            yes_no(plugged_in),
            yes_no(lid_closed),
        ));
        self.logged_at = Some(Instant::now());
    }

    fn status(&self) -> &'static str {
        if self.on { "MacCofe включён: Mac не уснёт с закрытой крышкой" } else { "MacCofe выключен" }
    }
}

struct Ivars {
    item: Retained<NSStatusItem>,
    mode: RefCell<Mode>,
    shown: RefCell<Option<bool>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MacCofeDelegate"]
    #[ivars = Ivars]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _: &NSNotification) {
            self.ivars().mode.borrow_mut().quit();
        }
    }

    impl Delegate {
        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            self.ivars().mode.borrow_mut().check();
            self.show();
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _: &NSObject) {
            let may_quit = self.ivars().mode.borrow_mut().may_quit();
            self.show();
            if may_quit {
                NSApplication::sharedApplication(self.mtm()).terminate(None);
            }
        }

        #[unsafe(method(clicked:))]
        fn clicked(&self, _: &NSObject) {
            let menu_click = NSApplication::sharedApplication(self.mtm())
                .currentEvent()
                .is_some_and(|e| {
                    e.r#type() == NSEventType::RightMouseUp
                        || (e.r#type() == NSEventType::LeftMouseUp
                            && e.modifierFlags().contains(NSEventModifierFlags::Control))
                });
            if menu_click {
                self.open_menu();
            } else {
                self.ivars().mode.borrow_mut().toggle();
                self.show();
            }
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let this = Self::alloc(mtm).set_ivars(Ivars {
            item,
            mode: RefCell::new(Mode::start()),
            shown: RefCell::new(None),
        });
        // SAFETY: NSObject's init has this signature.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        if let Some(button) = this.ivars().item.button(mtm) {
            // SAFETY: `clicked:` takes one object; the delegate lives as long as the app.
            unsafe {
                button.setTarget(Some(&this));
                button.setAction(Some(sel!(clicked:)));
            }
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        }
        this.show();
        this
    }

    fn show(&self) {
        let mode = self.ivars().mode.borrow();
        if self.ivars().shown.replace(Some(mode.on)) == Some(mode.on) {
            return;
        }
        let Some(button) = self.ivars().item.button(self.mtm()) else { return };
        let status = NSString::from_str(mode.status());
        let symbol = if mode.on {
            ns_string!("cup.and.heat.waves.fill")
        } else {
            ns_string!("cup.and.saucer")
        };
        let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(symbol, Some(&status));
        let image = if mode.on {
            let orange = NSArray::from_retained_slice(&[NSColor::systemOrangeColor()]);
            let colors = NSImageSymbolConfiguration::configurationWithPaletteColors(&orange);
            image.and_then(|i| i.imageWithSymbolConfiguration(&colors))
        } else {
            image
        };
        if let Some(image) = &image {
            // Template images take the menu bar color.
            image.setTemplate(!mode.on);
        }
        button.setImage(image.as_deref());
        button.setToolTip(Some(&status));
        button.setAccessibilityLabel(Some(&status));
    }

    fn open_menu(&self) {
        let mtm = self.mtm();
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);
        let add = |text: &str| {
            let item = NSMenuItem::new(mtm);
            item.setTitle(&NSString::from_str(text));
            item.setEnabled(false);
            menu.addItem(&item);
            item
        };
        {
            let mode = self.ivars().mode.borrow();
            add(mode.status());
            let charge = mode.now.charge.map_or("неизвестен".to_owned(), |c| format!("{c}%"));
            let plugged = if mode.now.plugged_in == Some(true) { ", на зарядке" } else { "" };
            add(&format!("Заряд: {charge}{plugged}"));
            if let Some(note) = &mode.note {
                add(note);
            }
        }
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        let quit = add("Выход");
        quit.setEnabled(true);
        // SAFETY: `quit:` takes one object; the delegate lives as long as the app.
        unsafe {
            quit.setTarget(Some(self));
            quit.setAction(Some(sel!(quit:)));
        }

        // With a menu attached the click opens it instead of calling `clicked:`.
        // No borrow of `mode` may be held here: the timer keeps running.
        let item = &self.ivars().item;
        item.setMenu(Some(&menu));
        if let Some(button) = item.button(mtm) {
            // SAFETY: a plain synchronous click with no sender.
            unsafe { button.performClick(None) };
        }
        item.setMenu(None);
    }
}

fn main() {
    let mtm = MainThreadMarker::new().expect("main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);

    // Without this App Nap may slow the timer down once the display is off.
    let _activity = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
        ns_string!("Battery and heat checks"),
    );

    let delegate = Delegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));

    // SAFETY: `tick:` takes one NSTimer; the common modes keep it firing while the menu is open.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
            CHECK_SECONDS,
            &delegate,
            sel!(tick:),
            None,
            true,
        );
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
    app.run();
}
