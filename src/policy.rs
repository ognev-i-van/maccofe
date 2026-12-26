//! Decides when the mode must end. No system calls here.

pub const MIN_CHARGE: u8 = 10;
pub const MAX_FAILURES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reason {
    LidOpened,
    Overheated,
    LowBattery,
    SensorsFailed,
}

#[derive(Debug, PartialEq)]
pub enum Decision {
    Keep,
    Off(Reason),
    OffAndSleep(Reason),
}

/// `None` means the sensor could not be read.
#[derive(Clone, Copy, Debug)]
pub struct Input {
    /// Last known position before this check.
    pub lid_was_closed: Option<bool>,
    pub lid_closed: Option<bool>,
    pub charge: Option<u8>,
    pub plugged_in: Option<bool>,
    pub critical_heat: bool,
    /// Failed checks in a row, including this one.
    pub failures: u32,
}

pub fn decide(i: &Input) -> Decision {
    if i.lid_was_closed == Some(true) && i.lid_closed == Some(false) {
        return Decision::Off(Reason::LidOpened);
    }
    let reason = if i.critical_heat {
        Reason::Overheated
    } else if i.plugged_in == Some(false) && i.charge.is_some_and(|c| c < MIN_CHARGE) {
        Reason::LowBattery
    } else if i.failures >= MAX_FAILURES {
        Reason::SensorsFailed
    } else {
        return Decision::Keep;
    };
    // An unknown lid counts as closed: staying awake in a bag is the worse mistake.
    if i.lid_closed.unwrap_or(true) {
        Decision::OffAndSleep(reason)
    } else {
        Decision::Off(reason)
    }
}

/// Whether to request sleep once the flag is cleared. Clearing it does not put
/// a Mac with a closed lid to sleep by itself.
///
/// `lid_sleeps` is what the system would do with a closed lid. It is false at a desk
/// with an external display, where only a cutoff may force sleep.
pub fn sleep_after_off(lid_closed: Option<bool>, cutoff: bool, lid_sleeps: bool) -> bool {
    match lid_closed {
        Some(false) => false,
        Some(true) => cutoff || lid_sleeps,
        None => cutoff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Decision::*;
    use Reason::*;

    const CLOSED: Input = Input {
        lid_was_closed: Some(true),
        lid_closed: Some(true),
        charge: Some(50),
        plugged_in: Some(false),
        critical_heat: false,
        failures: 0,
    };
    const OPEN: Input = Input { lid_was_closed: Some(false), lid_closed: Some(false), ..CLOSED };

    #[test]
    fn lid() {
        assert_eq!(decide(&CLOSED), Keep);
        assert_eq!(decide(&OPEN), Keep);
        assert_eq!(decide(&Input { lid_was_closed: Some(false), ..CLOSED }), Keep);
        assert_eq!(decide(&Input { lid_was_closed: None, ..OPEN }), Keep);
        assert_eq!(decide(&Input { lid_was_closed: Some(true), ..OPEN }), Off(LidOpened));
    }

    #[test]
    fn opening_the_lid_never_sleeps() {
        let opened = Input { lid_was_closed: Some(true), ..OPEN };
        assert_eq!(decide(&Input { charge: Some(5), ..opened }), Off(LidOpened));
        assert_eq!(decide(&Input { critical_heat: true, ..opened }), Off(LidOpened));
    }

    #[test]
    fn battery() {
        assert_eq!(decide(&Input { charge: Some(10), ..CLOSED }), Keep);
        assert_eq!(decide(&Input { charge: Some(9), ..CLOSED }), OffAndSleep(LowBattery));
        assert_eq!(decide(&Input { charge: Some(9), ..OPEN }), Off(LowBattery));
        assert_eq!(decide(&Input { charge: Some(9), plugged_in: Some(true), ..CLOSED }), Keep);
    }

    #[test]
    fn heat() {
        assert_eq!(decide(&Input { critical_heat: true, ..CLOSED }), OffAndSleep(Overheated));
        assert_eq!(decide(&Input { critical_heat: true, ..OPEN }), Off(Overheated));
    }

    #[test]
    fn sleep_follows_the_lid_after_the_flag_is_cleared() {
        assert!(!sleep_after_off(Some(false), true, true));
        assert!(sleep_after_off(Some(true), true, false));
        assert!(sleep_after_off(Some(true), false, true));
        assert!(!sleep_after_off(Some(true), false, false));
        assert!(sleep_after_off(None, true, false));
        assert!(!sleep_after_off(None, false, true));
    }

    #[test]
    fn failed_reads() {
        let blind = Input { lid_closed: None, charge: None, plugged_in: None, ..CLOSED };
        assert_eq!(decide(&Input { failures: 4, ..blind }), Keep);
        assert_eq!(decide(&Input { failures: 5, ..blind }), OffAndSleep(SensorsFailed));
        assert_eq!(decide(&Input { failures: 5, charge: None, ..OPEN }), Off(SensorsFailed));
    }
}
