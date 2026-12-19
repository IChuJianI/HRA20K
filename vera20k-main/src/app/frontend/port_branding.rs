//! The port's own marks on the main menu.
//!
//! The main menu's bottom-right version line names HRA20K and its app
//! version over what the port is, in place of upstream's single
//! `VERA20K <engine version>` line. Keep [`MENU_LINE`] in step with
//! `AppScope/app.json5`'s `versionName` when the app version changes.

/// The main menu's first line: the port's name and app version.
pub const MENU_LINE: &str = "HRA20K 1.5";

/// The main menu's second line, under [`MENU_LINE`].
pub const MENU_TAGLINE: &str = "VERA20K 鸿蒙移植版";
