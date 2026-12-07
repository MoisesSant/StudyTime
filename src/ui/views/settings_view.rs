use gpui::Div;
use gpui::Entity;
use gpui::ParentElement as _;
use gpui::Styled as _;
use gpui::div;
use gpui::px;

use crate::app::state::SourcePickMode;
use crate::app::state::StudyTimeState;
use crate::app::state::prompt_add_sources;
use crate::domain::category::MonitoringState;
use crate::domain::category::RecursiveMode;
use crate::domain::category::SyncHealth;
use crate::domain::settings::AccentPreset;
use crate::domain::settings::CloseAction;
use crate::domain::settings::ThemeMode;
use crate::domain::settings::TopmostPreference;
use crate::domain::task::CompletionRule;
use crate::domain::task::TaskSortOrder;
use crate::infrastructure::filesystem::watcher::is_markdown_path;
use crate::ui::components::badge::category_badge;
use crate::ui::components::badge::pill_badge;
use crate::ui::components::button::ButtonTone;
use crate::ui::components::button::action_button;
use crate::ui::components::text_input::SimpleTextInput;
use crate::ui::themes::theme::ThemePalette;

/// Renders the categorized Settings view including Appearance, Notifications,
/// Task Behavior, Application, and Obsidian Integration.
#[must_use]
pub fn render_settings_view(
    state: &StudyTimeState,
    state_entity: Entity<StudyTimeState>,
    category_input: &Entity<SimpleTextInput>,
    dir_label_input: &Entity<SimpleTextInput>,
    overdue_repeat_input: &Entity<SimpleTextInput>,
    palette: &ThemePalette,
) -> Div {
    let mut root = div().flex().flex_col().gap(px(16.0)).w_full();

    // 1. Aparência
    let theme_entity = state_entity.clone();
    let font_minus_entity = state_entity.clone();
    let font_plus_entity = state_entity.clone();
    let sidebar_entity = state_entity.clone();
    let topmost_entity = state_entity.clone();
    let compact_entity = state_entity.clone();

    let mut accent_row = div().flex().flex_wrap().items_center().gap(px(6.0));
    for preset in AccentPreset::all() {
        let preset_val = *preset;
        let preset_entity = state_entity.clone();
        let active = state.settings.appearance.accent == preset_val;
        accent_row = accent_row.child(action_button(
            format!("accent-{}", preset_val.label()),
            accent_label_pt(preset_val),
            if active {
                ButtonTone::Primary
            } else {
                ButtonTone::Secondary
            },
            palette,
            move |_, cx| {
                preset_entity.update(cx, |st, cx| {
                    st.update_settings(|cfg| cfg.appearance.accent = preset_val);
                    cx.notify();
                });
            },
        ));
    }

    let appearance_card = settings_section("Aparência", palette)
        .child(setting_row(
            "Tema da interface",
            "Alterna entre o visual escuro (padrão) e o visual claro",
            div().flex().gap(px(6.0)).child(action_button(
                "theme-toggle",
                match state.settings.appearance.theme {
                    ThemeMode::DarkGray => "Escuro",
                    ThemeMode::Light => "Claro",
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    theme_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.appearance.theme = match cfg.appearance.theme {
                                ThemeMode::DarkGray => ThemeMode::Light,
                                ThemeMode::Light => ThemeMode::DarkGray,
                            };
                        });
                        cx.notify();
                    });
                },
            )),
            palette,
        ))
        .child(setting_row(
            "Cor de destaque",
            "Define a cor principal dos botões ativos e indicadores",
            accent_row,
            palette,
        ))
        .child(setting_row(
            "Tamanho do texto",
            format!(
                "Ajusta o tamanho da fonte na interface (atual: {:.0} px)",
                state.settings.appearance.base_font_size
            ),
            div()
                .flex()
                .gap(px(6.0))
                .child(action_button(
                    "font-dec",
                    "A-",
                    ButtonTone::Secondary,
                    palette,
                    move |_, cx| {
                        font_minus_entity.update(cx, |st, cx| {
                            st.update_settings(|cfg| {
                                cfg.appearance.base_font_size =
                                    (cfg.appearance.base_font_size - 1.0).max(12.0);
                            });
                            cx.notify();
                        });
                    },
                ))
                .child(action_button(
                    "font-inc",
                    "A+",
                    ButtonTone::Secondary,
                    palette,
                    move |_, cx| {
                        font_plus_entity.update(cx, |st, cx| {
                            st.update_settings(|cfg| {
                                cfg.appearance.base_font_size =
                                    (cfg.appearance.base_font_size + 1.0).min(18.0);
                            });
                            cx.notify();
                        });
                    },
                )),
            palette,
        ))
        .child(setting_row(
            "Barra lateral",
            "Escolhe entre exibir o menu lateral completo ou apenas os ícones",
            action_button(
                "set-sidebar-collapsed",
                if state.settings.appearance.sidebar_collapsed {
                    "Compacta"
                } else {
                    "Completa"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    sidebar_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.appearance.sidebar_collapsed = !cfg.appearance.sidebar_collapsed;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Mini Janela sempre visível",
            "Mantém a Mini Janela na frente de outros programas abertos",
            action_button(
                "set-mini-topmost",
                match state.settings.appearance.mini_window_topmost {
                    TopmostPreference::AlwaysOnTop => "Ativado",
                    TopmostPreference::Standard => "Desativado",
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    topmost_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.appearance.mini_window_topmost =
                                match cfg.appearance.mini_window_topmost {
                                    TopmostPreference::AlwaysOnTop => TopmostPreference::Standard,
                                    TopmostPreference::Standard => TopmostPreference::AlwaysOnTop,
                                };
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Espaçamento da Mini Janela",
            "Reduz o espaço entre tarefas para mostrar mais itens na Mini Janela",
            action_button(
                "set-mini-compact",
                if state.settings.appearance.mini_window_compact {
                    "Compacto"
                } else {
                    "Confortável"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    compact_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.appearance.mini_window_compact =
                                !cfg.appearance.mini_window_compact;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ));
    root = root.child(appearance_card);

    // 2. Notificações e Lembretes
    let notif_toggle_entity = state_entity.clone();
    let lead_entity = state_entity.clone();
    let due_entity = state_entity.clone();
    let overdue_entity = state_entity.clone();
    let apply_repeat_entity = state_entity.clone();
    let apply_repeat_input = overdue_repeat_input.clone();

    let overdue_enabled = state.settings.notifications.overdue_alerts_enabled;
    let overdue_minutes = state.settings.notifications.overdue_repeat_minutes;
    let overdue_summary = format_interval_pt(overdue_minutes);

    let mut overdue_panel = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface_elevated)
        .border_1()
        .border_color(if overdue_enabled {
            palette.accent.opacity(0.45)
        } else {
            palette.border_subtle
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(palette.font_base))
                                        .text_color(palette.text_primary)
                                        .child("Relembrar tarefas atrasadas"),
                                )
                                .child(pill_badge(
                                    if overdue_enabled {
                                        format!("A cada {overdue_summary}")
                                    } else {
                                        "Desativado".to_owned()
                                    },
                                    if overdue_enabled {
                                        palette.accent
                                    } else {
                                        palette.text_muted
                                    },
                                    palette.bg_surface,
                                    palette,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(palette.font_sm - 1.0))
                                .text_color(palette.text_muted)
                                .child(
                                    "Envia novos avisos se a tarefa passar do horário, até você marcá-la como concluída ou cancelada.",
                                ),
                        ),
                )
                .child(action_button(
                    "set-overdue-notif",
                    if overdue_enabled {
                        "Ativado"
                    } else {
                        "Desativado"
                    },
                    if overdue_enabled {
                        ButtonTone::Primary
                    } else {
                        ButtonTone::Secondary
                    },
                    palette,
                    move |_, cx| {
                        overdue_entity.update(cx, |st, cx| {
                            st.update_settings(|cfg| {
                                cfg.notifications.overdue_alerts_enabled =
                                    !cfg.notifications.overdue_alerts_enabled;
                            });
                            cx.notify();
                        });
                    },
                )),
        );

    if overdue_enabled {
        let overdue_presets = [1_i64, 5, 10, 15, 30, 60];
        let mut preset_row = div().flex().flex_wrap().items_center().gap(px(6.0));
        for mins in overdue_presets {
            let preset_entity = state_entity.clone();
            let preset_input = overdue_repeat_input.clone();
            let active = overdue_minutes == mins;
            preset_row = preset_row.child(action_button(
                format!("overdue-preset-{mins}"),
                format_preset_short_pt(mins),
                if active {
                    ButtonTone::Primary
                } else {
                    ButtonTone::Secondary
                },
                palette,
                move |_, cx| {
                    preset_input.update(cx, |input, cx| input.set_text(mins.to_string(), cx));
                    preset_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| cfg.notifications.overdue_repeat_minutes = mins);
                        st.status_message = None;
                        cx.notify();
                    });
                },
            ));
        }

        let custom_row = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(palette.font_sm - 1.0))
                    .text_color(palette.text_secondary)
                    .child("Outro intervalo:"),
            )
            .child(div().w(px(72.0)).child(overdue_repeat_input.clone()))
            .child(
                div()
                    .text_size(px(palette.font_sm - 1.0))
                    .text_color(palette.text_secondary)
                    .child("minutos"),
            )
            .child(action_button(
                "overdue-repeat-apply",
                "Salvar",
                ButtonTone::Primary,
                palette,
                move |_, cx| {
                    let raw = apply_repeat_input.read(cx).text().trim().to_owned();
                    match raw.parse::<i64>() {
                        Ok(mins) if (1..=10_080).contains(&mins) => {
                            apply_repeat_input
                                .update(cx, |input, cx| input.set_text(mins.to_string(), cx));
                            apply_repeat_entity.update(cx, |st, cx| {
                                st.update_settings(|cfg| {
                                    cfg.notifications.overdue_repeat_minutes = mins;
                                });
                                st.status_message = None;
                                cx.notify();
                            });
                        }
                        _ => {
                            apply_repeat_entity.update(cx, |st, cx| {
                                st.status_message = Some(
                                    "Informe um número inteiro de minutos entre 1 e 10080."
                                        .to_owned(),
                                );
                                cx.notify();
                            });
                        }
                    }
                },
            ));

        overdue_panel = overdue_panel.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .pt(px(10.0))
                .border_t_1()
                .border_color(palette.border_subtle)
                .child(
                    div()
                        .text_size(px(palette.font_sm))
                        .text_color(palette.text_secondary)
                        .child("Frequência dos avisos: escolha um atalho ou digite quantos minutos esperar entre cada lembrete."),
                )
                .child(preset_row)
                .child(custom_row),
        );
    } else {
        overdue_panel = overdue_panel.child(
            div()
                .pt(px(8.0))
                .border_t_1()
                .border_color(palette.border_subtle)
                .text_size(px(palette.font_sm - 1.0))
                .text_color(palette.text_muted)
                .child(format!(
                    "Ative a opção acima para escolher de quanto em quanto tempo o lembrete será repetido (intervalo salvo: a cada {overdue_summary})."
                )),
        );
    }

    let mut notifications_card = settings_section("Notificações e Lembretes", palette)
        .child(setting_row(
            "Notificações do Windows",
            "Permite ou silencia todos os avisos enviados pelo aplicativo no sistema",
            action_button(
                "set-notif-enabled",
                if state.settings.notifications.enabled {
                    "Ativadas"
                } else {
                    "Silenciadas"
                },
                if state.settings.notifications.enabled {
                    ButtonTone::Primary
                } else {
                    ButtonTone::Secondary
                },
                palette,
                move |_, cx| {
                    notif_toggle_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.notifications.enabled = !cfg.notifications.enabled;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Avisar antes do horário",
            "Define quantos minutos antes do prazo você recebe o primeiro lembrete",
            action_button(
                "set-lead-minutes",
                format!(
                    "{} min antes",
                    state.settings.notifications.lead_time_minutes
                ),
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    lead_entity.update(cx, |st, cx| {
                        let choices = [5_i64, 15, 30, 60];
                        let next = choices
                            .iter()
                            .position(|m| *m == st.settings.notifications.lead_time_minutes)
                            .map(|idx| choices[(idx + 1) % choices.len()])
                            .unwrap_or(15);
                        st.update_settings(|cfg| cfg.notifications.lead_time_minutes = next);
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Avisar na hora exata",
            "Envia uma notificação no momento em que o horário da tarefa começar",
            action_button(
                "set-due-notif",
                if state.settings.notifications.notify_at_due_time {
                    "Sim"
                } else {
                    "Não"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    due_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.notifications.notify_at_due_time =
                                !cfg.notifications.notify_at_due_time;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(overdue_panel);

    // Per-category mute toggles
    let mut mute_chips = div().flex().flex_wrap().gap(px(6.0));
    for cat in &state.categories {
        let mute_entity = state_entity.clone();
        let cat_id = cat.id.clone();
        let label = if cat.notifications_muted {
            format!("{} (Silenciada)", cat.name)
        } else {
            cat.name.clone()
        };
        mute_chips = mute_chips.child(action_button(
            format!("mute-cat-{}", cat.id),
            label,
            if cat.notifications_muted {
                ButtonTone::Danger
            } else {
                ButtonTone::Secondary
            },
            palette,
            move |_, cx| {
                let id = cat_id.clone();
                mute_entity.update(cx, |st, cx| {
                    st.toggle_category_muted(&id);
                    cx.notify();
                });
            },
        ));
    }
    notifications_card = notifications_card.child(setting_row(
        "Silenciar por categoria",
        "Impede o envio de avisos para as categorias selecionadas",
        mute_chips,
        palette,
    ));
    root = root.child(notifications_card);

    // 3. Comportamento das Tarefas
    let show_done_entity = state_entity.clone();
    let expand_entity = state_entity.clone();
    let sort_entity = state_entity.clone();
    let upcoming_entity = state_entity.clone();

    let mut rule_buttons = div().flex().flex_col().items_end().gap(px(4.0));
    for rule in CompletionRule::all() {
        let rule_val = *rule;
        let rule_entity = state_entity.clone();
        let active = state.settings.task_behavior.completion_rule == rule_val;
        rule_buttons = rule_buttons.child(action_button(
            format!("rule-{rule_val:?}"),
            rule_val.label(),
            if active {
                ButtonTone::Primary
            } else {
                ButtonTone::Secondary
            },
            palette,
            move |_, cx| {
                rule_entity.update(cx, |st, cx| {
                    st.update_settings(|cfg| cfg.task_behavior.completion_rule = rule_val);
                    cx.notify();
                });
            },
        ));
    }

    let task_behavior_card = settings_section("Comportamento das Tarefas", palette)
        .child(setting_row(
            "Ao concluir tarefa com subtarefas",
            "Define o que acontece com as subtarefas ao concluir ou reabrir a tarefa principal",
            rule_buttons,
            palette,
        ))
        .child(setting_row(
            "Mostrar tarefas finalizadas",
            "Exibe ou esconde nas listas os itens já concluídos [x] ou cancelados [-]",
            action_button(
                "set-show-completed",
                if state.settings.task_behavior.show_completed_tasks {
                    "Visíveis"
                } else {
                    "Ocultas"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    show_done_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.task_behavior.show_completed_tasks =
                                !cfg.task_behavior.show_completed_tasks;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Abrir subtarefas automaticamente",
            "Mostra as subtarefas já abertas abaixo da tarefa principal ao carregar a lista",
            action_button(
                "set-expand-default",
                if state.settings.task_behavior.default_expand_subtasks {
                    "Abertas"
                } else {
                    "Recolhidas"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    expand_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.task_behavior.default_expand_subtasks =
                                !cfg.task_behavior.default_expand_subtasks;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Ordem das tarefas",
            "Define como as tarefas são organizadas por padrão nas listas",
            action_button(
                "set-default-sort",
                state.settings.task_behavior.sort_order.label(),
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    sort_entity.update(cx, |st, cx| {
                        let all = TaskSortOrder::all();
                        let idx = all
                            .iter()
                            .position(|s| *s == st.settings.task_behavior.sort_order)
                            .unwrap_or(0);
                        let next = all[(idx + 1) % all.len()];
                        st.update_settings(|cfg| cfg.task_behavior.sort_order = next);
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Alcance de tarefas próximas (My Day)",
            "Mostra na seção 'Upcoming' do My Day as tarefas que começam dentro deste período",
            action_button(
                "set-upcoming-window",
                format_interval_pt(state.settings.task_behavior.upcoming_window_minutes),
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    upcoming_entity.update(cx, |st, cx| {
                        let choices = [60_i64, 120, 240, 480];
                        let next = choices
                            .iter()
                            .position(|m| *m == st.settings.task_behavior.upcoming_window_minutes)
                            .map(|idx| choices[(idx + 1) % choices.len()])
                            .unwrap_or(120);
                        st.update_settings(|cfg| cfg.task_behavior.upcoming_window_minutes = next);
                        cx.notify();
                    });
                },
            ),
            palette,
        ));
    root = root.child(task_behavior_card);

    // 4. Aplicativo e Inicialização
    let startup_entity = state_entity.clone();
    let minimized_entity = state_entity.clone();
    let close_entity = state_entity.clone();
    let bg_entity = state_entity.clone();

    let app_card = settings_section("Aplicativo e Inicialização", palette)
        .child(setting_row(
            "Abrir ao ligar o Windows",
            "Inicia o Study Time automaticamente quando você entra no Windows",
            action_button(
                "set-win-startup",
                if state.settings.application.start_with_windows {
                    "Ativado"
                } else {
                    "Desativado"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    startup_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.application.start_with_windows =
                                !cfg.application.start_with_windows;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Iniciar oculto na bandeja",
            "Abre o aplicativo apenas como ícone perto do relógio, sem exibir a janela principal",
            action_button(
                "set-start-min",
                if state.settings.application.start_minimized {
                    "Sim"
                } else {
                    "Não"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    minimized_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.application.start_minimized = !cfg.application.start_minimized;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Ao clicar no X da janela",
            "Escolhe se fechar a janela mantém o app ativo perto do relógio ou encerra o programa",
            action_button(
                "set-close-action",
                match state.settings.application.close_action {
                    CloseAction::MinimizeToTray => "Manter na bandeja",
                    CloseAction::QuitApplication => "Encerrar aplicativo",
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    close_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.application.close_action = match cfg.application.close_action {
                                CloseAction::MinimizeToTray => CloseAction::QuitApplication,
                                CloseAction::QuitApplication => CloseAction::MinimizeToTray,
                            };
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Continuar funcionando em segundo plano",
            "Mantém lembretes e sincronização ativos mesmo quando a janela estiver fechada",
            action_button(
                "set-bg-exec",
                if state.settings.application.run_in_background {
                    "Ativado"
                } else {
                    "Desativado"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    bg_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.application.run_in_background = !cfg.application.run_in_background;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ));
    root = root.child(app_card);

    // 5. Obsidian e Pastas Monitoradas
    let add_dir_entity = state_entity.clone();
    let add_file_entity = state_entity.clone();
    let rescan_entity = state_entity.clone();
    let debounce_entity = state_entity.clone();
    let syntax_entity = state_entity.clone();
    let yaml_entity = state_entity.clone();
    let add_cat_entity = state_entity.clone();
    let add_cat_input = category_input.clone();

    let mut obsidian_card = settings_section("Obsidian e Pastas Monitoradas", palette).child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(palette.font_sm))
                    .text_color(palette.text_secondary)
                    .child("Adicione pastas do seu vault ou arquivos .md específicos para sincronizar suas tarefas automaticamente."),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .child(action_button(
                        "obs-add-dir",
                        "+ Adicionar Pasta",
                        ButtonTone::Primary,
                        palette,
                        move |_, cx| {
                            prompt_add_sources(
                                add_dir_entity.clone(),
                                SourcePickMode::Directories,
                                cx,
                            );
                        },
                    ))
                    .child(action_button(
                        "obs-add-file",
                        "+ Adicionar Arquivo .md",
                        ButtonTone::Secondary,
                        palette,
                        move |_, cx| {
                            prompt_add_sources(
                                add_file_entity.clone(),
                                SourcePickMode::MarkdownFiles,
                                cx,
                            );
                        },
                    ))
                    .child(action_button(
                        "obs-rescan-all",
                        "Sincronizar Agora",
                        ButtonTone::Secondary,
                        palette,
                        move |_, cx| {
                            rescan_entity.update(cx, |st, cx| {
                                st.full_rescan();
                                cx.notify();
                            });
                        },
                    )),
            ),
    );

    if state.directories.is_empty() {
        obsidian_card = obsidian_card.child(
            div()
                .p(px(12.0))
                .rounded(px(6.0))
                .bg(palette.bg_surface_elevated)
                .text_size(px(palette.font_sm))
                .text_color(palette.text_muted)
                .child("Nenhuma pasta ou arquivo .md adicionado ainda."),
        );
    } else {
        for dir in &state.directories {
            let health = state.dir_health.get(&dir.id).cloned().unwrap_or_default();
            let (health_text, health_color) = match health {
                SyncHealth::Idle => ("Pausado".to_owned(), palette.text_muted),
                SyncHealth::Syncing => ("Sincronizando...".to_owned(), palette.warning),
                SyncHealth::Synced {
                    file_count,
                    last_synced_at,
                } => (
                    format!("Sincronizado ({file_count} .md • {last_synced_at})"),
                    palette.success,
                ),
                SyncHealth::Error(err) => (format!("Erro: {err}"), palette.danger),
            };

            let cat_name = state.category_name(&dir.category_id);
            let cat_color = state.category_color(&dir.category_id);
            let is_renaming = state.renaming_directory_id.as_deref() == Some(dir.id.as_str());
            let is_single_file = dir.path.is_file() || is_markdown_path(&dir.path);

            let cat_cycle_entity = state_entity.clone();
            let mon_entity = state_entity.clone();
            let rec_entity = state_entity.clone();
            let open_entity = state_entity.clone();
            let del_entity = state_entity.clone();
            let start_rename_entity = state_entity.clone();
            let start_rename_input = dir_label_input.clone();
            let save_rename_entity = state_entity.clone();
            let save_rename_input = dir_label_input.clone();
            let cancel_rename_entity = state_entity.clone();

            let dir_id_cat = dir.id.clone();
            let dir_id_mon = dir.id.clone();
            let dir_id_rec = dir.id.clone();
            let dir_id_del = dir.id.clone();
            let dir_id_rename = dir.id.clone();
            let dir_id_save = dir.id.clone();
            let current_label = dir.label.clone();
            let dir_path = dir.path.clone();

            let mut dir_card = div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .p(px(10.0))
                .rounded(px(6.0))
                .bg(palette.bg_surface_elevated)
                .border_1()
                .border_color(palette.border_subtle)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.0))
                                .child(
                                    div()
                                        .text_size(px(palette.font_base))
                                        .text_color(palette.text_primary)
                                        .child(dir.label.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(palette.font_sm - 1.0))
                                        .text_color(palette.text_muted)
                                        .child(dir.path.display().to_string()),
                                ),
                        )
                        .child(category_badge(cat_name, cat_color, palette))
                        .child(pill_badge(
                            health_text,
                            health_color,
                            palette.bg_surface,
                            palette,
                        )),
                );

            if is_renaming {
                dir_card = dir_card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(div().flex_1().child(dir_label_input.clone()))
                        .child(action_button(
                            format!("dir-rename-save-{}", dir.id),
                            "Salvar Nome",
                            ButtonTone::Primary,
                            palette,
                            move |_, cx| {
                                let next_label = save_rename_input.read(cx).text().to_owned();
                                let id = dir_id_save.clone();
                                save_rename_entity.update(cx, |st, cx| {
                                    st.rename_directory(&id, next_label);
                                    cx.notify();
                                });
                            },
                        ))
                        .child(action_button(
                            format!("dir-rename-cancel-{}", dir.id),
                            "Cancelar",
                            ButtonTone::Secondary,
                            palette,
                            move |_, cx| {
                                cancel_rename_entity.update(cx, |st, cx| {
                                    st.renaming_directory_id = None;
                                    cx.notify();
                                });
                            },
                        )),
                );
            }

            let mut action_row = div()
                .flex()
                .flex_wrap()
                .gap(px(6.0))
                .child(action_button(
                    format!("dir-cat-{}", dir.id),
                    format!("Categoria: {cat_name}"),
                    ButtonTone::Secondary,
                    palette,
                    move |_, cx| {
                        let id = dir_id_cat.clone();
                        cat_cycle_entity.update(cx, |st, cx| {
                            if let Some(current) = st.directories.iter().find(|d| d.id == id) {
                                let idx = st
                                    .categories
                                    .iter()
                                    .position(|c| c.id == current.category_id)
                                    .unwrap_or(0);
                                if !st.categories.is_empty() {
                                    let next_id =
                                        st.categories[(idx + 1) % st.categories.len()].id.clone();
                                    st.set_directory_category(&id, next_id);
                                    cx.notify();
                                }
                            }
                        });
                    },
                ))
                .child(action_button(
                    format!("dir-rename-{}", dir.id),
                    "Renomear",
                    ButtonTone::Secondary,
                    palette,
                    move |_, cx| {
                        let id = dir_id_rename.clone();
                        let existing = current_label.clone();
                        start_rename_input.update(cx, |input, cx| input.set_text(existing, cx));
                        start_rename_entity.update(cx, |st, cx| {
                            st.renaming_directory_id = Some(id);
                            cx.notify();
                        });
                    },
                ))
                .child(action_button(
                    format!("dir-mon-{}", dir.id),
                    match dir.monitoring {
                        MonitoringState::Enabled => "Monitoramento: Ativo",
                        MonitoringState::Paused => "Monitoramento: Pausado",
                    },
                    ButtonTone::Secondary,
                    palette,
                    move |_, cx| {
                        let id = dir_id_mon.clone();
                        mon_entity.update(cx, |st, cx| {
                            st.toggle_directory_monitoring(&id);
                            cx.notify();
                        });
                    },
                ));

            if !is_single_file {
                action_row = action_row.child(action_button(
                    format!("dir-rec-{}", dir.id),
                    match dir.recursive {
                        RecursiveMode::Recursive => "Incluir subpastas: Sim",
                        RecursiveMode::Flat => "Incluir subpastas: Não",
                    },
                    ButtonTone::Secondary,
                    palette,
                    move |_, cx| {
                        let id = dir_id_rec.clone();
                        rec_entity.update(cx, |st, cx| {
                            st.toggle_directory_recursive(&id);
                            cx.notify();
                        });
                    },
                ));
            }

            action_row = action_row
                .child(action_button(
                    format!("dir-open-{}", dir.id),
                    "Abrir Pasta",
                    ButtonTone::Secondary,
                    palette,
                    move |_, cx| {
                        let target = if dir_path.is_file() {
                            dir_path
                                .parent()
                                .map(std::path::Path::to_path_buf)
                                .unwrap_or_else(|| dir_path.clone())
                        } else {
                            dir_path.clone()
                        };
                        open_entity.update(cx, |st, cx| {
                            if let Err(err) = open::that(&target) {
                                st.status_message = Some(err.to_string());
                                cx.notify();
                            }
                        });
                    },
                ))
                .child(action_button(
                    format!("dir-del-{}", dir.id),
                    "Remover",
                    ButtonTone::Danger,
                    palette,
                    move |_, cx| {
                        let id = dir_id_del.clone();
                        del_entity.update(cx, |st, cx| {
                            st.remove_directory(&id);
                            cx.notify();
                        });
                    },
                ));

            dir_card = dir_card.child(action_row);

            obsidian_card = obsidian_card.child(dir_card);
        }
    }

    let syntax_label = format!(
        "{} / {}",
        state.settings.obsidian.date_token_prefix, state.settings.obsidian.time_token_prefix
    );

    // Custom Category creator + Sync preferences
    obsidian_card = obsidian_card
        .child(setting_row(
            "Nova categoria personalizada",
            "Crie categorias extras para organizar e agrupar suas pastas",
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .w(px(300.0))
                .child(div().flex_1().child(category_input.clone()))
                .child(action_button(
                    "add-custom-cat-btn",
                    "Criar",
                    ButtonTone::Primary,
                    palette,
                    move |_, cx| {
                        let name = add_cat_input.read(cx).text().to_owned();
                        if !name.trim().is_empty() {
                            add_cat_entity.update(cx, |st, cx| {
                                st.add_custom_category(name, 0x38bdf8);
                                cx.notify();
                            });
                            add_cat_input.update(cx, |input, cx| input.clear(cx));
                        }
                    },
                )),
            palette,
        ))
        .child(setting_row(
            "Formato de data e hora nas notas",
            "Símbolos usados nas linhas do Obsidian para identificar data e horário",
            action_button(
                "set-obs-syntax",
                syntax_label,
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    syntax_entity.update(cx, |st, cx| {
                        let presets = [("📅", "⏰"), ("🗓️", "🕒"), ("@due", "@time")];
                        let idx = presets
                            .iter()
                            .position(|(d, t)| {
                                *d == st.settings.obsidian.date_token_prefix
                                    && *t == st.settings.obsidian.time_token_prefix
                            })
                            .unwrap_or(0);
                        let (next_d, next_t) = presets[(idx + 1) % presets.len()];
                        st.update_settings(|cfg| {
                            cfg.obsidian.date_token_prefix = next_d.to_owned();
                            cfg.obsidian.time_token_prefix = next_t.to_owned();
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Tempo de espera ao atualizar arquivos",
            "Aguarda um instante após o arquivo ser salvo (evita falhas no Google Drive ou Obsidian)",
            action_button(
                "set-obs-debounce",
                format_debounce_pt(state.settings.obsidian.debounce_millis),
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    debounce_entity.update(cx, |st, cx| {
                        let opts = [250_u64, 500, 1000, 2000];
                        let next = opts
                            .iter()
                            .position(|ms| *ms == st.settings.obsidian.debounce_millis)
                            .map(|idx| opts[(idx + 1) % opts.len()])
                            .unwrap_or(500);
                        st.update_settings(|cfg| cfg.obsidian.debounce_millis = next);
                        cx.notify();
                    });
                },
            ),
            palette,
        ))
        .child(setting_row(
            "Ler data e hora do topo da nota (YAML)",
            "Se a tarefa não tiver horário na própria linha, usa os dados do cabeçalho do arquivo",
            action_button(
                "set-obs-yaml",
                if state.settings.obsidian.parse_yaml_frontmatter {
                    "Ativado"
                } else {
                    "Desativado"
                },
                ButtonTone::Secondary,
                palette,
                move |_, cx| {
                    yaml_entity.update(cx, |st, cx| {
                        st.update_settings(|cfg| {
                            cfg.obsidian.parse_yaml_frontmatter =
                                !cfg.obsidian.parse_yaml_frontmatter;
                        });
                        cx.notify();
                    });
                },
            ),
            palette,
        ));

    root.child(obsidian_card)
}

fn format_interval_pt(minutes: i64) -> String {
    match minutes {
        1 => "1 minuto".to_owned(),
        60 => "1 hora".to_owned(),
        m if m > 60 && m % 60 == 0 => format!("{} horas", m / 60),
        m => format!("{m} minutos"),
    }
}

fn format_preset_short_pt(minutes: i64) -> String {
    if minutes == 60 {
        "1 hora".to_owned()
    } else {
        format!("{minutes} min")
    }
}

fn format_debounce_pt(millis: u64) -> String {
    match millis {
        250 => "0,25 seg".to_owned(),
        500 => "0,5 seg".to_owned(),
        1000 => "1 seg".to_owned(),
        2000 => "2 seg".to_owned(),
        other => format!("{other} ms"),
    }
}

fn accent_label_pt(preset: AccentPreset) -> &'static str {
    match preset {
        AccentPreset::Indigo => "Índigo",
        AccentPreset::Emerald => "Esmeralda",
        AccentPreset::Amber => "Âmbar",
        AccentPreset::Sky => "Azul Céu",
        AccentPreset::Rose => "Rosa",
    }
}

fn settings_section(title: &str, palette: &ThemePalette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .p(px(16.0))
        .rounded(px(8.0))
        .bg(palette.bg_surface)
        .border_1()
        .border_color(palette.border_subtle)
        .child(
            div()
                .text_size(px(palette.font_lg))
                .text_color(palette.text_primary)
                .pb(px(4.0))
                .border_b_1()
                .border_color(palette.border_subtle)
                .child(title.to_owned()),
        )
}

fn setting_row(
    label: &str,
    description: impl Into<gpui::SharedString>,
    control: impl gpui::IntoElement,
    palette: &ThemePalette,
) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(4.0))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w(px(0.0))
                .gap(px(2.0))
                .child(
                    div()
                        .text_size(px(palette.font_base))
                        .text_color(palette.text_primary)
                        .child(label.to_owned()),
                )
                .child(
                    div()
                        .text_size(px(palette.font_sm - 1.0))
                        .text_color(palette.text_muted)
                        .child(description.into()),
                ),
        )
        .child(control)
}
