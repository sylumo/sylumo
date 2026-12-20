//! Shared UI for the {{name}} application.

mod screens;
mod shell;
mod state;

/// Desktop window content.
pub fn desktop_root() -> impl sylumo::widget::Widget {
    shell::desktop(state::AppState::shared())
}

/// Phone surface content.
pub fn mobile_root() -> impl sylumo::widget::Widget {
    shell::mobile(state::AppState::shared())
}

sylumo::app!(desktop_root, mobile_root);
