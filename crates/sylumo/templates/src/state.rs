//! Application state shared by shells and screens.

use std::cell::RefCell;
use std::rc::Rc;

/// Named page in the application router.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Route {
    #[default]
    Home,
    Settings,
}

impl Route {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Settings => "settings",
        }
    }

    pub fn from_index(index: usize) -> Self {
        if index == 1 {
            Self::Settings
        } else {
            Self::Home
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Home => 0,
            Self::Settings => 1,
        }
    }
}

/// Mutable UI state. Callbacks hold a clone of [`Shared`].
#[derive(Default)]
pub struct AppState {
    pub route: Route,
    pending: Option<Route>,
}

/// Shared handle used by widget callbacks.
pub type Shared = Rc<RefCell<AppState>>;

impl AppState {
    pub fn shared() -> Shared {
        Rc::new(RefCell::new(Self::default()))
    }

    pub fn request(&mut self, route: Route) {
        self.pending = Some(route);
    }

    pub fn take_route(&mut self) -> Option<Route> {
        let route = self.pending.take()?;
        self.route = route;
        Some(route)
    }
}
