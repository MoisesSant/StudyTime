mod app;
mod domain;
mod infrastructure;
mod ui;

use std::time::Duration;

use gpui::App;
use gpui::AppContext as _;
use gpui::Bounds;
use gpui::Entity;
use gpui::KeyBinding;
use gpui::QuitMode;
use gpui::TitlebarOptions;
use gpui::WindowBounds;
use gpui::WindowKind;
use gpui::WindowOptions;
use gpui::px;
use gpui::size;

use crate::app::actions::QuitApp;
use crate::app::actions::RefreshObsidian;
use crate::app::actions::ShowMainWindow;
use crate::app::actions::ToggleMiniWindow;
use crate::app::actions::ToggleSidebar;
use crate::app::state::StudyTimeState;
use crate::domain::settings::CloseAction;
use crate::domain::settings::TopmostPreference;
use crate::infrastructure::windows::startup::set_start_with_windows;
use crate::infrastructure::windows::tray::TrayAction;
use crate::infrastructure::windows::tray::TrayController;
use crate::infrastructure::windows::window_control::SingleInstanceOutcome;
use crate::infrastructure::windows::window_control::acquire_single_instance_or_signal_existing;
use crate::infrastructure::windows::window_control::show_and_focus_native_window;
use crate::ui::views::main_window::MainWindowView;
use crate::ui::views::mini_window::MiniWindowView;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let instance_guard = match acquire_single_instance_or_signal_existing() {
        SingleInstanceOutcome::Primary(guard) => guard,
        SingleInstanceOutcome::SecondarySignaled => {
            tracing::info!("Instância existente detectada; janela principal reativada.");
            return;
        }
    };

    gpui_platform::application().run(|cx: &mut App| {
        // Keep the app and tray icon alive even if all windows are closed unless quitting explicitly.
        cx.set_quit_mode(QuitMode::Explicit);

        let initial_state = match StudyTimeState::initialize() {
            Ok(st) => st,
            Err(err) => {
                tracing::error!("Falha ao inicializar Study Time: {err}");
                cx.quit();
                return;
            }
        };

        let start_minimized = initial_state.settings.application.start_minimized;
        let start_with_win = initial_state.settings.application.start_with_windows;
        if start_with_win {
            let _ = set_start_with_windows(true);
        }

        let state_entity = cx.new(|_| initial_state);
        let tray = match TrayController::initialize() {
            Ok(controller) => Some(controller),
            Err(err) => {
                tracing::warn!("System tray indisponível: {err}");
                None
            }
        };

        register_global_actions(state_entity.clone(), cx);

        cx.on_window_closed({
            let state = state_entity.clone();
            move |cx, _| {
                let close_action = state.read(cx).settings.application.close_action;
                if cx.windows().is_empty() && close_action == CloseAction::QuitApplication {
                    cx.quit();
                }
            }
        })
        .detach();

        open_main_window(state_entity.clone(), !start_minimized, cx);

        if !start_minimized {
            cx.activate(true);
        }

        // Background 250ms tick for tray polling, single-instance wakeups, and 1-second timer/watcher refresh.
        let tick_state = state_entity.clone();
        cx.spawn(async move |cx| {
            let _keep_guard = instance_guard;
            let mut quarter_ticks = 0u8;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;

                let mut should_quit = false;
                cx.update(|cx| {
                    if _keep_guard.poll_wake_requested() {
                        show_or_open_main_window(tick_state.clone(), cx);
                    }

                    if let Some(tray_ctrl) = &tray {
                        for action in tray_ctrl.poll_actions() {
                            match action {
                                TrayAction::ShowMainWindow => {
                                    show_or_open_main_window(tick_state.clone(), cx);
                                }
                                TrayAction::ToggleMiniWindow => {
                                    toggle_mini_window(tick_state.clone(), cx);
                                }
                                TrayAction::ToggleMuteNotifications => {
                                    tick_state.update(cx, |st, cx| {
                                        st.update_settings(|cfg| {
                                            cfg.notifications.enabled = !cfg.notifications.enabled;
                                        });
                                        st.status_message =
                                            Some(if st.settings.notifications.enabled {
                                                "Notificações reativadas.".to_owned()
                                            } else {
                                                "Notificações silenciadas.".to_owned()
                                            });
                                        cx.notify();
                                    });
                                }
                                TrayAction::Quit => {
                                    should_quit = true;
                                }
                            }
                        }
                    }

                    if should_quit {
                        cx.quit();
                        return;
                    }

                    quarter_ticks = quarter_ticks.wrapping_add(1);
                    if quarter_ticks.is_multiple_of(4) {
                        tick_state.update(cx, |st, cx| {
                            let _ = st.tick_background();
                            // Notify so live countdowns (Faltam HH:MM:SS / Atrasada há) tick every second.
                            cx.notify();
                        });
                    }
                });

                if should_quit {
                    break;
                }
            }
        })
        .detach();
    });
}

fn register_global_actions(state: Entity<StudyTimeState>, cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-m", ToggleMiniWindow, None),
        KeyBinding::new("ctrl-b", ToggleSidebar, None),
        KeyBinding::new("f5", RefreshObsidian, None),
        KeyBinding::new("ctrl-q", QuitApp, None),
    ]);

    cx.on_action(|_: &QuitApp, cx| cx.quit());
    let mini_state = state.clone();
    cx.on_action(move |_: &ToggleMiniWindow, cx| {
        toggle_mini_window(mini_state.clone(), cx);
    });
    let main_state = state.clone();
    cx.on_action(move |_: &ShowMainWindow, cx| {
        show_or_open_main_window(main_state.clone(), cx);
    });
    let sidebar_state = state.clone();
    cx.on_action(move |_: &ToggleSidebar, cx| {
        sidebar_state.update(cx, |st, cx| {
            st.update_settings(|cfg| {
                cfg.appearance.sidebar_collapsed = !cfg.appearance.sidebar_collapsed;
            });
            cx.notify();
        });
    });
    cx.on_action(move |_: &RefreshObsidian, cx| {
        state.update(cx, |st, cx| {
            st.full_rescan();
            cx.notify();
        });
    });
}

pub fn open_main_window(state: Entity<StudyTimeState>, visible_immediately: bool, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(1160.0), px(760.0)), cx);
    let view_state = state.clone();

    let result = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Study Time".into()),
                ..Default::default()
            }),
            show: visible_immediately,
            window_min_size: Some(size(px(820.0), px(540.0))),
            ..Default::default()
        },
        move |window, cx| cx.new(|cx| MainWindowView::new(view_state.clone(), window, cx)),
    );

    if let Ok(handle) = result {
        state.update(cx, |st, _| {
            st.main_window = Some(handle.into());
            st.main_window_visible = visible_immediately;
        });
    }
}

pub fn show_or_open_main_window(state: Entity<StudyTimeState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.update(|cx| {
            let existing = state.read(cx).main_window;
            if let Some(handle) = existing {
                let updated = handle.update(cx, |_, window, cx| {
                    window.activate_window();
                    show_and_focus_native_window(window, cx);
                    cx.activate(true);
                });
                if updated.is_ok() {
                    state.update(cx, |st, cx| {
                        st.main_window_visible = true;
                        cx.notify();
                    });
                    return;
                }
            }
            open_main_window(state, true, cx);
            cx.activate(true);
        });
    })
    .detach();
}

pub fn open_mini_window(state: Entity<StudyTimeState>, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(370.0), px(540.0)), cx);
    let topmost = state.read(cx).settings.appearance.mini_window_topmost;
    let kind = match topmost {
        TopmostPreference::AlwaysOnTop => WindowKind::PopUp,
        TopmostPreference::Standard => WindowKind::Normal,
    };
    let view_state = state.clone();

    let result = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Study Time • Mini".into()),
                ..Default::default()
            }),
            kind,
            window_min_size: Some(size(px(300.0), px(340.0))),
            ..Default::default()
        },
        move |window, cx| cx.new(|cx| MiniWindowView::new(view_state.clone(), window, cx)),
    );

    if let Ok(handle) = result {
        state.update(cx, |st, cx| {
            st.mini_window = Some(handle.into());
            st.mini_window_visible = true;
            cx.notify();
        });
    }
}

pub fn toggle_mini_window(state: Entity<StudyTimeState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        cx.update(|cx| {
            let existing = state.read(cx).mini_window;
            if let Some(handle) = existing {
                let _ = handle.update(cx, |_, window, cx| {
                    window.remove_window();
                    state.update(cx, |st, cx| {
                        st.mini_window = None;
                        st.mini_window_visible = false;
                        cx.notify();
                    });
                });
            } else {
                open_mini_window(state, cx);
            }
        });
    })
    .detach();
}
