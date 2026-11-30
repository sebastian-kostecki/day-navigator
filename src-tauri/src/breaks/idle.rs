//! The only code that reads Windows input idle time and plays the system
//! chime. The engine reaches idle time through the `IdleSource` trait, so tests
//! use `FakeIdle` and never the real clock of the machine (like `autostart/
//! hkcu.rs` and its in-memory registry fake).

#[cfg(test)]
use std::sync::atomic::AtomicU64;
use std::sync::atomic::{AtomicBool, Ordering};

/// Time since the user's last keyboard or mouse input.
pub trait IdleSource: Send + Sync {
    /// Milliseconds since the last input, or `None` when it cannot be read
    /// (the caller treats that as no idle).
    fn idle_ms(&self) -> Option<u64>;
}

/// Idle time from `GetLastInputInfo` on Windows; always 0 elsewhere.
#[derive(Debug, Default)]
pub struct SystemIdle {
    /// A failed read is logged once, not every tick.
    failure_logged: AtomicBool,
}

impl IdleSource for SystemIdle {
    fn idle_ms(&self) -> Option<u64> {
        let idle = system_idle_ms();
        if idle.is_none() && !self.failure_logged.swap(true, Ordering::Relaxed) {
            log::warn!("breaks: input idle time unavailable, treated as 0");
        }
        idle
    }
}

#[cfg(windows)]
fn system_idle_ms() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: `info` is a valid, initialised `LASTINPUTINFO` with `cbSize` set,
    // as the call requires; `GetTickCount` takes no arguments.
    let (ok, now) = unsafe { (GetLastInputInfo(&mut info), GetTickCount()) };
    if ok == 0 {
        return None;
    }
    // Both tick counts wrap after about 49.7 days: subtract with wrapping.
    Some(u64::from(now.wrapping_sub(info.dwTime)))
}

#[cfg(not(windows))]
fn system_idle_ms() -> Option<u64> {
    Some(0)
}

/// Plays the default system sound (`MessageBeep(MB_OK)`). A no-op elsewhere.
pub fn chime() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
        use windows_sys::Win32::UI::WindowsAndMessaging::MB_OK;
        // SAFETY: plain call with a style constant; no pointers.
        if unsafe { MessageBeep(MB_OK) } == 0 {
            log::debug!("breaks: chime failed");
        }
    }
}

/// An idle source with a settable value, for tests.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct FakeIdle(AtomicU64);

#[cfg(test)]
impl FakeIdle {
    pub fn new(idle_ms: u64) -> Self {
        FakeIdle(AtomicU64::new(idle_ms))
    }

    pub fn set(&self, idle_ms: u64) {
        self.0.store(idle_ms, Ordering::Relaxed);
    }
}

#[cfg(test)]
impl IdleSource for FakeIdle {
    fn idle_ms(&self) -> Option<u64> {
        Some(self.0.load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fake_returns_what_was_set() {
        let idle = FakeIdle::new(5);
        assert_eq!(idle.idle_ms(), Some(5));
        idle.set(120_000);
        assert_eq!(idle.idle_ms(), Some(120_000));
    }
}
