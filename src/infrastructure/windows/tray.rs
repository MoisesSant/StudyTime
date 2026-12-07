use tray_icon::Icon;
use tray_icon::MouseButton;
use tray_icon::MouseButtonState;
use tray_icon::TrayIcon;
use tray_icon::TrayIconBuilder;
use tray_icon::TrayIconEvent;
use tray_icon::menu::Menu;
use tray_icon::menu::MenuEvent;
use tray_icon::menu::MenuId;
use tray_icon::menu::MenuItem;
use tray_icon::menu::PredefinedMenuItem;

/// Actions triggered by the Windows System Tray icon or context menu.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayAction {
    ShowMainWindow,
    ToggleMiniWindow,
    ToggleMuteNotifications,
    Quit,
}

/// Holds the active Windows system tray icon and menu item handles.
pub struct TrayController {
    _tray_icon: TrayIcon,
    show_main_id: MenuId,
    toggle_mini_id: MenuId,
    mute_id: MenuId,
    quit_id: MenuId,
}

impl TrayController {
    /// Initializes the system tray icon on the main UI thread.
    pub fn initialize() -> Result<Self, String> {
        let menu = Menu::new();
        let show_main = MenuItem::new("Abrir Study Time", true, None);
        let toggle_mini = MenuItem::new("Alternar Mini Janela", true, None);
        let mute_item = MenuItem::new("Alternar Notificações", true, None);
        let quit_item = MenuItem::new("Sair", true, None);

        let show_main_id = show_main.id().clone();
        let toggle_mini_id = toggle_mini.id().clone();
        let mute_id = mute_item.id().clone();
        let quit_id = quit_item.id().clone();

        menu.append(&show_main).map_err(|err| err.to_string())?;
        menu.append(&toggle_mini).map_err(|err| err.to_string())?;
        menu.append(&mute_item).map_err(|err| err.to_string())?;
        menu.append(&PredefinedMenuItem::separator())
            .map_err(|err| err.to_string())?;
        menu.append(&quit_item).map_err(|err| err.to_string())?;

        let icon = Icon::from_resource(1, Some((32, 32))).map_err(|err| err.to_string())?;
        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Study Time")
            .with_icon(icon)
            .build()
            .map_err(|err| err.to_string())?;

        Ok(Self {
            _tray_icon: tray_icon,
            show_main_id,
            toggle_mini_id,
            mute_id,
            quit_id,
        })
    }

    /// Polls pending tray click and menu events without blocking.
    #[must_use]
    pub fn poll_actions(&self) -> Vec<TrayAction> {
        let mut actions = Vec::new();

        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == self.show_main_id {
                actions.push(TrayAction::ShowMainWindow);
            } else if event.id == self.toggle_mini_id {
                actions.push(TrayAction::ToggleMiniWindow);
            } else if event.id == self.mute_id {
                actions.push(TrayAction::ToggleMuteNotifications);
            } else if event.id == self.quit_id {
                actions.push(TrayAction::Quit);
            }
        }

        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                actions.push(TrayAction::ShowMainWindow);
            }
        }

        actions
    }
}
