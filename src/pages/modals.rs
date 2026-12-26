//! All application modals, Phone Bottom Sheets, Native Action Sheet, and Confirmation Dialogs
//! (`active_modal_overlay`), built 100% on `src/ui/overlays.rs` NSH `0.11.0` primitives.

use easytier_gui_core::{
    DhcpMode, Language, NetworkConfig, PeerConfig, ServiceOp, ShareOptions, VpnPortalClientConfig,
    community_shared_nodes, generate_random_secret, parse_toml, render_qr_svg,
};
use nsh_core::prelude::*;
use uuid::Uuid;

use crate::pages::networks::build_hero_menu_actions;
use crate::state::{AppStore, ImportTab, ModalKind, NewImportTab, ShareTab, ToastKind};
use crate::ui::{
    ButtonKind, ButtonSize, DeviceForm, DialogSize, Icon, SegmentOption, Tone, adaptive_dialog,
    app_button, app_button_icon, app_input, card, confirm_destructive_dialog, font_size,
    inset_panel, meta_chip, mono_font, phone_action_sheet, qr_code_view, segmented_control,
    status_pill, switch_row, theme,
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
}

/// Mounts the currently active modal / sheet / action sheet over the app shell.
///
/// Keyed strictly by [`ActiveModalSurface`] (`computed` + `PartialEq` + `untracked`) so switching
/// sub-tabs inside `NewImport` / `Share`, toggling `ShareOptions`, typing in modal inputs, or
/// receiving 1-second `runtime_infos` telemetry ticks **never** tears down or remounts the open
/// `dialog()` / `sheet()` surface or backdrop scrim!
pub fn active_modal_overlay(store: AppStore, _form: DeviceForm) -> View {
    // Persistent local form signals inside modal host
    let qc_name = signal(String::new());
    let qc_secret = signal(String::new());
    let qc_peer = signal("tcp://public.easytier.cn:11010".to_string());
    let qc_dhcp = signal(true);
    let qc_ipv4 = signal("10.126.126.10/24".to_string());

    let clip_text = signal(String::new());
    let clip_err: Signal<Option<String>> = signal(None);

    let cred_name = signal(String::new());
    let cred_secret = signal(String::new());
    let cred_peer = signal("tcp://public.easytier.cn:11010".to_string());

    let cfg_srv_url = signal(store.settings.get_untracked().config_server_url);

    let wg_name = signal("device-new".to_string());
    let wg_ip = signal("10.126.126.105/24".to_string());
    let wg_groups = signal(String::new());

    let svc_cfg_dir = signal("/etc/easytier/configs".to_string());
    let svc_rpc = signal("127.0.0.1:15888".to_string());
    let svc_log_dir = signal("/var/log/easytier".to_string());

    let rename_id_tracked: Signal<Option<Uuid>> = signal(None);
    let rename_input = signal(String::new());

    let active_surface = computed(move || {
        let surface = match store.active_modal.get() {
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
            ModalKind::DeleteConfirm { instance_id } => {
                ActiveModalSurface::DeleteConfirm(instance_id)
            }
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
        };
        (surface, store.language())
    });

    view().child(dynamic(move || {
        let (surface, lang) = active_surface.get();
        let is_zh = lang == Language::ZhCn;

        untracked(move || match surface {
            ActiveModalSurface::None => view().into_element(),

            ActiveModalSurface::NewImport => render_new_import_modal(
                store,
                is_zh,
                qc_name,
                qc_secret,
                qc_peer,
                qc_dhcp,
                qc_ipv4,
                clip_text,
                clip_err,
                cred_name,
                cred_secret,
                cred_peer,
                cfg_srv_url,
            )
            .into_element(),

            ActiveModalSurface::Share(instance_id) => {
                render_share_modal(store, instance_id, is_zh).into_element()
            }

            ActiveModalSurface::AddWgClient(instance_id) => {
                let suggested = store.next_wg_client_ip(instance_id);
                if wg_ip.get_untracked().is_empty() || wg_ip.get_untracked() == "10.126.126.105/24"
                {
                    wg_ip.set(suggested);
                }
                render_add_wg_client_modal(store, instance_id, is_zh, wg_name, wg_ip, wg_groups)
                    .into_element()
            }

            ActiveModalSurface::WgClientQr {
                instance_id,
                client_name,
            } => render_wg_client_qr_modal(store, instance_id, client_name, is_zh).into_element(),

            ActiveModalSurface::SwitchConfirm { from_id, to_id } => confirm_destructive_dialog(
                true,
                SharedString::from(if is_zh { "切换活动隧道？" } else { "Switch Active Tunnel?" }),
                SharedString::from(store.t("confirm.switch_high_impact")),
                SharedString::from(store.t("action.cancel")),
                SharedString::from(store.t("action.switch_tunnel")),
                move || store.active_modal.set(ModalKind::None),
                move || store.perform_tunnel_switch(from_id, to_id),
            )
            .into_element(),

            ActiveModalSurface::DeleteConfirm(instance_id) => {
                let name = store
                    .profile_by_id(instance_id)
                    .map(|p| p.label().to_string())
                    .unwrap_or_default();
                confirm_destructive_dialog(
                    true,
                    SharedString::from(if is_zh {
                        format!("删除“{name}”？")
                    } else {
                        format!("Delete “{name}”?")
                    }),
                    SharedString::from(store.t("confirm.delete_network.body")),
                    SharedString::from(store.t("action.cancel")),
                    SharedString::from(store.t("action.delete")),
                    move || store.active_modal.set(ModalKind::None),
                    move || store.delete_profile(instance_id),
                )
                .into_element()
            }

            ActiveModalSurface::SaveWhileRunning => adaptive_dialog(
                true,
                DialogSize::Sm,
                SharedString::from(if is_zh { "保存运行中的配置" } else { "Save Active Config" }),
                None,
                move || store.active_modal.set(ModalKind::None),
                move || {
                    text(store.t("confirm.save_while_running"))
                        .text_size(px(font_size::CONTROL))
                        .text_color(theme::muted_fg)
                },
                Some(move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(app_button(
                            ButtonKind::Ghost,
                            ButtonSize::Md,
                            SharedString::from(store.t("action.cancel")),
                            move || store.active_modal.set(ModalKind::None),
                        ))
                        .child(app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            SharedString::from(store.t("action.save_only")),
                            move || store.commit_editor_save(false),
                        ))
                        .child(app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            SharedString::from(store.t("action.save_and_reconnect")),
                            move || store.commit_editor_save(true),
                        ))
                }),
            )
            .into_element(),

            ActiveModalSurface::DiscardDraftConfirm => confirm_destructive_dialog(
                true,
                SharedString::from(if is_zh { "放弃未保存更改？" } else { "Discard Changes?" }),
                SharedString::from(store.t("confirm.discard_draft")),
                SharedString::from(store.t("action.keep_editing")),
                SharedString::from(store.t("action.discard")),
                move || store.active_modal.set(ModalKind::None),
                move || store.discard_editor_and_close(),
            )
            .into_element(),

            ActiveModalSurface::PhoneNetActions(instance_id) => {
                let Some(profile) = store.profile_by_id(instance_id) else {
                    return view().into_element();
                };
                let actions = build_hero_menu_actions(store, &profile, true);
                phone_action_sheet(
                    true,
                    SharedString::from(profile.label().to_string()),
                    actions,
                    SharedString::from(store.t("action.cancel")),
                    move || store.active_modal.set(ModalKind::None),
                )
                .into_element()
            }

            ActiveModalSurface::ServiceInstall => adaptive_dialog(
                true,
                DialogSize::Sm,
                SharedString::from(if is_zh {
                    "安装 EasyTier 系统服务"
                } else {
                    "Install EasyTier System Service"
                }),
                Some(SharedString::from(if is_zh {
                    "开机自启、后台常驻，消除每次连接弹系统密码框。"
                } else {
                    "Runs persistently in the background without repeated elevation prompts."
                })),
                move || store.active_modal.set(ModalKind::None),
                move || {
                    view()
                        .w_full()
                        .gap_3()
                        .child(labeled_input(
                            if is_zh { "配置目录" } else { "Config Directory" },
                            svc_cfg_dir,
                            "/etc/easytier/configs",
                            true,
                        ))
                        .child(labeled_input(
                            "RPC Portal",
                            svc_rpc,
                            "127.0.0.1:15888",
                            true,
                        ))
                        .child(labeled_input(
                            if is_zh { "日志目录" } else { "Log Directory" },
                            svc_log_dir,
                            "/var/log/easytier",
                            true,
                        ))
                },
                Some(move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            SharedString::from(store.t("action.cancel")),
                            move || store.active_modal.set(ModalKind::None),
                        ))
                        .child(app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            SharedString::from(if is_zh { "安装并启动" } else { "Install & Start" }),
                            move || {
                                store.run_service_op(ServiceOp::Install {
                                    config_dir: svc_cfg_dir.get_untracked(),
                                    rpc_portal: svc_rpc.get_untracked(),
                                    log_dir: svc_log_dir.get_untracked(),
                                });
                                store.active_modal.set(ModalKind::None);
                            },
                        ))
                }),
            )
            .into_element(),

            ActiveModalSurface::DesktopPrivilegePrompt(instance_id) => adaptive_dialog(
                true,
                DialogSize::Sm,
                SharedString::from(if is_zh {
                    "创建虚拟网卡需要系统权限"
                } else {
                    "Elevated Permission Required"
                }),
                None,
                move || store.active_modal.set(ModalKind::None),
                move || {
                    text(if is_zh {
                        "普通模式每次创建 TUN 虚拟网卡都需要管理员授权。推荐安装系统服务模式，一次授权长期免密。"
                    } else {
                        "Normal mode requires administrator privileges to create a TUN device. Installing System Service avoids repeated password prompts."
                    })
                    .text_size(px(font_size::CONTROL))
                    .text_color(theme::muted_fg)
                },
                Some(move || {
                    view()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            SharedString::from(if is_zh { "继续普通连接" } else { "Continue Normal" }),
                            move || {
                                store.active_modal.set(ModalKind::None);
                                store.connect_network(instance_id);
                            },
                        ))
                        .child(app_button(
                            ButtonKind::Primary,
                            ButtonSize::Md,
                            SharedString::from(if is_zh { "安装系统服务" } else { "Install Service" }),
                            move || store.active_modal.set(ModalKind::ServiceInstall),
                        ))
                }),
            )
            .into_element(),

            ActiveModalSurface::RenameProfile(id) => {
                if rename_id_tracked.get_untracked() != Some(id) {
                    let cur_label = store
                        .profile_by_id(id)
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
                        SharedString::from(if is_zh {
                            "重命名配置"
                        } else {
                            "Rename Profile"
                        }),
                        None,
                        move || {
                            rename_id_tracked.set(None);
                            store.active_modal.set(ModalKind::None);
                        },
                        move || {
                            view()
                                .test_id("rename-profile-body")
                                .w_full()
                                .child(labeled_input(
                                    if is_zh { "显示名称" } else { "Display Name" },
                                    rename_input,
                                    if is_zh { "家庭内网" } else { "Home Mesh" },
                                    false,
                                ))
                        },
                        Some(move || {
                            view()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .child(app_button(
                                    ButtonKind::Default,
                                    ButtonSize::Md,
                                    SharedString::from(store.t("action.cancel")),
                                    move || {
                                        rename_id_tracked.set(None);
                                        store.active_modal.set(ModalKind::None);
                                    },
                                ))
                                .child(app_button(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    SharedString::from(store.t("action.save")),
                                    move || {
                                        let next = rename_input.get_untracked();
                                        store.rename_profile(id, next);
                                        rename_id_tracked.set(None);
                                        store.active_modal.set(ModalKind::None);
                                    },
                                ))
                        }),
                    ))
                    .into_element()
            }

            ActiveModalSurface::OrphanRecovery => confirm_destructive_dialog(
                true,
                SharedString::from(if is_zh { "检测到残留 VPN 会话" } else { "Residual Session Detected" }),
                SharedString::from(store.t("err.recovery_fence")),
                SharedString::from(store.t("action.cancel")),
                SharedString::from(store.t("action.cleanup_recover")),
                move || store.active_modal.set(ModalKind::None),
                move || store.clear_orphan_recovery_fence(),
            )
            .into_element(),
        })
    }))
}

// ============================================================================
// 1. New & 7-Way Import Modal (`DialogSize::Md` / Bottom Sheet)
// ============================================================================

#[allow(clippy::too_many_arguments)]
fn render_new_import_modal(
    store: AppStore,
    is_zh: bool,
    qc_name: Signal<String>,
    qc_secret: Signal<String>,
    qc_peer: Signal<String>,
    qc_dhcp: Signal<bool>,
    qc_ipv4: Signal<String>,
    clip_text: Signal<String>,
    clip_err: Signal<Option<String>>,
    cred_name: Signal<String>,
    cred_secret: Signal<String>,
    cred_peer: Signal<String>,
    cfg_srv_url: Signal<String>,
) -> View {
    let active_tab = computed(move || match store.active_modal.get() {
        ModalKind::NewImport { tab } => tab,
        _ => ImportTab::QuickCreate,
    });

    let options = vec![
        SegmentOption::new("quick", if is_zh { "新建网络" } else { "New" }),
        SegmentOption::new("public", if is_zh { "共享节点" } else { "Public" }),
        SegmentOption::new("clip", if is_zh { "剪贴板/文件" } else { "Import" }),
        SegmentOption::new("cred", if is_zh { "临时凭证" } else { "Token" }),
        SegmentOption::new("server", "Web"),
    ];

    adaptive_dialog(
        true,
        DialogSize::Md,
        SharedString::from(store.t("action.new_import")),
        Some(SharedString::from(if is_zh {
            "新建虚拟网络，或通过社区节点、链接、TOML 文件与临时凭证快速加入"
        } else {
            "Create a new mesh or join via community nodes, URI, TOML file, or token"
        })),
        move || store.active_modal.set(ModalKind::None),
        move || {
            let tabs_bar = segmented_control(
                options.clone(),
                move || {
                    SharedString::from(match NewImportTab::from(active_tab.get()) {
                        NewImportTab::Blank => "quick",
                        NewImportTab::SharedNodes => "public",
                        NewImportTab::ClipboardOrFile => "clip",
                        NewImportTab::TempCredential => "cred",
                        NewImportTab::ConfigServer => "server",
                    })
                },
                true,
                move |next| {
                    let next_tab = match next.as_str() {
                        "public" => NewImportTab::SharedNodes,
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
                untracked(move || {
                    (match tab {
                ImportTab::QuickCreate => view()
                    .test_id("modal-new-import-quick")
                    .w_full()
                    .gap_3()
                    .child(labeled_input(
                        if is_zh { "网络名称 *" } else { "Network Name *" },
                        qc_name,
                        "my-mesh-network",
                        false,
                    ))
                    .child(
                        view()
                            .w_full()
                            .gap_1()
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        text(if is_zh { "网络密钥" } else { "Network Secret" })
                                            .text_size(px(font_size::CAPTION))
                                            .text_color(theme::muted_fg),
                                    )
                                    .child(app_button(
                                        ButtonKind::Ghost,
                                        ButtonSize::Xs,
                                        SharedString::from(if is_zh { "随机生成" } else { "Generate" }),
                                        move || qc_secret.set(generate_random_secret(16)),
                                    )),
                            )
                            .child(
                                app_input(
                                    move || SharedString::from(qc_secret.get()),
                                    SharedString::from("optional-shared-secret"),
                                    false,
                                    true,
                                    move |v| qc_secret.set(v),
                                )
                                .test_id("modal-new-import-secret-input"),
                            ),
                    )
                    .child(labeled_input(
                        if is_zh { "初始节点 URI" } else { "Initial Peer URI" },
                        qc_peer,
                        "tcp://public.easytier.cn:11010",
                        true,
                    ))
                    .child(
                        switch_row(
                            SharedString::from(if is_zh {
                                "自动分配虚拟 IP (DHCP)"
                            } else {
                                "Auto-Assign Virtual IP (DHCP)"
                            }),
                            None,
                            move || qc_dhcp.get(),
                            false,
                            move |on| qc_dhcp.set(on),
                        )
                        .test_id("modal-new-import-dhcp-row"),
                    )
                    .child(when(
                        move || !qc_dhcp.get(),
                        move || {
                            labeled_input(
                                if is_zh { "静态虚拟 IPv4" } else { "Static Virtual IPv4" },
                                qc_ipv4,
                                "10.126.126.10/24",
                                true,
                            )
                        },
                    )),

                ImportTab::PublicNodes => {
                    let mut list = view()
                        .test_id("modal-new-import-public")
                        .w_full()
                        .gap_2();
                    for node in community_shared_nodes() {
                        let uri = node.uri.clone();
                        let relay_lbl = if node.allows_relay {
                            if is_zh { "可转发" } else { "Relay" }
                        } else if is_zh {
                            "仅打洞"
                        } else {
                            "STUN"
                        };
                        list = list.child(
                            card().p_3().flex_row().items_center().justify_between().gap_2().child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_0p5()
                                    .child(
                                        view()
                                            .flex_row()
                                            .items_center()
                                            .gap_1p5()
                                            .child(
                                                text(node.name)
                                                    .number_of_lines(1)
                                                    .text_size(px(font_size::CONTROL))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(theme::fg),
                                            )
                                            .child(status_pill(
                                                if node.allows_relay {
                                                    Tone::Connected
                                                } else {
                                                    Tone::Info
                                                },
                                                SharedString::from(relay_lbl),
                                                false,
                                            )),
                                    )
                                    .child(
                                        text(format!(
                                            "{} · {} · {}%",
                                            node.uri, node.region, node.load_percent
                                        ))
                                        .font_family(mono_font)
                                        .text_size(px(font_size::MICRO))
                                        .text_color(theme::muted_fg),
                                    ),
                            ).child(app_button(
                                ButtonKind::Default,
                                ButtonSize::Xs,
                                SharedString::from(if is_zh { "选用" } else { "Use" }),
                                move || {
                                    qc_peer.set(uri.clone());
                                    store.open_new_import_tab(NewImportTab::Blank);
                                },
                            )),
                        );
                    }
                    list
                }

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
                                SharedString::from(store.t("action.paste_clipboard")),
                                move || {
                                    if try_os().is_some() {
                                        store.spawn_app(async move {
                                            let txt = clipboard_text().await;
                                            if !txt.trim().is_empty() {
                                                clip_text.set(txt);
                                                clip_err.set(None);
                                            }
                                        });
                                    }
                                },
                            ))
                            .child(app_button_icon(
                                ButtonKind::Default,
                                ButtonSize::Sm,
                                Icon::Upload,
                                SharedString::from(if is_zh {
                                    "导入 .toml 文件"
                                } else {
                                    "Import .toml File"
                                }),
                                move || {
                                    if try_os().is_some() {
                                        let is_desktop = theme::detect_device_form().is_desktop();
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
                                                    clip_err.set(None);
                                                }
                                            } else {
                                                let req = nsh_core::picker::FilePickRequest::default()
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
                                                    clip_err.set(None);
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
                                SharedString::from(store.t("action.scan_qr")),
                                move || store.request_qr_scan(),
                            )),
                    )
                    .child(
                        app_input(
                            move || SharedString::from(clip_text.get()),
                            SharedString::from(if is_zh {
                                "粘贴 easytier:// URI、TOML、easytier-core 命令或 DERP JSON…"
                            } else {
                                "Paste easytier:// URI, TOML, easytier-core CLI, or DERP JSON…"
                            }),
                            false,
                            true,
                            move |v| {
                                clip_text.set(v);
                                clip_err.set(None);
                            },
                        )
                        .test_id("modal-new-import-clip-input"),
                    )
                    .child(dynamic(move || {
                        let raw = clip_text.get();
                        let detected = (!raw.trim().is_empty())
                            .then(|| store.parse_import_text(&raw).ok())
                            .flatten();
                        let err = clip_err.get();

                        let mut feedback = view().w_full().gap_1p5();
                        if let Some(payload) = detected {
                            feedback = feedback.child(
                                status_pill(
                                    Tone::Connected,
                                    SharedString::from(format!("Detected: {}", payload.summary)),
                                    true,
                                )
                                .test_id("modal-new-import-detected"),
                            );
                        }
                        if let Some(err_msg) = err {
                            feedback = feedback.child(
                                text(err_msg)
                                    .test_id("modal-new-import-clip-err")
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::status_error),
                            );
                        }
                        feedback.into_element()
                    })),

                ImportTab::TempCredential => view()
                    .test_id("modal-new-import-cred")
                    .w_full()
                    .gap_3()
                    .child(labeled_input(
                        if is_zh { "网络名称 *" } else { "Network Name *" },
                        cred_name,
                        "guest-mesh",
                        false,
                    ))
                    .child(labeled_input(
                        if is_zh { "临时凭证密钥 (Base64) *" } else { "Credential Secret (Base64) *" },
                        cred_secret,
                        "base64-private-key",
                        true,
                    ))
                    .child(labeled_input(
                        if is_zh { "初始节点地址" } else { "Initial Peer URI" },
                        cred_peer,
                        "tcp://public.easytier.cn:11010",
                        true,
                    )),

                ImportTab::ConfigServer => view()
                    .test_id("modal-new-import-server")
                    .w_full()
                    .gap_3()
                    .child(labeled_input(
                        if is_zh {
                            "Web 控制台 Config Server 地址"
                        } else {
                            "Web Console Config Server URL"
                        },
                        cfg_srv_url,
                        "udp://config-server.easytier.cn:22020/username",
                        true,
                    ))
                    .child(
                        text(if is_zh {
                            "连接后可从 EasyTier Web 控制台远程集中下发与管理本机网络配置。"
                        } else {
                            "Connect to manage and sync network profiles remotely from EasyTier Web Console."
                        })
                        .text_size(px(font_size::CAPTION))
                        .text_color(theme::muted_fg),
                    ),
                    })
                    .into_element()
                })
            });

            view().w_full().gap_3p5().child(tabs_bar).child(tab_body)
        },
        Some(move || {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(app_button(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    SharedString::from(store.t("action.cancel")),
                    move || store.active_modal.set(ModalKind::None),
                ))
                .child(app_button(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    move || {
                        let lbl = match active_tab.get() {
                            ImportTab::QuickCreate => store.t("action.save_and_connect"),
                            ImportTab::PublicNodes => if is_zh { "继续" } else { "Continue" },
                            ImportTab::Clipboard => store.t("action.import"),
                            ImportTab::TempCredential => {
                                if is_zh { "使用凭证加入" } else { "Join via Token" }
                            }
                            ImportTab::ConfigServer => {
                                if is_zh { "连接控制台" } else { "Connect Server" }
                            }
                        };
                        SharedString::from(lbl)
                    },
                    move || match active_tab.get_untracked() {
                        ImportTab::QuickCreate => {
                            let name = qc_name.get_untracked();
                            if name.trim().is_empty() {
                                store.show_toast(
                                    "new-empty",
                                    ToastKind::Warn,
                                    if is_zh {
                                        "请填写网络名称"
                                    } else {
                                        "Please enter a network name"
                                    },
                                );
                                return;
                            }
                            let mut cfg = NetworkConfig::new_blank(name.trim());
                            let sec = qc_secret.get_untracked();
                            cfg.network_secret = Some(sec);
                            let peer = qc_peer.get_untracked();
                            cfg.peers = if peer.trim().is_empty() {
                                Vec::new()
                            } else {
                                vec![PeerConfig::new(peer.trim())]
                            };
                            if qc_dhcp.get_untracked() {
                                cfg.dhcp = DhcpMode::Enabled;
                                cfg.ipv4 = None;
                            } else {
                                cfg.dhcp = DhcpMode::Disabled;
                                cfg.ipv4 = Some(qc_ipv4.get_untracked());
                            }
                            store.create_profile(cfg, true);
                        }
                        ImportTab::PublicNodes => {
                            store.open_new_import_tab(NewImportTab::Blank);
                        }
                        ImportTab::Clipboard => {
                            let raw = clip_text.get_untracked();
                            match store.parse_import_text(&raw) {
                                Ok(payload) => {
                                    if let Some(cfg) = payload.config {
                                        store.create_profile(cfg, false);
                                    } else if !payload.derp_uris.is_empty() {
                                        let mut cfg = NetworkConfig::new_blank("derp-imported");
                                        cfg.peers = payload
                                            .derp_uris
                                            .into_iter()
                                            .map(PeerConfig::new)
                                            .collect();
                                        store.create_profile(cfg, false);
                                    }
                                }
                                Err(e) => {
                                    if let Ok((cfg, _)) = parse_toml(&raw) {
                                        store.create_profile(cfg, false);
                                    } else {
                                        clip_err.set(Some(e));
                                    }
                                }
                            }
                        }
                        ImportTab::TempCredential => {
                            let name = cred_name.get_untracked();
                            let sec = cred_secret.get_untracked();
                            if name.trim().is_empty() || sec.trim().is_empty() {
                                store.show_toast(
                                    "cred-empty",
                                    ToastKind::Warn,
                                    if is_zh {
                                        "请填写网络名称与临时凭证密钥"
                                    } else {
                                        "Please enter network name and credential secret"
                                    },
                                );
                                return;
                            }
                            let peer = cred_peer.get_untracked();
                            let peers = if peer.trim().is_empty() {
                                Vec::new()
                            } else {
                                vec![peer.trim().to_string()]
                            };
                            let cfg = NetworkConfig::new_temp_credential(name.trim(), sec.trim(), peers);
                            store.create_profile(cfg, true);
                        }
                        ImportTab::ConfigServer => {
                            let url = cfg_srv_url.get_untracked();
                            store.connect_config_server(url);
                            store.active_modal.set(ModalKind::None);
                            store.show_toast(
                                "cfg-srv",
                                ToastKind::Success,
                                if is_zh {
                                    "已更新 Web 控制台地址"
                                } else {
                                    "Updated Web Console URL"
                                },
                            );
                        }
                    },
                ))
        }),
    )
}

// ============================================================================
// 2. 4-Way Share Modal (Default-ON Strip Device-Local + QR / URI / TOML / CLI)
// ============================================================================

fn render_share_modal(
    store: AppStore,
    instance_id: Uuid,
    is_zh: bool,
) -> View {
    let profile_name = store
        .profile_by_id(instance_id)
        .map(|p| p.label().to_string())
        .unwrap_or_default();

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
        SharedString::from(format!("{} · {profile_name}", store.t("action.share"))),
        None,
        move || store.active_modal.set(ModalKind::None),
        move || {
            let strip_toggle = switch_row(
                SharedString::from(if is_zh {
                    "剥离本机专有字段（推荐）"
                } else {
                    "Strip Device-Local Fields (Recommended)"
                }),
                Some(SharedString::from(if is_zh {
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
                    SegmentOption::new("qr", if is_zh { "二维码 QR" } else { "QR Code" }),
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
            let copied_lbl = store.t("toast.copied").to_string();
            let fname = format!("{profile_name}.toml");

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

            let mut footer = view().flex_row().items_center().flex_wrap().gap_2();
            if store.platform_caps.supports_knock_share {
                footer = footer.child(app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    Icon::Share,
                    SharedString::from(store.t("action.knock_share")),
                    move || {
                        if let Some(payload) = current_copy_payload() {
                            store.trigger_knock_share(payload);
                        }
                    },
                ));
            }
            footer
                .child(app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    Icon::Download,
                    SharedString::from(if is_zh { "导出 .toml" } else { "Export .toml" }),
                    move || {
                        let export_toml =
                            artifacts.with_untracked(|a| a.as_ref().map(|art| art.toml.clone()));
                        if let Some(data) = export_toml
                            && try_os().is_some()
                        {
                            let name = fname.clone();
                            store.spawn_app(async move {
                                if let Ok(Some(path)) = file_dialog()
                                    .title("Export EasyTier TOML")
                                    .file_name(name)
                                    .save_file()
                                    .await
                                {
                                    let _ = std::fs::write(path, data);
                                }
                            });
                        }
                    },
                ))
                .child(app_button_icon(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    Icon::Copy,
                    SharedString::from(store.t("action.copy")),
                    move || {
                        if let Some(txt) = current_copy_payload() {
                            store.copy_text(txt, "copy-share", copied_lbl.clone());
                        }
                    },
                ))
        }),
    )
}

// ============================================================================
// 3. WireGuard Add Client & Client QR Modals (`DialogSize::Sm`)
// ============================================================================

fn render_add_wg_client_modal(
    store: AppStore,
    instance_id: Uuid,
    is_zh: bool,
    wg_name: Signal<String>,
    wg_ip: Signal<String>,
    wg_groups: Signal<String>,
) -> View {
    adaptive_dialog(
        true,
        DialogSize::Sm,
        SharedString::from(store.t("action.add_client")),
        None,
        move || store.active_modal.set(ModalKind::None),
        move || {
            view()
                .test_id("modal-add-wg-body")
                .w_full()
                .gap_3()
                .child(labeled_input(
                    if is_zh { "设备名称 *" } else { "Device Name *" },
                    wg_name,
                    "iphone-16-pro",
                    false,
                ))
                .child(labeled_input(
                    if is_zh { "分配虚拟 IP *" } else { "Assigned Virtual IP *" },
                    wg_ip,
                    "10.126.126.105/24",
                    true,
                ))
                .child(labeled_input(
                    if is_zh {
                        "ACL 分组（逗号分隔，可选）"
                    } else {
                        "ACL Groups (comma-separated, optional)"
                    },
                    wg_groups,
                    "admin, mobile",
                    false,
                ))
        },
        Some(move || {
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(app_button(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    SharedString::from(store.t("action.cancel")),
                    move || store.active_modal.set(ModalKind::None),
                ))
                .child(app_button(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    SharedString::from(store.t("action.add_client")),
                    move || {
                        let name = wg_name.get_untracked().trim().to_string();
                        let ip = wg_ip.get_untracked().trim().to_string();
                        if name.is_empty() || ip.is_empty() {
                            store.show_toast(
                                "wg-invalid",
                                ToastKind::Warn,
                                if is_zh {
                                    "请填写设备名称与虚拟 IP"
                                } else {
                                    "Please enter device name and virtual IP"
                                },
                            );
                            return;
                        }
                        let groups = wg_groups
                            .get_untracked()
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        store.add_wg_client(
                            instance_id,
                            VpnPortalClientConfig {
                                name,
                                virtual_ip: ip,
                                groups,
                            },
                        );
                    },
                ))
        }),
    )
}

fn render_wg_client_qr_modal(
    store: AppStore,
    instance_id: Uuid,
    client_name: String,
    is_zh: bool,
) -> View {
    let client = store
        .running_info(instance_id)
        .and_then(|i| i.vpn_portal)
        .and_then(|vp| vp.clients.into_iter().find(|c| c.name == client_name));

    let conf_text = client
        .as_ref()
        .map(|c| c.client_config.clone())
        .unwrap_or_default();
    let qr_svg = render_qr_svg(&conf_text, 210).ok();
    let conf_for_copy = conf_text.clone();
    let conf_for_save = conf_text.clone();
    let fname = format!("{client_name}.conf");
    let title = format!("WireGuard · {client_name}");

    adaptive_dialog(
        true,
        DialogSize::Sm,
        SharedString::from(title),
        None,
        move || store.active_modal.set(ModalKind::None),
        move || {
            let mut body = view()
                .test_id("modal-wg-qr-body")
                .w_full()
                .items_center()
                .gap_3();
            if let Some(ref svg_str) = qr_svg {
                body = body.child(qr_code_view(
                    SharedString::from(svg_str.clone()),
                    200.0,
                    Some(SharedString::from(client_name.clone())),
                ));
            }
            if let Some(ref c) = client {
                body = body.child(
                    view()
                        .flex_row()
                        .items_center()
                        .gap_1p5()
                        .child(meta_chip(SharedString::from(c.virtual_ip.clone()), true)),
                );
            }
            body.child(
                inset_panel().p_2p5().child(
                    text(conf_text.clone())
                        .font_family(mono_font)
                        .text_size(px(font_size::MICRO))
                        .text_color(theme::muted_fg),
                ),
            )
        },
        Some(move || {
            let copied = store.t("toast.copied").to_string();
            let c1 = conf_for_copy.clone();
            let c2 = conf_for_save.clone();
            let fn2 = fname.clone();
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(app_button_icon(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    Icon::Download,
                    SharedString::from(if is_zh { "下载 .conf" } else { "Save .conf" }),
                    move || {
                        if try_os().is_some() {
                            let data = c2.clone();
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
                ))
                .child(app_button_icon(
                    ButtonKind::Primary,
                    ButtonSize::Md,
                    Icon::Copy,
                    SharedString::from(store.t("action.copy")),
                    move || store.copy_text(c1.clone(), "copy-wg-qr", copied.clone()),
                ))
        }),
    )
}

fn labeled_input(
    label: &str,
    sig: Signal<String>,
    placeholder: &str,
    mono: bool,
) -> View {
    view()
        .w_full()
        .gap_1()
        .child(
            text(label.to_string())
                .text_size(px(font_size::CAPTION))
                .text_color(theme::muted_fg),
        )
        .child(app_input(
            move || SharedString::from(sig.get()),
            SharedString::from(placeholder.to_string()),
            false,
            mono,
            move |v| sig.set(v),
        ))
}
