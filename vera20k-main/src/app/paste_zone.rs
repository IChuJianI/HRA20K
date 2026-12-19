//! The random-map Extras view's Paste row, published for the HarmonyOS page.
//!
//! The page lays a system PasteButton over this row and writes the clipboard
//! text it reads back to the engine; see `app::os_clipboard` and
//! `vendor/winit-ohos/src/platform/clipboard.rs`.

/// Publishes the random-map Extras view's Paste row while it is on screen, so
/// the page can cover it with a system PasteButton. No-op off HarmonyOS.
pub(crate) fn update_paste_zone(state: &crate::app::state::AppState) {
    #[cfg(target_env = "ohos")]
    {
        winit::platform::ohos::set_paste_zone(paste_zone(state));
    }
    #[cfg(not(target_env = "ohos"))]
    let _ = state;
}

/// The Paste row's rect in surface pixels, when the dialog shows its Extras
/// page and no other box covers it.
#[cfg(target_env = "ohos")]
fn paste_zone(state: &crate::app::state::AppState) -> Option<[f32; 4]> {
    use crate::app::shell_route::ShellRoute;

    let route = state.frontend.chrome.shell_route();
    if !matches!(route, ShellRoute::Skirmish | ShellRoute::NetworkSetup) {
        return None;
    }
    let shell = &state.frontend.skirmish_shell_state;
    let modal = shell.random_map_setup_modal()?;
    // 0.5.1 moved the share tools to the dialog's Share tab; its second row
    // (index 1) is the Paste action. Browsers or boxes over the modal hide it.
    if modal.tab != crate::ui::skirmish_shell::RandomMapTab::Share
        || shell.saved_seed_browser().is_some()
        || shell.setups_browser().is_some()
        || shell.validation_modal().is_some()
        || shell.game_options().is_some()
    {
        return None;
    }
    // A non-Map tab lays its rows in the advanced rows: Share row 1 is Paste.
    let layout = crate::app::frontend::shell_layout::random_map_setup_layout(
        &state.renderer,
        state.frontend.chrome.screen(),
        route,
        shell,
    );
    let rect = layout.advanced_control_rects[1];
    Some([rect.x as f32, rect.y as f32, rect.w as f32, rect.h as f32])
}
