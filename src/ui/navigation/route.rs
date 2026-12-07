/// Modular navigation routes for the Main Window sidebar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Route {
    Dashboard,
    MyDay,
    Tasks,
    DailyGoals,
    WeeklyGoals,
    MonthlyGoals,
    Studies,
    Projects,
    Progress,
    Settings,
    Category(String),
}

/// Metadata describing an entry in the modular sidebar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SidebarItem {
    pub route: Route,
    pub label: &'static str,
    pub short_badge: &'static str,
}

impl Route {
    /// Returns the human-readable title of the current route.
    #[must_use]
    pub fn title(&self) -> &str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::MyDay => "My Day",
            Self::Tasks => "Tasks",
            Self::DailyGoals => "Daily Goals",
            Self::WeeklyGoals => "Weekly Goals",
            Self::MonthlyGoals => "Monthly Goals",
            Self::Studies => "Studies",
            Self::Projects => "Projects",
            Self::Progress => "Progress",
            Self::Settings => "Settings",
            Self::Category(name) => name.as_str(),
        }
    }

    /// Maps a built-in route to its associated category id, when applicable.
    #[must_use]
    pub fn category_id(&self) -> Option<&str> {
        match self {
            Self::DailyGoals => Some("daily_tasks"),
            Self::WeeklyGoals => Some("weekly_goals"),
            Self::MonthlyGoals => Some("monthly_goals"),
            Self::Studies => Some("studies"),
            Self::Projects => Some("projects"),
            Self::Category(id) => Some(id.as_str()),
            Self::Dashboard | Self::MyDay | Self::Tasks | Self::Progress | Self::Settings => None,
        }
    }
}

/// Returns the default modular sidebar items in display order.
#[must_use]
pub fn default_sidebar_items() -> Vec<SidebarItem> {
    vec![
        SidebarItem {
            route: Route::Dashboard,
            label: "Dashboard",
            short_badge: "DB",
        },
        SidebarItem {
            route: Route::MyDay,
            label: "My Day",
            short_badge: "MD",
        },
        SidebarItem {
            route: Route::Tasks,
            label: "Tasks",
            short_badge: "TS",
        },
        SidebarItem {
            route: Route::DailyGoals,
            label: "Daily Goals",
            short_badge: "DG",
        },
        SidebarItem {
            route: Route::WeeklyGoals,
            label: "Weekly Goals",
            short_badge: "WG",
        },
        SidebarItem {
            route: Route::MonthlyGoals,
            label: "Monthly Goals",
            short_badge: "MG",
        },
        SidebarItem {
            route: Route::Studies,
            label: "Studies",
            short_badge: "ST",
        },
        SidebarItem {
            route: Route::Projects,
            label: "Projects",
            short_badge: "PJ",
        },
        SidebarItem {
            route: Route::Progress,
            label: "Progress",
            short_badge: "PR",
        },
        SidebarItem {
            route: Route::Settings,
            label: "Settings",
            short_badge: "CF",
        },
    ]
}
