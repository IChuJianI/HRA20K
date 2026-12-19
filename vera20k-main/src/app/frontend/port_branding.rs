//! The port's own mark on the main menu.
//!
//! HRA20K draws its name and app version on the right panel's red ornament
//! between the warning monitor and the first button. Keep [`MENU_LINE`] in
//! step with `AppScope/app.json5`'s `versionName` when the app version
//! changes.

/// The main menu's stamp: the port's name and app version.
pub const MENU_LINE: &str = "HRA20K 1.5";
