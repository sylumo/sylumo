//! Shared example UI for every platform.

pub mod anim;
pub mod counter;
pub mod desktop_app;
pub mod dialog;
pub mod ex_basics;
pub mod ex_chrome;
pub mod ex_command_palette;
pub mod ex_controls;
pub mod ex_data_table;
pub mod ex_feedback;
pub mod ex_image;
pub mod ex_layout;
pub mod ex_menubar;
pub mod ex_pickers;
pub mod ex_router;
pub mod ex_split;
pub mod ex_tabs;
pub mod ex_text;
pub mod ex_textarea;
pub mod ex_toast;
pub mod ex_tree;
pub mod ex_window_chrome;
pub mod form;
pub mod gallery;
pub mod hello;
pub mod i18n_kitchen_sink;
pub mod immediate;
pub mod list_menu;
pub mod scroll;
pub mod settings;
pub mod table_demo;
pub mod util_gallery;

mod mobile;

/// Phone surface content shared by Android and iOS.
pub fn mobile_root() -> impl sylumo::widget::Widget {
    mobile::root()
}

sylumo::app!(mobile: mobile_root);
