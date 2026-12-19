//! The port's own marks on the main menu.
//!
//! HRA20K draws its name and app version over what the port is on the right
//! panel's red ornament between the warning monitor and the first button.
//! Keep [`MENU_LINE`] in step with `AppScope/app.json5`'s `versionName` when
//! the app version changes.

/// The main menu's first line: the port's name and app version.
pub const MENU_LINE: &str = "HRA20K 1.5";

/// The main menu's second line, under [`MENU_LINE`].
pub const MENU_TAGLINE: &str = "VERA20K 鸿蒙移植版";
