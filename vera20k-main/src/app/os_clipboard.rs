//! The system clipboard, for VERA's random-map share codes.
//!
//! Desktop builds reach it through the `arboard` crate: the Win32 clipboard
//! on Windows, NSPasteboard on macOS and the X11 selection on Linux (Wayland
//! sessions through XWayland). The platform owner keeps one handle for as
//! long as the client runs, because an X11 selection is served by the program
//! that set it and ends with its handle. A clipboard that cannot be opened or
//! holds no text is a `false` or a `None`, which the dialog reports; nothing
//! here can stop the game. Other builds (the browser, Android) have no
//! clipboard.
//!
//! HarmonyOS writes through the system pasteboard. Reads there need the
//! restricted `READ_PASTEBOARD` permission, so the page owns them: it lays a
//! system PasteButton over the dialog's Paste row while the app publishes that
//! row (`app::paste_zone`), and the text it reads arrives in [`OsClipboard::text`].

/// The system clipboard (`PlatformState::clipboard`). Only the event-loop
/// thread, which holds the platform owner, copies and pastes.
#[derive(Default)]
pub struct OsClipboard {
    /// Opened on first use and kept, so a selection outlives the call.
    #[cfg(all(
        not(target_env = "ohos"),
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    ))]
    handle: Option<arboard::Clipboard>,
}

impl OsClipboard {
    /// Put `text` on the clipboard; false when the clipboard refused it.
    pub fn copy_text(&mut self, text: &str) -> bool {
        #[cfg(target_env = "ohos")]
        {
            winit::platform::ohos::set_clipboard_text(text)
        }
        #[cfg(all(
            not(target_env = "ohos"),
            any(target_os = "windows", target_os = "macos", target_os = "linux")
        ))]
        {
            self.with_handle(|clipboard| clipboard.set_text(text).ok())
                .is_some()
        }
        #[cfg(not(any(
            target_env = "ohos",
            target_os = "windows",
            target_os = "macos",
            target_os = "linux"
        )))]
        {
            let _ = text;
            false
        }
    }

    /// The clipboard's text, trimmed; `None` when it holds none.
    pub fn text(&mut self) -> Option<String> {
        #[cfg(target_env = "ohos")]
        let text = winit::platform::ohos::take_paste_text();
        #[cfg(all(
            not(target_env = "ohos"),
            any(target_os = "windows", target_os = "macos", target_os = "linux")
        ))]
        let text = self.with_handle(|clipboard| clipboard.get_text().ok());
        #[cfg(not(any(
            target_env = "ohos",
            target_os = "windows",
            target_os = "macos",
            target_os = "linux"
        )))]
        let text: Option<String> = None;
        text.map(|text| text.trim().to_string())
    }

    /// Run `act` on the clipboard, opening it first if need be.
    #[cfg(all(
        not(target_env = "ohos"),
        any(target_os = "windows", target_os = "macos", target_os = "linux")
    ))]
    fn with_handle<T>(
        &mut self,
        act: impl FnOnce(&mut arboard::Clipboard) -> Option<T>,
    ) -> Option<T> {
        if self.handle.is_none() {
            match arboard::Clipboard::new() {
                Ok(clipboard) => self.handle = Some(clipboard),
                Err(error) => {
                    log::warn!("The clipboard could not be opened: {error}");
                    return None;
                }
            }
        }
        act(self.handle.as_mut()?)
    }
}
