//! Keeping the screen on while cook mode is open, and the sound a timer
//! makes when it ends.

/// While this is kept, the screen doesn't dim or lock for being left
/// alone. Dropping it lets the screen sleep again.
pub struct Awake {
    #[cfg(target_os = "linux")]
    stop: Option<std::sync::mpsc::Sender<()>>,
}

impl Awake {
    #[cfg(windows)]
    pub fn new() -> Awake {
        use windows_sys::Win32::System::Power::{
            SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED,
        };
        // SAFETY: a plain Windows call with flags; it holds until changed
        // again from this (the window's) thread.
        unsafe {
            SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)
        };
        Awake {}
    }

    /// Asks the desktop, through its portal, not to treat the computer as
    /// idle. A desktop without one simply doesn't hear the request.
    #[cfg(target_os = "linux")]
    pub fn new() -> Awake {
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            pollster::block_on(async move {
                use ashpd::desktop::inhibit::{InhibitFlags, InhibitProxy};
                let Ok(proxy) = InhibitProxy::new().await else {
                    return;
                };
                let Ok(request) = proxy
                    .inhibit(None, InhibitFlags::Idle.into(), "Cook mode is open")
                    .await
                else {
                    return;
                };
                // Held until cook mode closes, or Cookbook does.
                let _ = rx.recv();
                let _ = request.close().await;
            });
        });
        Awake { stop: Some(tx) }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub fn new() -> Awake {
        Awake {}
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
            // SAFETY: as above; this clears the request.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
        #[cfg(target_os = "linux")]
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }
}

/// A short sound, as when something's finished. Nothing if the computer
/// has no way to make one.
pub fn chime() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
        use windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONASTERISK;
        // SAFETY: plays the system's sound; nothing is passed in.
        unsafe { MessageBeep(MB_ICONASTERISK) };
    }
    #[cfg(target_os = "linux")]
    std::thread::spawn(|| {
        use std::process::{Command, Stdio};
        let quiet = |c: &mut Command| {
            c.stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        let _ = quiet(Command::new("canberra-gtk-play").args(["-i", "complete"]))
            || quiet(
                Command::new("paplay").arg("/usr/share/sounds/freedesktop/stereo/complete.oga"),
            )
            || quiet(
                Command::new("pw-play").arg("/usr/share/sounds/freedesktop/stereo/complete.oga"),
            );
    });
}
