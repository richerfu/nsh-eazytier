//! All application modals, Phone Bottom Sheets, Native Action Sheet, and Confirmation Dialogs
//! (`active_modal_overlay`), built 100% on `src/ui/overlays.rs` NSH `0.11.0` primitives.
//!
//! - **Official `EasyTier v2.7.2` Modes (Zero Shared-Node Snapshots)**:
//!   `NewImport` offers the 4 official tabs (`QuickCreate`, `Clipboard`, `TempCredential`,
//!   `ConfigServer`) with zero hardcoded retired public server or third-party snapshot URIs.
//! - **Per-Field Validation & Clear Placeholders**:
//!   Every form input renders a visible label, required red `*` marker, high-contrast recessed
//!   input box with self-explanatory localized placeholder, crimson border + inline crimson error
//!   caption (`id:form-field-error`), and Top/Top-Right Tip summary on missing/invalid submission.
//! - **Deterministic Form Reset (`store.modal_session_gen` + `store.close_modal()`)**:
//!   Every Submit, Cancel, `×`, Escape, and Backdrop close resets all local signals and clears
//!   validation states cleanly.

use easytier_gui_core::{Language, ShareOptions, generate_random_secret, render_qr_svg};
use nsh_base::ButtonElement;
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::pages::networks::build_hero_menu_actions;
use crate::state::{AppStore, ImportTab, ModalKind, NewImportTab, ShareTab};
use crate::ui::{
    ButtonKind, ButtonSize, DeviceForm, DialogSize, Icon, SegmentOption, Tone, adaptive_dialog,
    app_button, app_button_icon, app_button_loading, app_form_field, app_validated_input,
    confirm_destructive_dialog, font_size, inset_panel, meta_chip, mono_font, phone_action_sheet,
    qr_code_view, segmented_control, status_pill, switch_row, theme,
};

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActiveModalSurface {
    None,
    NewImport,
    Share(Uuid),
    AddWgClient(Uuid),
    WgClientQr {
        instance_id: Uuid,
        client_name: String,
    },
    SwitchConfirm {
        from_id: Uuid,
        to_id: Uuid,
    },
    DeleteConfirm(Uuid),
    SaveWhileRunning,
    DiscardDraftConfirm,
    PhoneNetActions(Uuid),
    ServiceInstall,
    DesktopPrivilegePrompt(Uuid),
    RenameProfile(Uuid),
    OrphanRecovery,
    #[cfg(all(
        feature = "update",
        any(
            target_os = "macos",
            target_os = "windows",
            all(target_os = "linux", not(target_env = "ohos"))
        )
    ))]
    AppUpdate,
}

/// Mounts the currently active modal / sheet / action sheet over the app shell.
pub fn active_modal_overlay(store: AppStore, _form: DeviceForm) -> View {
    // Persistent local form signals inside modal host — deterministically reset whenever
    // `store.modal_session_gen` increments (open, submit, cancel, close, escape, backdrop).
    let qc_name = signal(String::new());
    let qc_secret = signal(String::new());
    let qc_peer = signal(String::new());
    let qc_dhcp = signal(true);
    let qc_ipv4 = signal("10.126.126.10/24".to_string());

    let clip_text = signal(String::new());

    let cred_name = signal(String::new());
    let cred_secret = signal(String::new());
    let cred_peer = signal(String::new());

    let cfg_srv_url = signal(store.settings.get_untracked().config_server_url);

    let wg_name = signal(String::new());
    let wg_ip = signal(String::new());
    let wg_groups = signal(String::new());

    let svc_cfg_dir = signal(store.service_config_dir.get_untracked());
    let svc_rpc = signal(store.settings.get_untracked().rpc_portal);
    let svc_log_dir = signal(store.service_log_dir.get_untracked());

    let rename_id_tracked: Signal<Option<Uuid>> = signal(None);
    let rename_input = signal(String::new());

    // Deterministic form reset effect bound to `store.modal_session_gen`.
    let last_reset_gen = stored(u64::MAX);
    effect(move || {
        let gen_now = store.modal_session_gen.get();
        let changed = last_reset_gen.with(|prev| {
            if *prev == gen_now {
                false
            } else {
                *prev = gen_now;
                true
            }
        });
        if !changed {
            return;
        }
        untracked(|| {
            batch(|| {
                qc_name.set(String::new());
                qc_secret.set(String::new());
                qc_peer.set(String::new());
                qc_dhcp.set(true);
                qc_ipv4.set("10.126.126.10/24".to_string());

                clip_text.set(String::new());

                cred_name.set(String::new());
                cred_secret.set(String::new());
                cred_peer.set(String::new());

                cfg_srv_url.set(store.settings.get_untracked().config_server_url);

                wg_name.set(String::new());
                wg_ip.set(String::new());
                wg_groups.set(String::new());

                svc_cfg_dir.set(store.service_config_dir.get_untracked());
                svc_rpc.set(store.settings.get_untracked().rpc_portal);
                svc_log_dir.set(store.service_log_dir.get_untracked());

                rename_id_tracked.set(None);
                rename_input.set(String::new());

                store.toasts.update(|list| {
                    list.retain(|t| t.key != "form-validation");
                });
            });
        });
    });

    let active_surface = computed(move || match store.active_modal.get() {
        ModalKind::None => ActiveModalSurface::None,
        ModalKind::NewImport { .. } => ActiveModalSurface::NewImport,
        ModalKind::Share { instance_id, .. } => ActiveModalSurface::Share(instance_id),
        ModalKind::AddWgClient { instance_id } => ActiveModalSurface::AddWgClient(instance_id),
        ModalKind::WgClientQr {
            instance_id,
            client_name,
        } => ActiveModalSurface::WgClientQr {
            instance_id,
            client_name,
        },
        ModalKind::SwitchConfirm { from_id, to_id } => {
            ActiveModalSurface::SwitchConfirm { from_id, to_id }
        }
        ModalKind::DeleteConfirm { instance_id } => ActiveModalSurface::DeleteConfirm(instance_id),
        ModalKind::SaveWhileRunning { .. } => ActiveModalSurface::SaveWhileRunning,
        ModalKind::DiscardDraftConfirm => ActiveModalSurface::DiscardDraftConfirm,
        ModalKind::PhoneNetActions { instance_id } => {
            ActiveModalSurface::PhoneNetActions(instance_id)
        }
        ModalKind::ServiceInstall => ActiveModalSurface::ServiceInstall,
        ModalKind::DesktopPrivilegePrompt { instance_id } => {
            ActiveModalSurface::DesktopPrivilegePrompt(instance_id)
        }
        ModalKind::RenameProfile { id } => ActiveModalSurface::RenameProfile(id),
        ModalKind::OrphanRecovery => ActiveModalSurface::OrphanRecovery,
        #[cfg(all(
            feature = "update",
            any(
                target_os = "macos",
                target_os = "windows",
                all(target_os = "linux", not(target_env = "ohos"))
            )
        ))]
        ModalKind::AppUpdate if store.supports_app_updates() => ActiveModalSurface::AppUpdate,
        ModalKind::AppUpdate => ActiveModalSurface::None,
    });

    view().child(dynamic(move || {
        let surface = active_surface.get();

        untracked(move || match surface {
            ActiveModalSurface::None => view().into_element(),

            ActiveModalSurface::NewImport => render_new_import_modal(
                store,
                qc_name,
                qc_secret,
                qc_peer,
                qc_dhcp,
                qc_ipv4,
                clip_text,
                cred_name,
                cred_secret,
                cred_peer,
                cfg_srv_url,
            )
            .into_element(),

            ActiveModalSurface::Share(instance_id) => {
                render_share_modal(store, instance_id).into_element()
            }

            ActiveModalSurface::AddWgClient(instance_id) => {
                if wg_ip.get_untracked().is_empty() {
                    wg_ip.set(store.next_wg_client_ip(instance_id));
                }
                render_add_wg_client_modal(store, instance_id, wg_name, wg_ip, wg_groups)
                    .into_element()
            }

            ActiveModalSurface::WgClientQr {
                instance_id,
                client_name,
            } => render_wg_client_qr_modal(store, instance_id, client_name).into_element(),

            ActiveModalSurface::SwitchConfirm { from_id, to_id } => confirm_destructive_dialog(
                true,
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "切换活动隧道？"
                    } else {
                        "Switch Active Tunnel?"
                    })
                },
                move || SharedString::from(store.t("confirm.switch_high_impact")),
                move || SharedString::from(store.t("action.cancel")),
                move || SharedString::from(store.t("action.switch_tunnel")),
                move || store.close_modal(),
                move || {
                    store.close_modal();
                    store.perform_tunnel_switch(from_id, to_id);
                },
            )
            .into_element(),

            ActiveModalSurface::DeleteConfirm(instance_id) => confirm_destructive_dialog(
                true,
                move || {
                    let name = store
                        .profile_by_id(instance_id)
                        .map(|p| p.label().to_string())
                        .unwrap_or_default();
                    SharedString::from(if store.language() == Language::ZhCn {
                        format!("删除“{name}”？")
                    } else {
                        format!("Delete “{name}”?")
                    })
                },
                move || SharedString::from(store.t("confirm.delete_network.body")),
                move || SharedString::from(store.t("action.cancel")),
                move || SharedString::from(store.t("action.delete")),
                move || store.close_modal(),
                move || store.delete_profile(instance_id),
            )
            .into_element(),

            ActiveModalSurface::SaveWhileRunning => adaptive_dialog(
                true,
                DialogSize::Sm,
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "保存运行中的配置"
                    } else {
                        "Save Active Config"
                    })
                },
                None,
                move || store.close_modal(),
                move || {
                    text(move || store.t("confirm.save_while_running"))
                        .text_size(px(font_size::CONTROL))
                        .text_color(theme::muted_fg)
                },
                Some(move || {
                    let cancel_btn = app_button(
                        ButtonKind::Ghost,
                        ButtonSize::Md,
                        move || SharedString::from(store.t("action.cancel")),
                        move || store.close_modal(),
                    );
                    let save_only_btn = app_button(
                        ButtonKind::Default,
                        ButtonSize::Md,
                        move || SharedString::from(store.t("action.save_only")),
                        move || store.commit_editor_save(false),
                    );
                    let save_reconn_btn = app_button(
                        ButtonKind::Primary,
                        ButtonSize::Md,
                        move || SharedString::from(store.t("action.save_and_reconnect")),
                        move || store.commit_editor_save(true),
                    );
                    if theme::detect_device_form().is_phone() {
                        view()
                            .w_full()
                            .gap_2()
                            .child(save_reconn_btn.w_full().h(px(42.0)).rounded(move || px(10.0)))
                            .child(
                                view()
                                    .w_full()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        cancel_btn.flex_1().h(px(40.0)).rounded(move || px(10.0)),
                                    )
                                    .child(
                                        save_only_btn
                                            .flex_1()
                                            .h(px(40.0))
                                            .rounded(move || px(10.0)),
                                    ),
                            )
                    } else {
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(cancel_btn)
                            .child(save_only_btn)
                            .child(save_reconn_btn)
                    }
                }),
            )
            .into_element(),

            ActiveModalSurface::DiscardDraftConfirm => confirm_destructive_dialog(
                true,
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "放弃未保存更改？"
                    } else {
                        "Discard Changes?"
                    })
                },
                move || SharedString::from(store.t("confirm.discard_draft")),
                move || SharedString::from(store.t("action.keep_editing")),
                move || SharedString::from(store.t("action.discard")),
                move || store.close_modal(),
                move || store.discard_editor_and_close(),
            )
            .into_element(),

            ActiveModalSurface::PhoneNetActions(instance_id) => {
                let Some(profile) = store.profile_by_id_untracked(instance_id) else {
                    return view().into_element();
                };
                let actions = build_hero_menu_actions(store, &profile, true);
                phone_action_sheet(
                    true,
                    move || {
                        SharedString::from(
                            store
                                .profile_by_id(instance_id)
                                .map(|p| p.label().to_string())
                                .unwrap_or_default(),
                        )
                    },
                    actions,
                    move || SharedString::from(store.t("action.cancel")),
                    move || store.close_modal(),
                )
                .into_element()
            }

            ActiveModalSurface::ServiceInstall => adaptive_dialog(
                true,
                DialogSize::Sm,
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "安装 EasyTier 系统服务"
                    } else {
                        "Install EasyTier System Service"
                    })
                },
                Some(SharedString::from(
                    if store.settings.get_untracked().language == Language::ZhCn {
                        "开机自启、后台常驻，消除每次连接弹系统密码框。"
                    } else {
                        "Runs persistently in the background without repeated elevation prompts."
                    },
                )),
                move || store.close_modal(),
                move || {
                    view()
                        .w_full()
                        .gap_3()
                        .child(modal_validated_field(
                            store,
                            "svc_cfg_dir",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "配置目录"
                                } else {
                                    "Config Directory"
                                })
                            },
                            true,
                            None,
                            svc_cfg_dir,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，存放 .toml 配置的目录路径"
                                } else {
                                    "Required directory path for .toml profiles"
                                })
                            },
                            true,
                            Some("modal-svc-cfg-dir"),
                        ))
                        .child(modal_validated_field(
                            store,
                            "svc_rpc",
                            SharedString::from("RPC Portal"),
                            true,
                            None,
                            svc_rpc,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，如 127.0.0.1:15888"
                                } else {
                                    "Required host:port, e.g. 127.0.0.1:15888"
                                })
                            },
                            true,
                            Some("modal-svc-rpc"),
                        ))
                        .child(modal_validated_field(
                            store,
                            "svc_log_dir",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "日志目录"
                                } else {
                                    "Log Directory"
                                })
                            },
                            true,
                            None,
                            svc_log_dir,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，存放服务日志文件的目录路径"
                                } else {
                                    "Required directory path for service log files"
                                })
                            },
                            true,
                            Some("modal-svc-log-dir"),
                        ))
                },
                Some(move || {
                    modal_footer_pair(
                        app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("action.cancel")),
                            move || store.close_modal(),
                        ),
                        app_button_loading(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            None,
                            store.service_op_loading,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "安装并启动"
                                } else {
                                    "Install & Start"
                                })
                            },
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "安装中…"
                                } else {
                                    "Installing…"
                                })
                            },
                            move || {
                                let _ = store.submit_service_install(
                                    &svc_cfg_dir.get_untracked(),
                                    &svc_rpc.get_untracked(),
                                    &svc_log_dir.get_untracked(),
                                );
                            },
                        ),
                    )
                }),
            )
            .into_element(),

            ActiveModalSurface::DesktopPrivilegePrompt(instance_id) => adaptive_dialog(
                true,
                DialogSize::Sm,
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "创建虚拟网卡需要系统权限"
                    } else {
                        "Elevated Permission Required"
                    })
                },
                None,
                move || store.close_modal(),
                move || {
                    text(move || {
                        if store.language() == Language::ZhCn {
                            "普通模式每次创建 TUN 虚拟网卡都需要管理员授权。推荐安装系统服务模式，一次授权长期免密。"
                        } else {
                            "Normal mode requires administrator privileges to create a TUN device. Installing System Service avoids repeated password prompts."
                        }
                    })
                    .text_size(px(font_size::CONTROL))
                    .text_color(theme::muted_fg)
                },
                Some(move || {
                    modal_footer_pair(
                        app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "继续普通连接"
                                } else {
                                    "Continue Normal"
                                })
                            },
                            move || {
                                store.close_modal();
                                store.connect_network(instance_id);
                            },
                        ),
                        app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "安装系统服务"
                                } else {
                                    "Install Service"
                                })
                            },
                            move || store.open_modal(ModalKind::ServiceInstall),
                        ),
                    )
                }),
            )
            .into_element(),

            ActiveModalSurface::RenameProfile(id) => {
                if rename_id_tracked.get_untracked() != Some(id) {
                    let cur_label = store
                        .profile_by_id_untracked(id)
                        .map(|p| p.label().to_string())
                        .unwrap_or_default();
                    rename_input.set(cur_label);
                    rename_id_tracked.set(Some(id));
                }
                view()
                    .test_id("rename-profile-dialog")
                    .child(adaptive_dialog(
                        true,
                        DialogSize::Sm,
                        move || {
                            SharedString::from(if store.language() == Language::ZhCn {
                                "重命名配置"
                            } else {
                                "Rename Profile"
                            })
                        },
                        None,
                        move || {
                            rename_id_tracked.set(None);
                            store.close_modal();
                        },
                        move || {
                            view()
                                .test_id("rename-profile-body")
                                .w_full()
                                .child(modal_validated_field(
                                    store,
                                    "rename_input",
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "显示名称"
                                        } else {
                                            "Display Name"
                                        })
                                    },
                                    true,
                                    None,
                                    rename_input,
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "必填，输入便于识别的网络备注名称"
                                        } else {
                                            "Required — friendly display name for this network"
                                        })
                                    },
                                    false,
                                    Some("modal-rename-input"),
                                ))
                        },
                        Some(move || {
                            modal_footer_pair(
                                app_button(
                                    ButtonKind::Default,
                                    ButtonSize::Md,
                                    move || SharedString::from(store.t("action.cancel")),
                                    move || {
                                        rename_id_tracked.set(None);
                                        store.close_modal();
                                    },
                                ),
                                app_button(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    move || SharedString::from(store.t("action.save")),
                                    move || {
                                        let next = rename_input.get_untracked();
                                        if store.submit_rename_profile(id, &next).is_ok() {
                                            rename_id_tracked.set(None);
                                        }
                                    },
                                ),
                            )
                        }),
                    ))
                    .into_element()
            }

            ActiveModalSurface::OrphanRecovery => confirm_destructive_dialog(
                true,
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "检测到残留 VPN 会话"
                    } else {
                        "Residual Session Detected"
                    })
                },
                move || SharedString::from(store.t("err.recovery_fence")),
                move || SharedString::from(store.t("action.cancel")),
                move || SharedString::from(store.t("action.cleanup_recover")),
                move || store.close_modal(),
                move || store.clear_orphan_recovery_fence(),
            )
            .into_element(),

            #[cfg(all(
                feature = "update",
                any(
                    target_os = "macos",
                    target_os = "windows",
                    all(target_os = "linux", not(target_env = "ohos"))
                )
            ))]
            ActiveModalSurface::AppUpdate => adaptive_dialog(
                true,
                DialogSize::Md,
                move || SharedString::from(store.t("update.modal.title")),
                None,
                move || store.close_modal(),
                move || crate::pages::settings::app_update_modal(store),
                None::<fn() -> View>,
            )
            .into_element(),
        })
    }))
}

// ============================================================================
// 1. Official EasyTier v2.7.2 New / Import Modal (`DialogSize::Md` / Bottom Sheet)
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn render_new_import_modal(
    store: AppStore,
    qc_name: Signal<String>,
    qc_secret: Signal<String>,
    qc_peer: Signal<String>,
    qc_dhcp: Signal<bool>,
    qc_ipv4: Signal<String>,
    clip_text: Signal<String>,
    cred_name: Signal<String>,
    cred_secret: Signal<String>,
    cred_peer: Signal<String>,
    cfg_srv_url: Signal<String>,
) -> View {
    let active_tab = computed(move || match store.active_modal.get() {
        ModalKind::NewImport { tab } => tab,
        _ => ImportTab::QuickCreate,
    });

    let is_phone = theme::detect_device_form().is_phone();
    let options = if is_phone {
        vec![
            SegmentOption::new("quick", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "新建"
                } else {
                    "New"
                })
            }),
            SegmentOption::new("clip", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "导入"
                } else {
                    "Import"
                })
            }),
            SegmentOption::new("cred", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "凭证"
                } else {
                    "Token"
                })
            }),
            SegmentOption::new("server", "Web"),
        ]
    } else {
        vec![
            SegmentOption::new("quick", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "新建网络"
                } else {
                    "New Network"
                })
            }),
            SegmentOption::new("clip", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "剪贴板/文件"
                } else {
                    "Clipboard/File"
                })
            }),
            SegmentOption::new("cred", move || {
                SharedString::from(if store.language() == Language::ZhCn {
                    "临时凭证"
                } else {
                    "Credential"
                })
            }),
            SegmentOption::new("server", "Web"),
        ]
    };

    let subtitle_init = if store.settings.get_untracked().language == Language::ZhCn {
        "新建虚拟网络，或通过分享链接、TOML 文件、临时凭证与配置服务器接入"
    } else {
        "Create a virtual mesh or join via URI, TOML file, credential, or config server"
    };

    adaptive_dialog(
        true,
        DialogSize::Md,
        move || SharedString::from(store.t("action.new_import")),
        Some(SharedString::from(subtitle_init)),
        move || store.close_modal(),
        move || {
            let tabs_bar = segmented_control(
                options.clone(),
                move || {
                    SharedString::from(match NewImportTab::from(active_tab.get()) {
                        NewImportTab::Blank => "quick",
                        NewImportTab::ClipboardOrFile => "clip",
                        NewImportTab::TempCredential => "cred",
                        NewImportTab::ConfigServer => "server",
                    })
                },
                true,
                move |next| {
                    let next_tab = match next.as_str() {
                        "clip" => NewImportTab::ClipboardOrFile,
                        "cred" => NewImportTab::TempCredential,
                        "server" => NewImportTab::ConfigServer,
                        _ => NewImportTab::Blank,
                    };
                    store.open_new_import_tab(next_tab);
                },
            )
            .test_id("modal-new-import-tabs");

            let tab_body = dynamic(move || {
                let tab = active_tab.get();
                untracked(move || match tab {
                    ImportTab::QuickCreate => view()
                        .test_id("modal-new-import-quick")
                        .w_full()
                        .gap_3()
                        .child(modal_validated_field(
                            store,
                            "qc_name",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "网络名称"
                                } else {
                                    "Network Name"
                                })
                            },
                            true,
                            None,
                            qc_name,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，同网设备填写相同名称即可互联"
                                } else {
                                    "Required — use the same name across devices"
                                })
                            },
                            false,
                            Some("modal-qc-name-input"),
                        ))
                        .child(app_form_field(
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "网络密钥"
                                } else {
                                    "Network Secret"
                                })
                            },
                            false,
                            Some(
                                app_button(
                                    ButtonKind::Ghost,
                                    ButtonSize::Xs,
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "随机生成"
                                        } else {
                                            "Generate"
                                        })
                                    },
                                    move || qc_secret.set(generate_random_secret(16)),
                                )
                                .into_element(),
                            ),
                            None::<SharedString>,
                            app_validated_input(
                                move || SharedString::from(qc_secret.get()),
                                move || {
                                    SharedString::from(if store.language() == Language::ZhCn {
                                        "选填，建议设置密码，同网设备需保持一致"
                                    } else {
                                        "Optional shared password (must match across devices)"
                                    })
                                },
                                false,
                                true,
                                None::<SharedString>,
                                move |v| qc_secret.set(v),
                            )
                            .test_id("modal-new-import-secret-input"),
                        ))
                        .child(modal_validated_field(
                            store,
                            "qc_peer",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "初始节点地址"
                                } else {
                                    "Bootstrap Peer URI"
                                })
                            },
                            false,
                            None,
                            qc_peer,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "选填，填对端或自建共享节点如 tcp://x.x.x.x:11010（同局域网或作为被连端可留空）"
                                } else {
                                    "Optional peer/relay URI e.g. tcp://x.x.x.x:11010 (blank for LAN or listener)"
                                })
                            },
                            true,
                            Some("modal-qc-peer-input"),
                        ))
                        .child(
                            switch_row(
                                move || {
                                    SharedString::from(if store.language() == Language::ZhCn {
                                        "自动分配虚拟 IP (DHCP)"
                                    } else {
                                        "Auto-Assign Virtual IP (DHCP)"
                                    })
                                },
                                None,
                                move || qc_dhcp.get(),
                                false,
                                move |on| {
                                    qc_dhcp.set(on);
                                    if on {
                                        store.clear_modal_field_error("qc_ipv4");
                                    }
                                },
                            )
                            .test_id("modal-new-import-dhcp-row"),
                        )
                        .child(when(
                            move || !qc_dhcp.get(),
                            move || {
                                modal_validated_field(
                                    store,
                                    "qc_ipv4",
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "静态虚拟 IPv4"
                                        } else {
                                            "Static Virtual IPv4"
                                        })
                                    },
                                    true,
                                    None,
                                    qc_ipv4,
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "必填，如 10.126.126.10/24"
                                        } else {
                                            "Required CIDR, e.g. 10.126.126.10/24"
                                        })
                                    },
                                    true,
                                    Some("modal-qc-ipv4-input"),
                                )
                            },
                        ))
                        .into_element(),

                    ImportTab::Clipboard => view()
                        .test_id("modal-new-import-clip")
                        .w_full()
                        .gap_2p5()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .flex_wrap()
                                .gap_2()
                                .child(app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Sm,
                                    Icon::Copy,
                                    move || SharedString::from(store.t("action.paste_clipboard")),
                                    move || {
                                        if try_os().is_some() {
                                            store.spawn_app(async move {
                                                let txt = clipboard_text().await;
                                                if !txt.trim().is_empty() {
                                                    clip_text.set(txt);
                                                    store.clear_modal_field_error("clip_text");
                                                }
                                            });
                                        }
                                    },
                                ))
                                .child(app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Sm,
                                    Icon::Upload,
                                    move || {
                                        SharedString::from(if store.language() == Language::ZhCn {
                                            "导入 .toml 文件"
                                        } else {
                                            "Import .toml File"
                                        })
                                    },
                                    move || {
                                        if try_os().is_some() {
                                            let is_desktop =
                                                theme::detect_device_form().is_desktop();
                                            store.spawn_app(async move {
                                                if is_desktop {
                                                    if let Ok(Some(path)) = file_dialog()
                                                        .title("Import EasyTier TOML")
                                                        .filter(FileFilter::new("TOML", ["toml"]))
                                                        .open_file()
                                                        .await
                                                        && let Ok(txt) =
                                                            std::fs::read_to_string(&path)
                                                    {
                                                        clip_text.set(txt);
                                                        store.clear_modal_field_error("clip_text");
                                                    }
                                                } else {
                                                    let req =
                                                        nsh_core::picker::FilePickRequest::default()
                                                            .filter(FileFilter::new(
                                                                "TOML",
                                                                ["toml", "txt"],
                                                            ))
                                                            .max_size(2 * 1024 * 1024);
                                                    let picked = pick_files(req).await;
                                                    if let Some(file) = picked.into_iter().next()
                                                        && let Ok(txt) =
                                                            String::from_utf8(file.data.to_vec())
                                                    {
                                                        clip_text.set(txt);
                                                        store.clear_modal_field_error("clip_text");
                                                    }
                                                }
                                            });
                                        }
                                    },
                                ))
                                .child(app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Sm,
                                    Icon::QrCode,
                                    move || SharedString::from(store.t("action.scan_qr")),
                                    move || store.request_qr_scan(),
                                )),
                        )
                        .child(modal_validated_field(
                            store,
                            "clip_text",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "配置链接 / TOML / 命令"
                                } else {
                                    "URI / TOML / CLI Command"
                                })
                            },
                            true,
                            None,
                            clip_text,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，粘贴 easytier:// 分享链接、TOML 配置文本或 easytier-core 启动命令…"
                                } else {
                                    "Required — paste easytier:// URI, TOML config, or easytier-core CLI…"
                                })
                            },
                            true,
                            Some("modal-new-import-clip-input"),
                        ))
                        .child({
                            let detected_summary = computed(move || {
                                let raw = clip_text.get();
                                (!raw.trim().is_empty())
                                    .then(|| store.parse_import_text(&raw).ok())
                                    .flatten()
                                    .map(|p| p.summary)
                            });
                            when(
                                move || detected_summary.with(|s| s.is_some()),
                                move || {
                                    status_pill(
                                        Tone::Connected,
                                        move || {
                                            let s = detected_summary.get().unwrap_or_default();
                                            SharedString::from(format!("Detected: {s}"))
                                        },
                                        true,
                                    )
                                    .test_id("modal-new-import-detected")
                                },
                            )
                        })
                        .into_element(),

                    ImportTab::TempCredential => view()
                        .test_id("modal-new-import-cred")
                        .w_full()
                        .gap_3()
                        .child(modal_validated_field(
                            store,
                            "cred_name",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "目标网络名称"
                                } else {
                                    "Target Network Name"
                                })
                            },
                            true,
                            None,
                            cred_name,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，填写受管网络的名称"
                                } else {
                                    "Required target managed network name"
                                })
                            },
                            false,
                            Some("modal-cred-name-input"),
                        ))
                        .child(modal_validated_field(
                            store,
                            "cred_secret",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "临时凭证密钥 (Base64)"
                                } else {
                                    "Credential Key (Base64)"
                                })
                            },
                            true,
                            None,
                            cred_secret,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，粘贴管理员签发的 Base64 凭证私钥"
                                } else {
                                    "Required Base64 temporary credential key"
                                })
                            },
                            true,
                            Some("modal-cred-secret-input"),
                        ))
                        .child(modal_validated_field(
                            store,
                            "cred_peer",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "接入节点地址"
                                } else {
                                    "Bootstrap Peer URI"
                                })
                            },
                            false,
                            None,
                            cred_peer,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "选填，输入接入节点地址如 tcp://x.x.x.x:11010（同局域网可留空）"
                                } else {
                                    "Optional bootstrap peer URI e.g. tcp://x.x.x.x:11010"
                                })
                            },
                            true,
                            Some("modal-cred-peer-input"),
                        ))
                        .into_element(),

                    ImportTab::ConfigServer => view()
                        .test_id("modal-new-import-server")
                        .w_full()
                        .gap_3()
                        .child(modal_validated_field(
                            store,
                            "cfg_srv_url",
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "Web 控制台服务器地址"
                                } else {
                                    "Web Console Config Server URL"
                                })
                            },
                            true,
                            None,
                            cfg_srv_url,
                            move || {
                                SharedString::from(if store.language() == Language::ZhCn {
                                    "必填，如 udp://x.x.x.x:22020/用户名或Token"
                                } else {
                                    "Required — e.g. udp://host:22020/username"
                                })
                            },
                            true,
                            Some("modal-cfg-srv-input"),
                        ))
                        .child(
                            text(move || {
                                if store.language() == Language::ZhCn {
                                    "连接后可从自建 EasyTier Web 控制台远程集中同步与下发本机网络配置。"
                                } else {
                                    "Connect to manage and sync network profiles remotely from your EasyTier Web Console."
                                }
                            })
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        )
                        .into_element(),
                })
            });

            view().w_full().gap_3p5().child(tabs_bar).child(tab_body)
        },
        Some(move || {
            let is_loading = move || {
                active_tab.get() == ImportTab::ConfigServer && store.config_server_loading.get()
            };
            modal_footer_pair(
                app_button(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    move || SharedString::from(store.t("action.cancel")),
                    move || store.close_modal(),
                ),
                app_button_loading(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    None,
                    is_loading,
                    move || {
                        let is_zh = store.language() == Language::ZhCn;
                        let lbl = match active_tab.get() {
                            ImportTab::QuickCreate => store.t("action.save_and_connect"),
                            ImportTab::Clipboard => store.t("action.import"),
                            ImportTab::TempCredential => {
                                if is_zh {
                                    "使用凭证加入"
                                } else {
                                    "Join via Token"
                                }
                            }
                            ImportTab::ConfigServer => {
                                if is_zh {
                                    "连接控制台"
                                } else {
                                    "Connect Server"
                                }
                            }
                        };
                        SharedString::from(lbl)
                    },
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "处理中…"
                        } else {
                            "Working…"
                        })
                    },
                    move || match active_tab.get_untracked() {
                        ImportTab::QuickCreate => {
                            let _ = store.submit_quick_create(
                                &qc_name.get_untracked(),
                                &qc_secret.get_untracked(),
                                &qc_peer.get_untracked(),
                                qc_dhcp.get_untracked(),
                                &qc_ipv4.get_untracked(),
                                true,
                            );
                        }
                        ImportTab::Clipboard => {
                            let _ = store.submit_clipboard_import(&clip_text.get_untracked(), false);
                        }
                        ImportTab::TempCredential => {
                            let _ = store.submit_temp_credential(
                                &cred_name.get_untracked(),
                                &cred_secret.get_untracked(),
                                &cred_peer.get_untracked(),
                                true,
                            );
                        }
                        ImportTab::ConfigServer => {
                            let _ = store.submit_config_server(&cfg_srv_url.get_untracked());
                        }
                    },
                )
                .test_id("modal-new-import-submit"),
            )
        }),
    )
}

// ============================================================================
// 2. 4-Way Share Modal (Default-ON Strip Device-Local + QR / URI / TOML / CLI)
// ============================================================================

fn render_share_modal(store: AppStore, instance_id: Uuid) -> View {
    let active_tab = computed(move || match store.active_modal.get() {
        ModalKind::Share { tab, .. } => tab,
        _ => ShareTab::Qr,
    });
    let active_options = computed(move || match store.active_modal.get() {
        ModalKind::Share { options, .. } => options,
        _ => ShareOptions::default(),
    });
    let artifacts = computed(move || store.build_share_for(instance_id, active_options.get()));

    adaptive_dialog(
        true,
        DialogSize::Md,
        move || {
            let profile_name = store
                .profile_by_id(instance_id)
                .map(|p| p.label().to_string())
                .unwrap_or_default();
            SharedString::from(format!("{} · {profile_name}", store.t("action.share")))
        },
        None,
        move || store.close_modal(),
        move || {
            let is_zh_init = store.settings.get_untracked().language == Language::ZhCn;
            let strip_toggle = switch_row(
                move || {
                    SharedString::from(if store.language() == Language::ZhCn {
                        "剥离本机专有字段（推荐）"
                    } else {
                        "Strip Device-Local Fields (Recommended)"
                    })
                },
                Some(SharedString::from(if is_zh_init {
                    "不导出本机主机名与静态 IP，接收端自动使用 DHCP 防止地址冲突"
                } else {
                    "Omits local hostname and static IPv4/IPv6; recipients use DHCP to prevent conflicts"
                })),
                move || active_options.get().strip_device_local,
                false,
                move |strip| {
                    let cur_tab = active_tab.get_untracked();
                    let cur_opts = active_options.get_untracked();
                    store.active_modal.set(ModalKind::Share {
                        instance_id,
                        tab: cur_tab,
                        options: ShareOptions {
                            strip_device_local: strip,
                            ..cur_opts
                        },
                    });
                },
            );

            let tabs_bar = segmented_control(
                vec![
                    SegmentOption::new("qr", move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "二维码 QR"
                        } else {
                            "QR Code"
                        })
                    }),
                    SegmentOption::new("uri", "URI"),
                    SegmentOption::new("toml", "TOML"),
                    SegmentOption::new("cli", "CLI"),
                ],
                move || {
                    SharedString::from(match active_tab.get() {
                        ShareTab::Qr => "qr",
                        ShareTab::Uri => "uri",
                        ShareTab::Toml => "toml",
                        ShareTab::Cli => "cli",
                    })
                },
                true,
                move |next| {
                    let next_tab = match next.as_str() {
                        "uri" => ShareTab::Uri,
                        "toml" => ShareTab::Toml,
                        "cli" => ShareTab::Cli,
                        _ => ShareTab::Qr,
                    };
                    let cur_opts = active_options.get_untracked();
                    store.active_modal.set(ModalKind::Share {
                        instance_id,
                        tab: next_tab,
                        options: cur_opts,
                    });
                },
            )
            .test_id("modal-share-tabs");

            let has_artifacts = computed(move || artifacts.with(|a| a.is_some()));
            let body = dynamic(move || {
                if !has_artifacts.get() {
                    return text("Failed to build share payload")
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::status_error)
                        .into_element();
                }
                let tab = active_tab.get();
                untracked(move || match tab {
                    ShareTab::Qr => view()
                        .test_id("modal-share-qr")
                        .w_full()
                        .items_center()
                        .gap_2()
                        .child(qr_code_view(
                            move || {
                                SharedString::from(
                                    artifacts
                                        .with(|a| a.as_ref().map(|x| x.qr_svg.clone()))
                                        .unwrap_or_default(),
                                )
                            },
                            210.0,
                            None,
                        ))
                        .child(
                            text(move || {
                                if active_options.get().strip_device_local {
                                    "DHCP · Safe Share QR"
                                } else {
                                    "Full Config QR"
                                }
                            })
                            .font_family(mono_font)
                            .tabular_nums()
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                        )
                        .into_element(),
                    ShareTab::Uri => inset_panel()
                        .test_id("modal-share-uri")
                        .p_3()
                        .child(
                            text(move || {
                                artifacts
                                    .with(|a| a.as_ref().map(|x| x.uri.clone()))
                                    .unwrap_or_default()
                            })
                            .font_family(mono_font)
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::fg),
                        )
                        .into_element(),
                    ShareTab::Toml => inset_panel()
                        .test_id("modal-share-toml")
                        .p_3()
                        .child(
                            text(move || {
                                artifacts
                                    .with(|a| a.as_ref().map(|x| x.toml.clone()))
                                    .unwrap_or_default()
                            })
                            .font_family(mono_font)
                            .text_size(px(font_size::MICRO))
                            .text_color(theme::fg),
                        )
                        .into_element(),
                    ShareTab::Cli => inset_panel()
                        .test_id("modal-share-cli")
                        .p_3()
                        .child(
                            text(move || {
                                artifacts
                                    .with(|a| a.as_ref().map(|x| x.cli_command.clone()))
                                    .unwrap_or_default()
                            })
                            .font_family(mono_font)
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::fg),
                        )
                        .into_element(),
                })
            });

            view()
                .w_full()
                .gap_3()
                .child(strip_toggle)
                .child(tabs_bar)
                .child(body)
        },
        Some(move || {
            let current_copy_payload = move || -> Option<String> {
                let tab = active_tab.get_untracked();
                artifacts.with_untracked(|a| {
                    a.as_ref().map(|art| match tab {
                        ShareTab::Qr | ShareTab::Uri => art.uri.clone(),
                        ShareTab::Toml => art.toml.clone(),
                        ShareTab::Cli => art.cli_command.clone(),
                    })
                })
            };

            let is_phone = theme::detect_device_form().is_phone();
            let style_share_btn = move |btn: ButtonElement| -> ButtonElement {
                if is_phone {
                    btn.flex_1().h(px(42.0)).rounded(move || px(10.0))
                } else {
                    btn
                }
            };

            let mut footer = if is_phone {
                view().w_full().flex_row().items_center().gap_2()
            } else {
                view().flex_row().items_center().flex_wrap().gap_2()
            };
            if store.platform_caps.supports_knock_share {
                footer = footer.child(style_share_btn(app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    Icon::Share,
                    move || SharedString::from(store.t("action.knock_share")),
                    move || {
                        if let Some(payload) = current_copy_payload() {
                            store.trigger_knock_share(payload);
                        }
                    },
                )));
            }
            footer
                .child(style_share_btn(app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    Icon::Download,
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "导出 .toml"
                        } else {
                            "Export .toml"
                        })
                    },
                    move || {
                        let export_toml =
                            artifacts.with_untracked(|a| a.as_ref().map(|art| art.toml.clone()));
                        if let Some(data) = export_toml
                            && try_os().is_some()
                        {
                            let profile_name = store
                                .profile_by_id_untracked(instance_id)
                                .map(|p| p.label().to_string())
                                .unwrap_or_else(|| "easytier".to_string());
                            let fname = format!("{profile_name}.toml");
                            store.spawn_app(async move {
                                if let Ok(Some(path)) = file_dialog()
                                    .title("Export EasyTier TOML")
                                    .file_name(fname)
                                    .save_file()
                                    .await
                                {
                                    let _ = std::fs::write(path, data);
                                }
                            });
                        }
                    },
                )))
                .child(style_share_btn(app_button_icon(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    Icon::Copy,
                    move || SharedString::from(store.t("action.copy")),
                    move || {
                        if let Some(txt) = current_copy_payload() {
                            store.copy_text(txt, "copy-share", store.t_untracked("toast.copied"));
                        }
                    },
                )))
        }),
    )
}

// ============================================================================
// 3. WireGuard Add Client & Client QR Modals (`DialogSize::Sm`)
// ============================================================================

fn render_add_wg_client_modal(
    store: AppStore,
    instance_id: Uuid,
    wg_name: Signal<String>,
    wg_ip: Signal<String>,
    wg_groups: Signal<String>,
) -> View {
    adaptive_dialog(
        true,
        DialogSize::Sm,
        move || SharedString::from(store.t("action.add_client")),
        None,
        move || store.close_modal(),
        move || {
            view()
                .test_id("modal-add-wg-body")
                .w_full()
                .gap_3()
                .child(modal_validated_field(
                    store,
                    "wg_name",
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "客户端设备名称"
                        } else {
                            "Client Device Name"
                        })
                    },
                    true,
                    None,
                    wg_name,
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "必填，如 iPhone-16 或 MacBook"
                        } else {
                            "Required — e.g. iPhone-16 or MacBook"
                        })
                    },
                    false,
                    Some("modal-wg-name-input"),
                ))
                .child(modal_validated_field(
                    store,
                    "wg_ip",
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "分配虚拟 IP"
                        } else {
                            "Assigned Virtual IP"
                        })
                    },
                    true,
                    None,
                    wg_ip,
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "必填，如 10.126.126.105/24"
                        } else {
                            "Required CIDR — e.g. 10.126.126.105/24"
                        })
                    },
                    true,
                    Some("modal-wg-ip-input"),
                ))
                .child(app_form_field(
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "ACL 安全分组"
                        } else {
                            "ACL Security Groups"
                        })
                    },
                    false,
                    None,
                    None::<SharedString>,
                    app_validated_input(
                        move || SharedString::from(wg_groups.get()),
                        move || {
                            SharedString::from(if store.language() == Language::ZhCn {
                                "选填，多个分组用逗号分隔，如 admin, mobile"
                            } else {
                                "Optional comma-separated groups, e.g. admin, mobile"
                            })
                        },
                        false,
                        false,
                        None::<SharedString>,
                        move |v| wg_groups.set(v),
                    )
                    .test_id("modal-wg-groups-input"),
                ))
        },
        Some(move || {
            modal_footer_pair(
                app_button(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    move || SharedString::from(store.t("action.cancel")),
                    move || store.close_modal(),
                ),
                app_button(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    move || SharedString::from(store.t("action.add_client")),
                    move || {
                        let _ = store.submit_add_wg_client(
                            instance_id,
                            &wg_name.get_untracked(),
                            &wg_ip.get_untracked(),
                            &wg_groups.get_untracked(),
                        );
                    },
                )
                .test_id("modal-wg-submit"),
            )
        }),
    )
}

fn render_wg_client_qr_modal(store: AppStore, instance_id: Uuid, client_name: String) -> View {
    let cname_lookup = client_name.clone();
    let client_memo = computed(move || {
        store
            .running_info(instance_id)
            .and_then(|i| i.vpn_portal)
            .and_then(|vp| vp.clients.into_iter().find(|c| c.name == cname_lookup))
    });

    let fname = format!("{client_name}.conf");
    let title = format!("WireGuard · {client_name}");
    let cname_qr_caption = client_name;

    adaptive_dialog(
        true,
        DialogSize::Sm,
        SharedString::from(title),
        None,
        move || store.close_modal(),
        move || {
            let has_qr = computed(move || {
                client_memo.with(|c| {
                    c.as_ref()
                        .is_some_and(|x| render_qr_svg(&x.client_config, 210).is_ok())
                })
            });
            let cname_cap = cname_qr_caption.clone();

            view()
                .test_id("modal-wg-qr-body")
                .w_full()
                .items_center()
                .gap_3()
                .child(when(has_qr, move || {
                    qr_code_view(
                        move || {
                            SharedString::from(
                                client_memo
                                    .with(|c| {
                                        c.as_ref().and_then(|x| {
                                            render_qr_svg(&x.client_config, 210).ok()
                                        })
                                    })
                                    .unwrap_or_default(),
                            )
                        },
                        200.0,
                        Some(SharedString::from(cname_cap.clone())),
                    )
                }))
                .child(when(
                    move || client_memo.with(|c| c.is_some()),
                    move || {
                        meta_chip(
                            move || {
                                SharedString::from(
                                    client_memo
                                        .with(|c| c.as_ref().map(|x| x.virtual_ip.clone()))
                                        .unwrap_or_default(),
                                )
                            },
                            true,
                        )
                    },
                ))
                .child(
                    inset_panel().p_2p5().child(
                        text(move || {
                            client_memo
                                .with(|c| c.as_ref().map(|x| x.client_config.clone()))
                                .unwrap_or_default()
                        })
                        .font_family(mono_font)
                        .text_size(px(font_size::MICRO))
                        .text_color(theme::muted_fg),
                    ),
                )
        },
        Some(move || {
            let fn2 = fname.clone();
            modal_footer_pair(
                app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    Icon::Download,
                    move || {
                        SharedString::from(if store.language() == Language::ZhCn {
                            "下载 .conf"
                        } else {
                            "Save .conf"
                        })
                    },
                    move || {
                        let conf_opt = client_memo
                            .with_untracked(|c| c.as_ref().map(|x| x.client_config.clone()));
                        if let Some(data) = conf_opt
                            && try_os().is_some()
                        {
                            let name = fn2.clone();
                            store.spawn_app(async move {
                                if let Ok(Some(path)) = file_dialog()
                                    .title("Save WireGuard Config")
                                    .file_name(name)
                                    .save_file()
                                    .await
                                {
                                    let _ = std::fs::write(path, data);
                                }
                            });
                        }
                    },
                ),
                app_button_icon(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    Icon::Copy,
                    move || SharedString::from(store.t("action.copy")),
                    move || {
                        if let Some(conf) = client_memo
                            .with_untracked(|c| c.as_ref().map(|x| x.client_config.clone()))
                        {
                            store.copy_text(
                                conf,
                                "copy-wg-qr",
                                store.t_untracked("toast.copied"),
                            );
                        }
                    },
                ),
            )
        }),
    )
}

fn modal_footer_pair(left: ButtonElement, right: ButtonElement) -> View {
    if theme::detect_device_form().is_phone() {
        view()
            .w_full()
            .flex_row()
            .items_center()
            .gap_2p5()
            .child(left.flex_1().h(px(42.0)).rounded(move || px(10.0)))
            .child(right.flex_1().h(px(42.0)).rounded(move || px(10.0)))
    } else {
        view()
            .flex_row()
            .items_center()
            .gap_2()
            .child(left)
            .child(right)
    }
}

#[allow(clippy::too_many_arguments)]
fn modal_validated_field(
    store: AppStore,
    field_key: &'static str,
    label: impl IntoReactive<SharedString>,
    required: bool,
    trailing: Option<AnyElement>,
    sig: Signal<String>,
    placeholder: impl IntoReactive<SharedString>,
    mono: bool,
    test_id: Option<&'static str>,
) -> View {
    let err_for_field = move || store.modal_field_error(field_key).map(SharedString::from);
    let err_for_input = move || store.modal_field_error(field_key).map(SharedString::from);
    let mut inp = app_validated_input(
        move || SharedString::from(sig.get()),
        placeholder,
        false,
        mono,
        err_for_input,
        move |v| {
            sig.set(v);
            store.clear_modal_field_error(field_key);
        },
    );
    if let Some(tid) = test_id {
        inp = inp.test_id(tid);
    }
    app_form_field(label, required, trailing, err_for_field, inp)
}
