//! Sensors, the sleep flag, the watchdog and the log.

use std::ffi::{CStr, c_char, c_void};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{
    NSDate, NSDateFormatter, NSLocale, NSNumber, NSProcessInfo, NSProcessInfoThermalState,
    NSString, ns_string,
};

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    /// Consumes `matching`.
    fn IOServiceGetMatchingService(main_port: u32, matching: *mut c_void) -> u32;
    fn IORegistryEntryCreateCFProperty(
        entry: u32,
        key: *const NSString,
        allocator: *const c_void,
        options: u32,
    ) -> *mut AnyObject;
    fn IOObjectRelease(object: u32) -> i32;
}

/// Reads a number or boolean from the IOKit registry.
fn registry(class: &CStr, key: &NSString) -> Option<i64> {
    // SAFETY: NSString is toll-free bridged to CFString. The property is returned
    // with +1 retain count, which `Retained::from_raw` takes over.
    let value = unsafe {
        let service = IOServiceGetMatchingService(0, IOServiceMatching(class.as_ptr()));
        if service == 0 {
            return None;
        }
        let value = IORegistryEntryCreateCFProperty(service, key, std::ptr::null(), 0);
        IOObjectRelease(service);
        Retained::from_raw(value)?
    };
    // CFBoolean and CFNumber are both NSNumber on the Objective-C side.
    Some(value.downcast::<NSNumber>().ok()?.as_i64())
}

#[derive(Clone, Copy, Debug)]
pub struct Readings {
    pub lid_closed: Option<bool>,
    pub flag: Option<bool>,
    pub charge: Option<u8>,
    pub plugged_in: Option<bool>,
    pub heat: NSProcessInfoThermalState,
}

impl Readings {
    pub fn complete(&self) -> bool {
        self.lid_closed.is_some()
            && self.flag.is_some()
            && self.charge.is_some()
            && self.plugged_in.is_some()
    }
}

pub fn read() -> Readings {
    let battery = |key| registry(c"AppleSmartBattery", key);
    Readings {
        lid_closed: registry(c"IOPMrootDomain", ns_string!("AppleClamshellState")).map(|v| v != 0),
        flag: flag(),
        charge: battery(ns_string!("CurrentCapacity"))
            .and_then(|v| u8::try_from(v).ok())
            .filter(|v| *v <= 100),
        plugged_in: battery(ns_string!("ExternalConnected")).map(|v| v != 0),
        heat: NSProcessInfo::processInfo().thermalState(),
    }
}

/// `Some(true)` when the system will not sleep. The property may be missing until the flag
/// is set for the first time, which means "off" as long as its neighbours can be read.
pub fn flag() -> Option<bool> {
    let root = |key| registry(c"IOPMrootDomain", key).map(|v| v != 0);
    root(ns_string!("SleepDisabled"))
        .or_else(|| root(ns_string!("AppleClamshellState")).map(|_| false))
}

/// What the system does by itself when the lid is closed and the flag is off.
/// On battery it always sleeps. The system property may lag after undocking, so it
/// decides only on external power.
pub fn lid_sleeps() -> bool {
    registry(c"AppleSmartBattery", ns_string!("ExternalConnected")) == Some(0)
        || registry(c"IOPMrootDomain", ns_string!("AppleClamshellCausesSleep")).is_none_or(|v| v != 0)
}

/// What a finished command printed to stderr, or its exit status.
pub fn failure(child: &mut Child, status: ExitStatus) -> String {
    let mut text = String::new();
    if let Some(mut stderr) = child.stderr.take() {
        let _ = stderr.read_to_string(&mut text);
    }
    let text = text.trim();
    if text.is_empty() { status.to_string() } else { text.to_owned() }
}

/// Runs a command, but never blocks the battery and heat checks for long.
pub fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(failure(&mut child, status)),
            Ok(None) if Instant::now() < deadline => sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                return Err(format!("{program}: нет ответа"));
            }
            Err(e) => return Err(format!("{program}: {e}")),
        }
    }
}

/// Switches the flag and waits until the system reports the new value.
pub fn set_flag(on: bool) -> Result<(), String> {
    if flag() == Some(on) {
        return Ok(());
    }
    let switch = |value| {
        run("/usr/bin/sudo", &["-n", "/usr/bin/pmset", "-a", "disablesleep", value]).map_err(|e| {
            if e.contains("password is required") { "нет разрешения".to_owned() } else { e }
        })
    };
    switch(if on { "1" } else { "0" })?;
    let deadline = Instant::now() + Duration::from_secs(2);
    while flag() != Some(on) {
        if Instant::now() > deadline {
            // Unreadable, but the command worked: an error here would block the sleep
            // that must follow. If the flag is still set, `sleepnow` fails and is retried.
            if !on && flag().is_none() {
                return Ok(());
            }
            if on {
                // Not confirmed is not the same as not set.
                switch("0")?;
            }
            return Err("система не приняла флаг сна".to_owned());
        }
        sleep(Duration::from_millis(20));
    }
    Ok(())
}

pub fn display_off() -> Result<(), String> {
    run("/usr/bin/pmset", &["displaysleepnow"])
}

pub fn sleep_now() -> Result<(), String> {
    run("/usr/bin/pmset", &["sleepnow"])
}

/// Clears the flag when this process dies, even after `kill -9`: the kernel closes
/// our end of the pipe and `cat` returns. Then it sends a Mac with a closed lid to sleep,
/// because nothing watches the battery and heat any more. The flag is cleared twice in case
/// the app died while its own command to set it was still running.
pub struct Watchdog(Child);

impl Watchdog {
    pub fn start() -> Result<Self, String> {
        Self::with_cleanup(
            r#"/usr/bin/sudo -n /usr/bin/pmset -a disablesleep 0
            sleep 1
            /usr/bin/sudo -n /usr/bin/pmset -a disablesleep 0
            state="$(/usr/sbin/ioreg -r -c IOPMrootDomain -d 1) $(/usr/bin/pmset -g batt)"
            case $state in *'"AppleClamshellState" = Yes'*) ;; *) exit ;; esac
            case $state in *'"AppleClamshellCausesSleep" = Yes'* | *"'Battery Power'"*) exec /usr/bin/pmset sleepnow ;; esac"#,
        )
    }

    fn with_cleanup(cleanup: &str) -> Result<Self, String> {
        Command::new("/bin/sh")
            .arg("-c")
            .arg(format!(r#"trap "" HUP INT TERM; cat >/dev/null; {cleanup}"#))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Its own group, so signals sent to the app's group do not reach it.
            .process_group(0)
            .spawn()
            .map(Self)
            .map_err(|e| format!("сторож: {e}"))
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.0.try_wait(), Ok(None))
    }
}

pub struct Log {
    file: Option<File>,
    clock: Retained<NSDateFormatter>,
}

impl Log {
    pub fn open() -> Self {
        let clock = NSDateFormatter::new();
        clock.setLocale(Some(&NSLocale::localeWithLocaleIdentifier(ns_string!("en_US_POSIX"))));
        clock.setDateFormat(Some(ns_string!("yyyy-MM-dd HH:mm:ss Z")));
        let file = std::env::home_dir().and_then(|home| {
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(home.join("Library/Logs/MacCofe.log"))
                .ok()
        });
        Self { file, clock }
    }

    pub fn write(&mut self, text: &str) {
        let now = self.clock.stringFromDate(&NSDate::now());
        if let Some(file) = &mut self.file {
            let _ = writeln!(file, "{now} {text}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watchdog_ignores_signals_and_cleans_up_after_the_app() {
        let mark = std::env::temp_dir().join(format!("maccofe-test-{}", std::process::id()));
        let mut dog = Watchdog::with_cleanup(&format!("/usr/bin/touch '{}'", mark.display())).unwrap();
        sleep(Duration::from_millis(300));
        run("/bin/kill", &["-TERM", &dog.0.id().to_string()]).unwrap();
        sleep(Duration::from_millis(100));
        assert!(dog.alive());
        assert!(!mark.exists());

        drop(dog.0.stdin.take());
        assert!(dog.0.wait().unwrap().success());
        assert!(mark.exists());
        std::fs::remove_file(mark).unwrap();
    }

    #[test]
    fn failed_command_reports_its_error() {
        assert!(run("/bin/ls", &["/no-such-path"]).unwrap_err().contains("No such file"));
        assert!(run("/no-such-program", &[]).is_err());
    }

    /// Needs a MacBook: `cargo test -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn sensors_are_readable() {
        let readings = read();
        println!("{readings:?}");
        assert!(readings.complete());
    }
}
