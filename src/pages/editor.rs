//! Configuration Editor across Desktop, Pad, and Mobile-Native Phone (`Flow C`).
//!
//! - **Desktop / Pad (`form != DeviceForm::Phone`)**: 5 horizontal tabs (`Basic`, `Routing`,
//!   `Transport`, `Forwards & ACL`, `TOML`) using **NSH `app_checkbox`** (deferred-save semantics,
//!   zero Switches inside Desktop/Pad config forms), optional wide-screen side-by-side live TOML
//!   `nsh_base::editor` preview, positive-framed EasyTier `v2.7.2` flags (zero double negatives),
//!   `${ENV}` read-only banner + input locking, and tap-accessible `?` `help_popover_trigger`.
//! - **Phone (`form == DeviceForm::Phone`)**: Pure Mobile-Native Inset Grouped form with `12pt`
//!   Section Footer captions and drill-down rows pushing [`phone_editor_subpage`] onto `NavStack`.

use easytier_gui_core::{
    AclAction, AclChain, AclChainType, AclConfig, AclGroupDeclaration, AclIntentRule, AclProtocol,
    AuthMode, CompressionAlgo, DEFAULT_COEXISTENCE_SOCKS5_URI, DhcpMode, DnsConfig, DnsRecord,
    DnsRecordType, DnsZoneConfig, EncryptionAlgorithm, Language, P2pMode, PeerConfig,
    PortForwardConfig, PortForwardProto, ProxyNetworkConfig, ValidationSeverity,
    disable_vpn_coexistence_mode, enable_vpn_coexistence_mode, generate_random_secret,
    generate_x25519_keypair, is_vpn_coexistence_mode, parse_derp_map_json,
};
use nsh_base::{SelectItem, editor as code_editor};
use nsh_core::{element::desktop::title_bar as title_bar_insets, prelude::*};

use crate::state::{AppStore, EditorTab, ModalKind, PhoneEditorPage, PhoneRoute, ToastKind};
use crate::ui::theme::{
    self, DeviceForm, Elevated, Elevation, Tone, font_size, mono_font, radius, space,
};
use crate::ui::{
    ButtonKind, ButtonSize, Icon, SegmentOption, alert_banner, app_button, app_button_icon,
    app_checkbox, app_form_field, app_input, app_select, app_validated_input, card, hairline,
    help_popover_trigger, icon_button, inset_disclosure_row_validated, inset_group, meta_chip,
    mobile_card, nsh_pill_tabs, section_head, segmented_control, status_pill, switch_row,
};

/// Main Configuration Editor entry point across Desktop, Pad, and Phone.
pub fn editor_page(store: AppStore, form: DeviceForm) -> AnyElement {
    if form == DeviceForm::Phone {
        return phone_editor_root(store);
    }
    desktop_pad_editor(store, form)
}

/// Focused single-task Phone sub-page pushed from [`editor_page`] onto `NavStack`.
pub fn phone_editor_subpage(store: AppStore, sub: PhoneEditorPage) -> AnyElement {
    let body = match sub {
        PhoneEditorPage::Root => return phone_editor_root(store),
        PhoneEditorPage::Peers => peers_section(store, true),
        PhoneEditorPage::Routing => routing_section(store, true),
        PhoneEditorPage::Transport => transport_section(store, true),
        PhoneEditorPage::ForwardsAcl => forwards_acl_section(store, true),
        PhoneEditorPage::Toml => toml_section(store, true),
    };

    scroll()
        .flex_1()
        .w_full()
        .bg(theme::mobile_bg)
        .child(
            view()
                .w_full()
                .p(px(space::PAGE_PHONE))
                .pb(move || px(safe_area().bottom.0 + 28.0))
                .gap(px(18.0))
                .child(readonly_env_banner(store))
                .child(body),
        )
        .into_element()
}

// ============================================================================
// Desktop / Pad Single-Sidebar Connection Config Editor + Opt-In TOML Split
// ============================================================================

fn desktop_pad_editor(store: AppStore, form: DeviceForm) -> AnyElement {
    let is_desktop = form == DeviceForm::Desktop;
    let pad_x = if is_desktop {
        space::PAGE_DESKTOP
    } else {
        space::PAGE_PAD
    };

    let header = view()
        .test_id("editor-header")
        .w_full()
        .min_h(move || {
            px(if is_desktop {
                title_bar_insets().top.0.max(44.0)
            } else {
                44.0
            })
        })
        .pl(px(pad_x))
        .pr(move || {
            px(if is_desktop {
                title_bar_insets().right.0 + pad_x
            } else {
                pad_x
            })
        })
        .py(px(6.0))
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .border_b_1()
        .border_color(theme::surface_line)
        .window_drag(is_desktop)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .window_drag(false)
                .child(app_button_icon(
                    ButtonKind::Ghost,
                    ButtonSize::Sm,
                    Icon::ChevronLeft,
                    "返回",
                    move || store.request_close_editor(),
                ))
                .child(
                    text(move || {
                        let name = store
                            .editor_draft
                            .get()
                            .map(|d| d.label().to_string())
                            .unwrap_or_else(|| store.t("action.edit_config").to_string());
                        SharedString::from(name)
                    })
                    .text_size(px(15.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::fg),
                )
                .child(when(
                    move || store.editor_dirty.get(),
                    move || status_pill(Tone::Warn, "未保存", true),
                ))
                .child(when(
                    move || {
                        store
                            .editor_draft
                            .get()
                            .is_some_and(|d| d.permission.is_read_only())
                    },
                    move || status_pill(Tone::Info, "${ENV} 只读", false),
                )),
        )
        .child(
            view()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .window_drag(false)
                .child(when(
                    move || is_desktop && store.editor_tab.get() != EditorTab::Toml,
                    move || {
                        app_button_icon(
                            ButtonKind::Default,
                            ButtonSize::Sm,
                            Icon::FileCode,
                            move || SharedString::from(store.t("editor.split_toml")),
                            move || store.editor_toml_split.update(|v| *v = !*v),
                        )
                        .test_id("editor-toml-toggle")
                    },
                ))
                .child(when(
                    move || {
                        store.editor_draft.get().is_some_and(|d| {
                            !d.permission.is_read_only()
                                && store.connection_state(d.instance_id).is_connected()
                        })
                    },
                    move || {
                        app_button(
                            ButtonKind::Default,
                            ButtonSize::Md,
                            move || SharedString::from(store.t("action.save_only")),
                            move || attempt_desktop_commit_save(store, false),
                        )
                    },
                ))
                .child(app_button(
                    ButtonKind::Default,
                    ButtonSize::Md,
                    move || SharedString::from(store.t("action.cancel")),
                    move || store.request_close_editor(),
                ))
                .child({
                    let save_mode = computed(move || {
                        let (ro, id_opt) = store
                            .editor_draft
                            .with(|d| {
                                (
                                    d.as_ref().is_some_and(|c| c.permission.is_read_only()),
                                    d.as_ref().map(|c| c.instance_id),
                                )
                            });
                        let is_running =
                            id_opt.is_some_and(|id| store.connection_state(id).is_connected());
                        (ro, is_running)
                    });
                    dynamic(move || {
                        let (ro, is_running) = save_mode.get();
                        untracked(move || {
                            if ro {
                                app_button_icon(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    Icon::Copy,
                                    move || SharedString::from(store.t("action.save_copy")),
                                    move || {
                                        if let Some(id) = store
                                            .editor_draft
                                            .get_untracked()
                                            .map(|d| d.instance_id)
                                            && let Some(new_id) = store.duplicate_profile(id)
                                        {
                                            store.open_editor(new_id, false);
                                        }
                                    },
                                )
                                .test_id("editor-save-btn")
                                .into_element()
                            } else if is_running {
                                app_button_icon(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    Icon::Save,
                                    move || {
                                        SharedString::from(store.t("action.save_and_reconnect"))
                                    },
                                    move || attempt_desktop_commit_save(store, true),
                                )
                                .test_id("editor-save-btn")
                                .into_element()
                            } else {
                                app_button_icon(
                                    ButtonKind::Primary,
                                    ButtonSize::Md,
                                    Icon::Save,
                                    move || SharedString::from(store.t("action.save")),
                                    move || store.request_save_editor(),
                                )
                                .test_id("editor-save-btn")
                                .into_element()
                            }
                        })
                    })
                }),
        );

    let pill_tabs = nsh_pill_tabs(
        vec![
            SegmentOption::new("basic", move || {
                SharedString::from(store.t("editor.tab.basic"))
            })
            .with_error(move || store.editor_tab_has_errors(EditorTab::Basic)),
            SegmentOption::new("routing", move || {
                SharedString::from(store.t("editor.tab.routing"))
            })
            .with_error(move || store.editor_tab_has_errors(EditorTab::Routing)),
            SegmentOption::new("transport", move || {
                SharedString::from(store.t("editor.tab.transport"))
            })
            .with_error(move || store.editor_tab_has_errors(EditorTab::Transport)),
            SegmentOption::new("forwards", move || {
                SharedString::from(store.t("editor.tab.forwards_acl"))
            })
            .with_error(move || store.editor_tab_has_errors(EditorTab::ForwardsAcl)),
            SegmentOption::new("toml", move || {
                SharedString::from(store.t("editor.tab.toml"))
            })
            .with_error(move || {
                store.editor_toml_error.get().is_some()
                    || store.editor_tab_has_errors(EditorTab::Toml)
            }),
        ],
        move || {
            SharedString::from(match store.editor_tab.get() {
                EditorTab::Basic => "basic",
                EditorTab::Routing => "routing",
                EditorTab::Transport => "transport",
                EditorTab::ForwardsAcl => "forwards",
                EditorTab::Toml => "toml",
            })
        },
        move |sel| {
            let next = match sel.as_ref() {
                "routing" => EditorTab::Routing,
                "transport" => EditorTab::Transport,
                "forwards" => EditorTab::ForwardsAcl,
                "toml" => EditorTab::Toml,
                _ => EditorTab::Basic,
            };
            if store.editor_tab.get_untracked() == EditorTab::Toml
                && next != EditorTab::Toml
                && store.editor_toml_error.get_untracked().is_some()
            {
                store.show_toast("toml-block", ToastKind::Warn, "请先修复 TOML 语法错误后再切回表单");
                return;
            }
            store.editor_tab.set(next);
        },
    )
    .test_id("editor-pill-tabs");

    let main_form = scroll()
        .flex_1()
        .w_full()
        .child(
            view()
                .w_full()
                .items_center()
                .px(px(pad_x))
                .py(px(18.0))
                .pb(px(36.0))
                .child(
                    view()
                        .w_full()
                        .max_w(px(680.0))
                        .gap(px(18.0))
                        .child(view().w_full().items_center().child(pill_tabs))
                        .child(readonly_env_banner(store))
                        .child(validation_banner(store))
                        .child(dynamic(move || {
                            let tab = store.editor_tab.get();
                            untracked(move || match tab {
                                EditorTab::Basic => basic_section(store, false),
                                EditorTab::Routing => routing_section(store, false),
                                EditorTab::Transport => transport_section(store, false),
                                EditorTab::ForwardsAcl => forwards_acl_section(store, false),
                                EditorTab::Toml => toml_section(store, false),
                            })
                        })),
                ),
        );

    let split_toml_drawer = when(
        move || {
            is_desktop
                && store.editor_toml_split.get()
                && store.editor_tab.get() != EditorTab::Toml
        },
        move || {
            view()
                .test_id("editor-toml-split-pane")
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .z_index(40)
                .w(px(384.0))
                .bg(theme::popover)
                .border_l_1()
                .border_color(theme::border)
                .surface_elevation(Elevation::Modal)
                .child(
                    view()
                        .w_full()
                        .h(px(40.0))
                        .px_3p5()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(
                            text("TOML 实时预览")
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme::fg),
                        )
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1p5()
                                .child(app_button_icon(
                                    ButtonKind::Ghost,
                                    ButtonSize::Xs,
                                    Icon::Copy,
                                    "复制",
                                    move || {
                                        store.copy_text(
                                            store.editor_toml_text.get_untracked(),
                                            "copy-toml",
                                            "已复制 TOML 配置",
                                        );
                                    },
                                ))
                                .child(
                                    icon_button(
                                        Icon::Close,
                                        ButtonKind::Ghost,
                                        true,
                                        SharedString::from("Close TOML preview"),
                                        move || store.editor_toml_split.set(false),
                                    )
                                    .test_id("editor-toml-split-close"),
                                ),
                        ),
                )
                .child(hairline())
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .w_full()
                        .p(px(12.0))
                        .child(toml_editor_widget(store, true, 540.0)),
                )
        },
    );

    view()
        .test_id("desktop-editor-view")
        .flex_1()
        .w_full()
        .h_full()
        .bg(theme::bg)
        .child(header)
        .child(
            view()
                .test_id("desktop-editor-body")
                .relative()
                .flex_1()
                .w_full()
                .min_h(px(0.0))
                .child(main_form)
                .child(split_toml_drawer),
        )
        .into_element()
}

// ============================================================================
// Mobile-Native Phone Root Editor (Inset Grouped + Drill-Down NavStack)
// ============================================================================

fn phone_editor_root(store: AppStore) -> AnyElement {
    let is_ro = move || {
        store
            .editor_draft
            .get()
            .is_some_and(|d| d.permission.is_read_only())
    };
    let dhcp_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.dhcp.is_enabled())
            .unwrap_or(true)
    };
    let ipv6_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.flags.enable_ipv6)
            .unwrap_or(true)
    };
    let is_temp_cred = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.auth_mode == AuthMode::TempCredential)
            .unwrap_or(false)
    };
    let current_id = move || {
        store
            .editor_draft
            .get_untracked()
            .map(|d| d.instance_id)
            .or_else(|| store.selected_id.get_untracked())
    };

    // Native translucent top navigation bar (`取消` / title / `保存` or `另存为副本`)
    let phone_header = view()
        .test_id("phone-editor-header")
        .w_full()
        .flex_shrink_0()
        .pt(move || px(safe_area().top.0 + 6.0))
        .pb(px(8.0))
        .pl(move || px(safe_area().left.0 + 12.0))
        .pr(move || px(safe_area().right.0 + 12.0))
        .min_h(px(48.0))
        .bg(theme::glass_surface)
        .backdrop_blur(px(24.0))
        .border_b_1()
        .border_color(theme::surface_line)
        .flex_row()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            app_button(
                ButtonKind::Ghost,
                ButtonSize::Sm,
                move || SharedString::from(store.t("action.cancel")),
                move || store.request_close_editor(),
            )
            .test_id("phone-editor-cancel"),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(6.0))
                .child(
                    text(move || {
                        let title = store
                            .editor_draft
                            .get()
                            .map(|d| d.label().to_string())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| store.t("action.edit_config").to_string());
                        SharedString::from(title)
                    })
                    .number_of_lines(1)
                    .text_size(px(font_size::NAV_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::fg),
                )
                .child(when(
                    move || store.editor_dirty.get(),
                    move || status_pill(Tone::Warn, "未保存", true),
                )),
        )
        .child({
            let ro_memo = computed(move || {
                store
                    .editor_draft
                    .with(|d| d.as_ref().is_some_and(|c| c.permission.is_read_only()))
            });
            dynamic(move || {
                let ro = ro_memo.get();
                untracked(move || {
                    if ro {
                        app_button(
                            ButtonKind::Primary,
                            ButtonSize::Sm,
                            "另存为副本",
                            move || {
                                if let Some(id) = current_id()
                                    && let Some(new_id) = store.duplicate_profile(id)
                                {
                                    store.open_editor(new_id, true);
                                }
                            },
                        )
                        .test_id("phone-editor-save")
                        .into_element()
                    } else {
                        app_button(
                            ButtonKind::Primary,
                            ButtonSize::Sm,
                            move || SharedString::from(store.t("action.save")),
                            move || {
                                store.request_save_editor();
                                if let Some(id) = current_id()
                                    && let Some(sub) = first_phone_subpage_for_errors(store)
                                {
                                    store.push_phone_route(PhoneRoute::Editor {
                                        instance_id: id,
                                        page: sub,
                                    });
                                }
                            },
                        )
                        .test_id("phone-editor-save")
                        .into_element()
                    }
                })
            })
        });

    let identity_group = inset_group(
        Some(SharedString::from("网络身份与认证")),
        Some(SharedString::from(
            "所有使用相同网络名称与密钥的设备将自动组建加密对等网。",
        )),
        vec![
            phone_input_row(
                "备注名称",
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .and_then(|d| d.display_name)
                            .unwrap_or_default(),
                    )
                },
                "选填，便于识别的显示别名",
                is_ro,
                false,
                move |v| {
                    store.update_draft(|d| {
                        d.display_name = (!v.trim().is_empty()).then_some(v);
                    })
                },
            ),
            phone_input_row(
                "实例名称",
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .map(|d| d.instance_name)
                            .unwrap_or_default(),
                    )
                },
                "必填，本地实例标识，如 home-mesh",
                is_ro,
                true,
                move |v| store.update_draft(|d| d.instance_name = v),
            ),
            phone_validated_input_row(
                store,
                "hostname",
                "本机主机名",
                false,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .and_then(|d| d.hostname)
                            .unwrap_or_default(),
                    )
                },
                "选填，留空自动使用系统设备名",
                is_ro,
                true,
                None,
                move |v| {
                    store.update_draft(|d| {
                        d.hostname = (!v.trim().is_empty()).then_some(v);
                    })
                },
            ),
            view()
                .w_full()
                .px(px(16.0))
                .py(px(10.0))
                .gap(px(6.0))
                .child(
                    text("认证模式")
                        .text_size(px(font_size::CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::muted_fg),
                )
                .child(segmented_control(
                    vec![
                        SegmentOption::new("secret", "共享密钥"),
                        SegmentOption::new("credential", "临时凭证"),
                    ],
                    move || {
                        SharedString::from(if is_temp_cred() {
                            "credential"
                        } else {
                            "secret"
                        })
                    },
                    true,
                    move |sel| {
                        if is_ro() {
                            return;
                        }
                        store.update_draft(|d| {
                            if sel.as_ref() == "credential" {
                                d.auth_mode = AuthMode::TempCredential;
                                d.secure_mode.enabled = true;
                            } else {
                                d.auth_mode = AuthMode::SharedSecret;
                            }
                        });
                    },
                ))
                .into_element(),
            phone_validated_input_row(
                store,
                "network_name",
                "网络名称",
                true,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .map(|d| d.network_name)
                            .unwrap_or_default(),
                    )
                },
                "必填，同网设备填写相同名称即可互联",
                is_ro,
                false,
                Some("editor-network-name-input"),
                move |v| store.update_draft(|d| d.network_name = v),
            ),
            when(
                move || !is_temp_cred(),
                move || {
                    view()
                        .w_full()
                        .px(px(16.0))
                        .py(px(10.0))
                        .gap(px(6.0))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text("网络密钥")
                                        .text_size(px(font_size::CAPTION))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(theme::muted_fg),
                                )
                                .child(app_button_icon(
                                    ButtonKind::Ghost,
                                    ButtonSize::Xs,
                                    Icon::Sparkles,
                                    "随机密钥",
                                    move || {
                                        if !is_ro() {
                                            let sec = generate_random_secret(16);
                                            store.update_draft(|d| d.network_secret = Some(sec));
                                        }
                                    },
                                )),
                        )
                        .child(app_input(
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .and_then(|d| d.network_secret)
                                        .unwrap_or_default(),
                                )
                            },
                            "选填，建议设置密码，同网设备需保持一致",
                            is_ro,
                            true,
                            move |v| {
                                store.update_draft(|d| {
                                    d.network_secret = (!v.is_empty()).then_some(v);
                                })
                            },
                        ))
                },
            )
            .otherwise(move || {
                view().w_full().child(phone_validated_input_row(
                    store,
                    "secure_mode.local_private_key",
                    "临时凭证路径",
                    true,
                    move || {
                        SharedString::from(
                            store
                                .editor_draft
                                .get()
                                .and_then(|d| d.credential_file)
                                .unwrap_or_default(),
                        )
                    },
                    "必填，easytier-web 颁发的凭证文件路径",
                    is_ro,
                    true,
                    None,
                    move |v| {
                        store.update_draft(|d| {
                            d.credential_file = (!v.trim().is_empty()).then_some(v);
                        })
                    },
                ))
            })
            .into_element(),
            view()
                .px(px(16.0))
                .child(switch_row(
                    "Noise 安全模式",
                    Some(SharedString::from("双向密钥身份认证，防御中间人攻击")),
                    move || {
                        store
                            .editor_draft
                            .get()
                            .map(|d| d.secure_mode.enabled)
                            .unwrap_or(false)
                    },
                    is_ro,
                    move |on| store.update_draft(|d| d.secure_mode.enabled = on),
                ))
                .into_element(),
        ],
    );

    let addressing_group = inset_group(
        Some(SharedString::from("网卡模式与虚拟地址")),
        Some(SharedString::from(
            "开启 DHCP 时由网络内自动协调分配 10.126.126.x；关闭系统虚拟网卡可切换至免权限用户态 (no_tun) 模式。",
        )),
        vec![
            view()
                .px(px(16.0))
                .child(
                    switch_row(
                        "使用系统虚拟网卡 (TUN)",
                        Some(SharedString::from("关闭后进入免权限用户态 (no_tun) 模式")),
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| d.flags.enable_tun)
                                .unwrap_or(true)
                        },
                        is_ro,
                        move |on| store.update_draft(|d| d.flags.enable_tun = on),
                    )
                    .test_id("editor-enable-tun-toggle"),
                )
                .into_element(),
            view()
                .px(px(16.0))
                .child(
                    switch_row(
                        move || {
                            SharedString::from(if store.language() == Language::ZhCn {
                                "VPN 共存模式 (无 TUN + SOCKS5)"
                            } else {
                                "VPN Coexistence (No-TUN + SOCKS5)"
                            })
                        },
                        Some(SharedString::from(if store.language() == Language::ZhCn {
                            "不占用系统 VPN 槽位，可与 Clash / sing-box 等 VPN 同时运行"
                        } else {
                            "Skips OS VPN slot so EasyTier coexists with Clash / sing-box"
                        })),
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| is_vpn_coexistence_mode(&d))
                                .unwrap_or(false)
                        },
                        is_ro,
                        move |on| {
                            store.update_draft(|d| {
                                if on {
                                    enable_vpn_coexistence_mode(d, None);
                                } else {
                                    disable_vpn_coexistence_mode(d);
                                }
                            })
                        },
                    )
                    .test_id("editor-vpn-coexistence-toggle"),
                )
                .into_element(),
            when(
                move || {
                    store
                        .editor_draft
                        .get()
                        .map(|d| !d.flags.enable_tun)
                        .unwrap_or(false)
                },
                move || editor_coexistence_inline_panel(store, true, is_ro),
            )
            .into_element(),
            view()
                .px(px(16.0))
                .child(switch_row(
                    "DHCP 自动分配 IPv4",
                    None,
                    dhcp_on,
                    is_ro,
                    move |on| {
                        store.update_draft(|d| {
                            d.dhcp = if on {
                                DhcpMode::Enabled
                            } else {
                                DhcpMode::Disabled
                            };
                        })
                    },
                ))
                .into_element(),
            phone_validated_input_row(
                store,
                "ipv4",
                "静态 IPv4",
                false,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .and_then(|d| d.ipv4)
                            .unwrap_or_default(),
                    )
                },
                "如 10.126.126.14/24（关闭 DHCP 时必填）",
                move || is_ro() || dhcp_on(),
                true,
                Some("editor-static-ipv4-input"),
                move |v| {
                    store.update_draft(|d| {
                        d.ipv4 = (!v.trim().is_empty()).then_some(v);
                    })
                },
            ),
            phone_validated_input_row(
                store,
                "dhcp_ipv4_cidr",
                "DHCPv4 地址池",
                false,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .and_then(|d| d.dhcp_ipv4_cidr)
                            .unwrap_or_default(),
                    )
                },
                "选填，如 10.126.126.0/24",
                move || is_ro() || !dhcp_on(),
                true,
                None,
                move |v| {
                    store.update_draft(|d| {
                        d.dhcp_ipv4_cidr = (!v.trim().is_empty()).then_some(v);
                    })
                },
            ),
            view()
                .px(px(16.0))
                .child(switch_row(
                    "IPv6 支持",
                    None,
                    ipv6_on,
                    is_ro,
                    move |on| store.update_draft(|d| d.flags.enable_ipv6 = on),
                ))
                .into_element(),
            view()
                .px(px(16.0))
                .child(switch_row(
                    "DHCPv6 自动分配",
                    None,
                    move || {
                        store
                            .editor_draft
                            .get()
                            .map(|d| d.dhcpv6.is_enabled())
                            .unwrap_or(false)
                    },
                    move || is_ro() || !ipv6_on(),
                    move |on| {
                        store.update_draft(|d| {
                            d.dhcpv6 = if on {
                                DhcpMode::Enabled
                            } else {
                                DhcpMode::Disabled
                            };
                        })
                    },
                ))
                .into_element(),
            view()
                .px(px(16.0))
                .child(switch_row(
                    "公网 IPv6 自动宣告",
                    None,
                    move || {
                        store
                            .editor_draft
                            .get()
                            .map(|d| d.ipv6_public_addr_auto)
                            .unwrap_or(false)
                    },
                    move || is_ro() || !ipv6_on(),
                    move |on| store.update_draft(|d| d.ipv6_public_addr_auto = on),
                ))
                .into_element(),
            phone_validated_input_row(
                store,
                "ipv6",
                "静态 IPv6",
                false,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .and_then(|d| d.ipv6)
                            .unwrap_or_default(),
                    )
                },
                "选填，如 fd00:e7::14/64",
                move || is_ro() || !ipv6_on(),
                true,
                None,
                move |v| {
                    store.update_draft(|d| {
                        d.ipv6 = (!v.trim().is_empty()).then_some(v);
                    })
                },
            ),
            phone_validated_input_row(
                store,
                "dhcp_ipv6_cidr",
                "DHCPv6 地址池",
                false,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .and_then(|d| d.dhcp_ipv6_cidr)
                            .unwrap_or_default(),
                    )
                },
                "选填，如 fd00:e7::/64",
                move || is_ro() || !ipv6_on(),
                true,
                None,
                move |v| {
                    store.update_draft(|d| {
                        d.dhcp_ipv6_cidr = (!v.trim().is_empty()).then_some(v);
                    })
                },
            ),
        ],
    );

    let advanced_group = inset_group(
        Some(SharedString::from("高级配置")),
        Some(SharedString::from(
            "所有修改需点击顶栏「保存」后写入配置；运行中网络可选择立即重连生效。",
        )),
        vec![
            inset_disclosure_row_validated(
                Some(Icon::Globe),
                "初始节点",
                move || {
                    let count = store.editor_draft.get().map(|d| d.peers.len()).unwrap_or(0);
                    SharedString::from(format!("{count} 个节点"))
                },
                move || editor_has_error_prefix(store, "peers"),
                move || {
                    if let Some(id) = current_id() {
                        store.push_phone_route(PhoneRoute::Editor {
                            instance_id: id,
                            page: PhoneEditorPage::Peers,
                        });
                    }
                },
            )
            .into_element(),
            inset_disclosure_row_validated(
                Some(Icon::Route),
                "网络与子网路由",
                move || {
                    let count = store
                        .editor_draft
                        .get()
                        .map(|d| d.proxy_networks.len())
                        .unwrap_or(0);
                    SharedString::from(format!("{count} 条子网"))
                },
                move || store.editor_tab_has_errors(EditorTab::Routing),
                move || {
                    if let Some(id) = current_id() {
                        store.push_phone_route(PhoneRoute::Editor {
                            instance_id: id,
                            page: PhoneEditorPage::Routing,
                        });
                    }
                },
            )
            .into_element(),
            inset_disclosure_row_validated(
                Some(Icon::Shield),
                "传输、加密与协议",
                move || {
                    let summary = store
                        .editor_draft
                        .get()
                        .map(|d| {
                            if d.flags.enable_encryption {
                                format!(
                                    "{} · {}",
                                    d.flags.encryption_algorithm.display_name(),
                                    d.flags.data_compress_algo.as_toml_str().to_uppercase()
                                )
                            } else {
                                "明文 (未加密)".to_string()
                            }
                        })
                        .unwrap_or_default();
                    SharedString::from(summary)
                },
                move || store.editor_tab_has_errors(EditorTab::Transport),
                move || {
                    if let Some(id) = current_id() {
                        store.push_phone_route(PhoneRoute::Editor {
                            instance_id: id,
                            page: PhoneEditorPage::Transport,
                        });
                    }
                },
            )
            .into_element(),
            inset_disclosure_row_validated(
                Some(Icon::Key),
                "端口转发、VPN 入口与 ACL",
                move || {
                    let summary = store
                        .editor_draft
                        .get()
                        .map(|d| {
                            format!(
                                "{} 转发 · {} WG",
                                d.port_forwards.len(),
                                d.vpn_portal.clients.len()
                            )
                        })
                        .unwrap_or_default();
                    SharedString::from(summary)
                },
                move || store.editor_tab_has_errors(EditorTab::ForwardsAcl),
                move || {
                    if let Some(id) = current_id() {
                        store.push_phone_route(PhoneRoute::Editor {
                            instance_id: id,
                            page: PhoneEditorPage::ForwardsAcl,
                        });
                    }
                },
            )
            .into_element(),
            inset_disclosure_row_validated(
                Some(Icon::FileCode),
                "TOML 源码",
                move || {
                    if store.editor_toml_error.get().is_some() {
                        SharedString::from("语法错误")
                    } else {
                        SharedString::from("双向同步")
                    }
                },
                move || {
                    store.editor_toml_error.get().is_some()
                        || store.editor_tab_has_errors(EditorTab::Toml)
                },
                move || {
                    if let Some(id) = current_id() {
                        store.push_phone_route(PhoneRoute::Editor {
                            instance_id: id,
                            page: PhoneEditorPage::Toml,
                        });
                    }
                },
            )
            .into_element(),
        ],
    );

    let delete_section = when(
        move || !is_ro(),
        move || {
            view().w_full().pt(px(4.0)).child(
                app_button_icon(
                    ButtonKind::Danger,
                    ButtonSize::Lg,
                    Icon::Trash,
                    "删除此网络配置",
                    move || {
                        if let Some(id) = current_id() {
                            store.open_modal(ModalKind::DeleteConfirm { instance_id: id });
                        }
                    },
                )
                .w_full(),
            )
        },
    );

    view()
        .flex_1()
        .w_full()
        .h_full()
        .bg(theme::mobile_bg)
        .child(phone_header)
        .child(
            scroll()
                .flex_1()
                .w_full()
                .bg(theme::mobile_bg)
                .child(
                    view()
                        .w_full()
                        .p(px(space::PAGE_PHONE))
                        .pb(move || px(safe_area().bottom.0 + 28.0))
                        .gap(px(18.0))
                        .child(readonly_env_banner(store))
                        .child(validation_banner(store))
                        .child(identity_group)
                        .child(addressing_group)
                        .child(advanced_group)
                        .child(delete_section),
                ),
        )
        .into_element()
}

// ============================================================================
// Shared Form Sections (Desktop/Pad Checkbox vs Phone Switch Parity)
// ============================================================================

fn readonly_env_banner(store: AppStore) -> AnyElement {
    when(
        move || {
            store
                .editor_draft
                .get()
                .is_some_and(|d| d.permission.is_read_only())
        },
        move || {
            alert_banner(
                Tone::Info,
                move || SharedString::from(store.t("notice.readonly_env_config")),
                Some(
                    app_button(
                        ButtonKind::Default,
                        ButtonSize::Xs,
                        move || SharedString::from(store.t("action.save_copy")),
                        move || {
                            if let Some(id) =
                                store.editor_draft.get_untracked().map(|d| d.instance_id)
                                && let Some(new_id) = store.duplicate_profile(id)
                            {
                                store.open_editor(new_id, false);
                            }
                        },
                    )
                    .into_element(),
                ),
            )
        },
    )
    .into_element()
}

fn validation_banner(store: AppStore) -> AnyElement {
    let report_memo = computed(move || store.editor_validation.get());
    dynamic(move || {
        let report = report_memo.get();
        untracked(move || {
            if report.issues.is_empty() {
                return view().into_element();
            }
            let has_err = !report.is_valid();
            let tone = if has_err { Tone::Error } else { Tone::Warn };
            let summary: String = report
                .issues
                .iter()
                .take(3)
                .map(|i| {
                    let prefix = match i.severity {
                        ValidationSeverity::Error => "• ",
                        ValidationSeverity::Warning => "⚠ ",
                    };
                    format!("{prefix}{}", i.message_zh)
                })
                .collect::<Vec<_>>()
                .join("  ");
            alert_banner(tone, SharedString::from(summary), None).into_element()
        })
    })
    .into_element()
}

fn form_bool(
    use_switch: bool,
    title: impl IntoReactive<SharedString>,
    desc: Option<SharedString>,
    checked: impl IntoReactive<bool>,
    disabled: impl IntoReactive<bool>,
    on_change: impl Fn(bool) + 'static,
) -> AnyElement {
    if use_switch {
        switch_row(title, desc, checked, disabled, on_change).into_element()
    } else {
        app_checkbox(title, desc, checked, disabled, on_change).into_element()
    }
}

fn basic_section(store: AppStore, is_phone: bool) -> AnyElement {
    let is_ro = move || {
        store
            .editor_draft
            .get()
            .is_some_and(|d| d.permission.is_read_only())
    };
    let dhcp_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.dhcp.is_enabled())
            .unwrap_or(true)
    };
    let ipv6_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.flags.enable_ipv6)
            .unwrap_or(true)
    };
    let is_temp_cred = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.auth_mode == AuthMode::TempCredential)
            .unwrap_or(false)
    };

    let identity_card = section_card(
        "网络身份与认证",
        None,
        view()
            .w_full()
            .gap(px(12.0))
            .child(field_row(
                "显示名称 / 实例名",
                None,
                view()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        app_input(
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .and_then(|d| d.display_name)
                                        .unwrap_or_default(),
                                )
                            },
                            "选填，自定义备注名称",
                            is_ro,
                            false,
                            move |v| {
                                store.update_draft(|d| {
                                    d.display_name = (!v.trim().is_empty()).then_some(v);
                                })
                            },
                        )
                        .flex_1(),
                    )
                    .child(
                        app_input(
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .map(|d| d.instance_name)
                                        .unwrap_or_default(),
                                )
                            },
                            "必填，实例标识如 home-mesh",
                            is_ro,
                            true,
                            move |v| store.update_draft(|d| d.instance_name = v),
                        )
                        .flex_1(),
                    ),
            ))
            .child(field_row(
                "身份认证模式",
                Some(("认证模式", "共享密钥适合自建组网；临时凭证配合 Noise 安全模式用于受限访客接入。")),
                segmented_control(
                    vec![
                        SegmentOption::new("secret", "共享密钥"),
                        SegmentOption::new("credential", "临时凭证 (Noise)"),
                    ],
                    move || {
                        SharedString::from(if is_temp_cred() {
                            "credential"
                        } else {
                            "secret"
                        })
                    },
                    false,
                    move |sel| {
                        if is_ro() {
                            return;
                        }
                        store.update_draft(|d| {
                            if sel.as_ref() == "credential" {
                                d.auth_mode = AuthMode::TempCredential;
                                d.secure_mode.enabled = true;
                            } else {
                                d.auth_mode = AuthMode::SharedSecret;
                            }
                        });
                    },
                ),
            ))
            .child(validated_field_row(
                store,
                "network_name",
                "网络名称 (network_name)",
                true,
                None,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .map(|d| d.network_name)
                            .unwrap_or_default(),
                    )
                },
                "必填，同网设备填写相同名称即可互联",
                is_ro,
                true,
                Some("editor-network-name-input"),
                move |v| store.update_draft(|d| d.network_name = v),
            ))
            .child(when(
                move || !is_temp_cred(),
                move || {
                    field_row(
                        "网络密钥 (network_secret)",
                        None,
                        view()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                app_input(
                                    move || {
                                        SharedString::from(
                                            store
                                                .editor_draft
                                                .get()
                                                .and_then(|d| d.network_secret)
                                                .unwrap_or_default(),
                                        )
                                    },
                                    "选填，建议设置密码，同网设备需保持一致",
                                    is_ro,
                                    true,
                                    move |v| {
                                        store.update_draft(|d| {
                                            d.network_secret = (!v.is_empty()).then_some(v);
                                        })
                                    },
                                )
                                .flex_1(),
                            )
                            .child(app_button_icon(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                Icon::Sparkles,
                                "随机密钥",
                                move || {
                                    if !is_ro() {
                                        let sec = generate_random_secret(16);
                                        store.update_draft(|d| d.network_secret = Some(sec));
                                    }
                                },
                            )),
                    )
                },
            ))
            .child(when(
                is_temp_cred,
                move || {
                    validated_field_row(
                        store,
                        "secure_mode.local_private_key",
                        "临时凭证文件路径 (credential_file)",
                        true,
                        None,
                        move || {
                            SharedString::from(
                                store
                                    .editor_draft
                                    .get()
                                    .and_then(|d| d.credential_file)
                                    .unwrap_or_default(),
                            )
                        },
                        "必填，由 easytier-web 颁发的凭证文件路径",
                        is_ro,
                        true,
                        None,
                        move |v| {
                            store.update_draft(|d| {
                                d.credential_file = (!v.trim().is_empty()).then_some(v);
                            })
                        },
                    )
                },
            ))
            .child(form_bool(
                is_phone,
                "启用 Noise 安全握手模式 (secure_mode)",
                Some(SharedString::from(
                    "验证对端公钥与托管凭证，防止未授权节点混入虚拟网",
                )),
                move || {
                    store
                        .editor_draft
                        .get()
                        .map(|d| d.secure_mode.enabled)
                        .unwrap_or(false)
                },
                is_ro,
                move |on| store.update_draft(|d| d.secure_mode.enabled = on),
            )),
    );

    let address_card = section_card(
        "虚拟网卡 (TUN) 与 IPv4 / IPv6 地址",
        None,
        view()
            .w_full()
            .gap(px(12.0))
            .child(
                view()
                    .test_id("editor-enable-tun-toggle")
                    .w_full()
                    .child(form_bool(
                        is_phone,
                        "使用系统虚拟网卡 (TUN)",
                        Some(SharedString::from(
                            "开启时创建系统 VPN/TUN 虚拟网卡；关闭即进入免权限用户态 (no_tun) 模式",
                        )),
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| d.flags.enable_tun)
                                .unwrap_or(true)
                        },
                        is_ro,
                        move |on| store.update_draft(|d| d.flags.enable_tun = on),
                    )),
            )
            .child(
                view()
                    .test_id("editor-vpn-coexistence-toggle")
                    .w_full()
                    .child(form_bool(
                        is_phone,
                        move || {
                            SharedString::from(if store.language() == Language::ZhCn {
                                "VPN 共存模式 (无 TUN + SOCKS5)"
                            } else {
                                "VPN Coexistence Mode (No-TUN + SOCKS5)"
                            })
                        },
                        Some(SharedString::from(if store.language() == Language::ZhCn {
                            "自动关闭 TUN 并启用本地 SOCKS5（默认 10852），与 Clash / sing-box 共存无冲突"
                        } else {
                            "Disables TUN and enables local SOCKS5 (10852) to coexist with Clash / sing-box"
                        })),
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| is_vpn_coexistence_mode(&d))
                                .unwrap_or(false)
                        },
                        is_ro,
                        move |on| {
                            store.update_draft(|d| {
                                if on {
                                    enable_vpn_coexistence_mode(d, None);
                                } else {
                                    disable_vpn_coexistence_mode(d);
                                }
                            })
                        },
                    )),
            )
            .child(when(
                move || {
                    store
                        .editor_draft
                        .get()
                        .map(|d| !d.flags.enable_tun)
                        .unwrap_or(false)
                },
                move || editor_coexistence_inline_panel(store, false, is_ro),
            ))
            .child(when(
                move || {
                    store.target_platform().is_desktop_shell()
                        && store
                            .editor_draft
                            .get()
                            .map(|d| d.flags.enable_tun)
                            .unwrap_or(true)
                },
                move || {
                    view()
                        .w_full()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(radius::INSET))
                        .bg(theme::surface_inset)
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            text(move || {
                                if store.language() == Language::ZhCn {
                                    "桌面双 TUN 共存：在 Clash / sing-box 中排除 EasyTier 虚拟网段与节点即可同时运行"
                                } else {
                                    "Desktop dual-TUN: exclude EasyTier CIDRs & bootstrap peers in Clash / sing-box"
                                }
                            })
                            .flex_1()
                            .min_w(px(180.0))
                            .text_size(px(font_size::MICRO))
                            .text_color(theme::muted_fg),
                        )
                        .child(
                            app_button_icon(
                                ButtonKind::Default,
                                ButtonSize::Xs,
                                Icon::Copy,
                                move || {
                                    SharedString::from(if store.language() == Language::ZhCn {
                                        "复制绕过网段"
                                    } else {
                                        "Copy Bypass Rules"
                                    })
                                },
                                move || {
                                    if let Some(draft) = store.editor_draft.get_untracked() {
                                        store.copy_coexistence_bypass_rules(&draft);
                                    }
                                },
                            )
                            .test_id("editor-copy-bypass-rules"),
                        )
                },
            ))
            .child(hairline())
            .child(form_bool(
                is_phone,
                "DHCP 自动分配 IPv4 (dhcp)",
                Some(SharedString::from("开启后自动分配虚拟 IPv4 并禁用下方静态地址输入")),
                dhcp_on,
                is_ro,
                move |on| {
                    store.update_draft(|d| {
                        d.dhcp = if on {
                            DhcpMode::Enabled
                        } else {
                            DhcpMode::Disabled
                        };
                    })
                },
            ))
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        validated_field_row(
                            store,
                            "ipv4",
                            "静态虚拟 IPv4 / 前缀",
                            false,
                            None,
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .and_then(|d| d.ipv4)
                                        .unwrap_or_default(),
                                )
                            },
                            "如 10.126.126.14/24（关闭 DHCP 时必填）",
                            move || is_ro() || dhcp_on(),
                            true,
                            Some("editor-static-ipv4-input"),
                            move |v| {
                                store.update_draft(|d| {
                                    d.ipv4 = (!v.trim().is_empty()).then_some(v);
                                })
                            },
                        )
                        .flex_1(),
                    )
                    .child(
                        validated_field_row(
                            store,
                            "dhcp_ipv4_cidr",
                            "DHCP IPv4 地址池 (dhcp_ipv4_cidr)",
                            false,
                            None,
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .and_then(|d| d.dhcp_ipv4_cidr)
                                        .unwrap_or_default(),
                                )
                            },
                            "选填，如 10.126.126.0/24",
                            move || is_ro() || !dhcp_on(),
                            true,
                            Some("editor-dhcp-ipv4-cidr"),
                            move |v| {
                                store.update_draft(|d| {
                                    d.dhcp_ipv4_cidr = (!v.trim().is_empty()).then_some(v);
                                })
                            },
                        )
                        .flex_1(),
                    ),
            )
            .child(hairline())
            .child(form_bool(
                is_phone,
                "IPv6 支持 (enable_ipv6)",
                Some(SharedString::from("关闭时禁用下方所有 IPv6 与 DHCPv6 字段")),
                ipv6_on,
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_ipv6 = on),
            ))
            .child(
                view()
                    .flex_row()
                    .gap(px(12.0))
                    .items_center()
                    .child(form_bool(
                        is_phone,
                        "DHCPv6 自动分配",
                        None,
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| d.dhcpv6.is_enabled())
                                .unwrap_or(false)
                        },
                        move || is_ro() || !ipv6_on(),
                        move |on| {
                            store.update_draft(|d| {
                                d.dhcpv6 = if on {
                                    DhcpMode::Enabled
                                } else {
                                    DhcpMode::Disabled
                                };
                            })
                        },
                    ))
                    .child(form_bool(
                        is_phone,
                        "公网 IPv6 自动宣告",
                        None,
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| d.ipv6_public_addr_auto)
                                .unwrap_or(false)
                        },
                        move || is_ro() || !ipv6_on(),
                        move |on| store.update_draft(|d| d.ipv6_public_addr_auto = on),
                    )),
            )
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        field_row(
                            "静态虚拟 IPv6 / 前缀",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.ipv6)
                                            .unwrap_or_default(),
                                    )
                                },
                                "fd00:e7::14/64",
                                move || is_ro() || !ipv6_on(),
                                true,
                                move |v| {
                                    store.update_draft(|d| {
                                        d.ipv6 = (!v.trim().is_empty()).then_some(v);
                                    })
                                },
                            ),
                        )
                        .flex_1(),
                    )
                    .child(
                        field_row(
                            "DHCPv6 地址池 (dhcp_ipv6_cidr)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.dhcp_ipv6_cidr)
                                            .unwrap_or_default(),
                                    )
                                },
                                "fd00:e7::/64（可选）",
                                move || is_ro() || !ipv6_on(),
                                true,
                                move |v| {
                                    store.update_draft(|d| {
                                        d.dhcp_ipv6_cidr = (!v.trim().is_empty()).then_some(v);
                                    })
                                },
                            )
                            .test_id("editor-dhcp-ipv6-cidr"),
                        )
                        .flex_1(),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.0))
                    .child(form_bool(
                        is_phone,
                        "作为公网 IPv6 提供者 (ipv6_public_addr_provider)",
                        None,
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| d.ipv6_public_addr_provider)
                                .unwrap_or(false)
                        },
                        move || is_ro() || !ipv6_on(),
                        move |on| store.update_draft(|d| d.ipv6_public_addr_provider = on),
                    ))
                    .child(
                        field_row(
                            "公网 IPv6 前缀 (ipv6_public_addr_prefix)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.ipv6_public_addr_prefix)
                                            .unwrap_or_default(),
                                    )
                                },
                                "例如：2001:db8::/64",
                                move || is_ro() || !ipv6_on(),
                                true,
                                move |v| {
                                    store.update_draft(|d| {
                                        d.ipv6_public_addr_prefix =
                                            (!v.trim().is_empty()).then_some(v);
                                    })
                                },
                            ),
                        )
                        .flex_1(),
                    ),
            ),
    );

    view()
        .w_full()
        .gap(px(space::SECTION_GAP))
        .child(identity_card)
        .child(address_card)
        .child(peers_section(store, is_phone))
        .into_element()
}

fn peers_section(store: AppStore, is_phone: bool) -> AnyElement {
    let is_ro = move || {
        store
            .editor_draft
            .get()
            .is_some_and(|d| d.permission.is_read_only())
    };
    let new_uri = signal(String::new());
    let new_pubkey = signal(String::new());
    let derp_json_input = signal(String::new());

    let peers_memo = computed(move || {
        store
            .editor_draft
            .with(|d| d.as_ref().map(|c| c.peers.clone()).unwrap_or_default())
    });

    let add_peer_action = move || {
        if is_ro() {
            return;
        }
        let uri = new_uri.get_untracked().trim().to_string();
        if uri.is_empty() {
            return;
        }
        let pk = new_pubkey.get_untracked().trim().to_string();
        store.update_draft(|d| {
            d.peers.push(PeerConfig {
                uri,
                peer_public_key: (!pk.is_empty()).then_some(pk),
            });
        });
        new_uri.set(String::new());
        new_pubkey.set(String::new());
    };

    section_card(
        if is_phone {
            "初始节点"
        } else {
            "初始节点 (peers)"
        },
        if is_phone {
            None
        } else {
            Some((
                "初始节点 & 公钥固定",
                "支持 tcp/udp/wg/ws/wss/quic/derp 协议；可为每个节点绑定 Noise peer_public_key。",
            ))
        },
        view()
            .w_full()
            .gap(px(12.0))
            .child(dynamic(move || {
                let peers = peers_memo.get();
                untracked(move || {
                    if peers.is_empty() {
                        return text("尚未添加初始节点（孤立局域网模式）")
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg)
                            .into_element();
                    }
                    let mut col = view().w_full().gap(px(6.0));
                    for (idx, peer) in peers.into_iter().enumerate() {
                        let is_faketcp_warn = !store.platform_caps().supports_faketcp
                            && peer.uri.to_ascii_lowercase().starts_with("faketcp://");
                        col = col.child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(radius::INSET))
                                .bg(theme::surface_inset)
                                .gap(px(8.0))
                                .child(
                                    view()
                                        .flex_1()
                                        .gap(px(2.0))
                                        .child(
                                            text(SharedString::from(peer.uri.clone()))
                                                .font_family(mono_font())
                                                .text_size(px(font_size::CAPTION))
                                                .text_color(theme::fg),
                                        )
                                        .child({
                                            let has_badge =
                                                peer.peer_public_key.is_some() || is_faketcp_warn;
                                            let pk = peer.peer_public_key.clone();
                                            when(move || has_badge, move || {
                                                let mut row = view().flex_row().gap(px(6.0));
                                                if let Some(ref k) = pk {
                                                    let short = if k.len() > 14 {
                                                        format!("pk: {}…", &k[..12])
                                                    } else {
                                                        format!("pk: {k}")
                                                    };
                                                    row = row.child(meta_chip(short, true));
                                                }
                                                if is_faketcp_warn {
                                                    row = row.child(status_pill(
                                                        Tone::Warn,
                                                        "HarmonyOS 不支持 FakeTCP",
                                                        false,
                                                    ));
                                                }
                                                row
                                            })
                                        }),
                                )
                                .child(when(
                                    move || !is_ro(),
                                    move || {
                                        app_button_icon(
                                            ButtonKind::Ghost,
                                            ButtonSize::Xs,
                                            Icon::Trash,
                                            "",
                                            move || {
                                                store.update_draft(|d| {
                                                    if idx < d.peers.len() {
                                                        d.peers.remove(idx);
                                                    }
                                                });
                                            },
                                        )
                                    },
                                )),
                        );
                    }
                    col.into_element()
                })
            }))
            .child(if is_phone {
                view()
                    .w_full()
                    .gap(px(8.0))
                    .child(app_input(
                        move || SharedString::from(new_uri.get()),
                        "输入对端或自建共享节点地址，如 tcp://x.x.x.x:11010",
                        is_ro,
                        true,
                        move |v| new_uri.set(v),
                    ))
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                app_input(
                                    move || SharedString::from(new_pubkey.get()),
                                    "对端公钥（选填）",
                                    is_ro,
                                    true,
                                    move |v| new_pubkey.set(v),
                                )
                                .flex_1(),
                            )
                            .child(app_button_icon(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                Icon::Plus,
                                "添加",
                                add_peer_action,
                            )),
                    )
            } else {
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        app_input(
                            move || SharedString::from(new_uri.get()),
                            "输入对端或自建共享节点地址，如 tcp://x.x.x.x:11010",
                            is_ro,
                            true,
                            move |v| new_uri.set(v),
                        )
                        .flex_1(),
                    )
                    .child(
                        app_input(
                            move || SharedString::from(new_pubkey.get()),
                            "peer_public_key（选填）",
                            is_ro,
                            true,
                            move |v| new_pubkey.set(v),
                        )
                        .w(px(180.0)),
                    )
                    .child(app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Md,
                        Icon::Plus,
                        "添加",
                        add_peer_action,
                    ))
            })
            .child(when(
                move || editor_has_error_prefix(store, "peers"),
                move || {
                    alert_banner(
                        Tone::Error,
                        move || {
                            SharedString::from(
                                first_editor_error_with_prefix(store, "peers")
                                    .unwrap_or_else(|| "请检查初始节点 URI 格式".to_string()),
                            )
                        },
                        None,
                    )
                },
            ))
            .child(hairline())
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        app_input(
                            move || SharedString::from(derp_json_input.get()),
                            "粘贴 Tailscale DERP Map JSON 批量展开为 derp:// 节点",
                            is_ro,
                            true,
                            move |v| derp_json_input.set(v),
                        )
                        .flex_1(),
                    )
                    .child(app_button(
                        ButtonKind::Default,
                        ButtonSize::Sm,
                        "解析 DERP",
                        move || {
                            if is_ro() {
                                return;
                            }
                            let raw = derp_json_input.get_untracked();
                            match parse_derp_map_json(&raw) {
                                Ok(uris) if !uris.is_empty() => {
                                    let n = uris.len();
                                    store.update_draft(|d| {
                                        for u in uris {
                                            if !d.peers.iter().any(|p| p.uri == u) {
                                                d.peers.push(PeerConfig::new(u));
                                            }
                                        }
                                    });
                                    derp_json_input.set(String::new());
                                    store.show_toast(
                                        "derp-add",
                                        ToastKind::Success,
                                        format!("已展开 {n} 个 DERP 节点"),
                                    );
                                }
                                Ok(_) => store.show_toast("derp-empty", ToastKind::Warn, "DERP Map 中未找到节点"),
                                Err(e) => store.show_toast("derp-err", ToastKind::Error, e.to_string()),
                            }
                        },
                    )),
            ),
    )
    .into_element()
}

fn routing_section(store: AppStore, is_phone: bool) -> AnyElement {
    let is_ro = move || {
        store
            .editor_draft
            .get()
            .is_some_and(|d| d.permission.is_read_only())
    };
    let manual_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.enable_manual_routes)
            .unwrap_or(false)
    };
    let new_cidr = signal(String::new());
    let new_mapped = signal(String::new());
    let new_allow = signal(String::new());
    let new_manual_route = signal(String::new());
    let new_exit_node = signal(String::new());
    let new_dns_origin = signal(String::new());
    let new_dns_rec_name = signal(String::new());
    let new_dns_rec_type = signal(DnsRecordType::A);
    let new_dns_rec_val = signal(String::new());
    let dns_zones_expanded = signal(false);

    let host_dns_card = section_card(
        "主机名与 Magic DNS",
        None,
        view()
            .w_full()
            .gap(px(12.0))
            .child(field_row(
                if is_phone {
                    "本机主机名"
                } else {
                    "本机主机名 (hostname)"
                },
                None,
                app_input(
                    move || {
                        SharedString::from(
                            store
                                .editor_draft
                                .get()
                                .and_then(|d| d.hostname)
                                .unwrap_or_default(),
                        )
                    },
                    "留空自动使用系统主机名",
                    is_ro,
                    true,
                    move |v| {
                        store.update_draft(|d| {
                            d.hostname = (!v.trim().is_empty()).then_some(v);
                        })
                    },
                ),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "启用 Magic DNS"
                } else {
                    "启用 Magic DNS (accept_dns)"
                },
                Some(SharedString::from(
                    "通过 100.100.100.101 解析 <主机名>.et.net 与自定义 DNS 区域",
                )),
                move || {
                    store
                        .editor_draft
                        .get()
                        .map(|d| d.flags.accept_dns)
                        .unwrap_or(false)
                },
                is_ro,
                move |on| store.update_draft(|d| d.flags.accept_dns = on),
            ))
            .child(field_row(
                if is_phone {
                    "自定义 DNS 顶级域"
                } else {
                    "自定义 DNS 顶级域 ([dns].domain)"
                },
                None,
                app_input(
                    move || {
                        SharedString::from(
                            store
                                .editor_draft
                                .get()
                                .and_then(|d| d.dns)
                                .and_then(|dns| dns.domain)
                                .unwrap_or_else(|| "et.net".to_string()),
                        )
                    },
                    "et.net",
                    move || {
                        is_ro()
                            || !store
                                .editor_draft
                                .get()
                                .map(|d| d.flags.accept_dns)
                                .unwrap_or(false)
                    },
                    true,
                    move |v| {
                        store.update_draft(|d| {
                            let dns = d.dns.get_or_insert_with(DnsConfig::default);
                            dns.domain = (!v.trim().is_empty()).then_some(v);
                        })
                    },
                ),
            ))
            .child(hairline())
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text(move || {
                            let count = store
                                .editor_draft
                                .get()
                                .and_then(|d| d.dns)
                                .map(|dns| dns.zones.len())
                                .unwrap_or(0);
                            SharedString::from(if is_phone {
                                format!("自定义 DNS 区域与记录 ({count})")
                            } else {
                                format!("自定义 DNS 区域与记录 ([dns.zones] · {count})")
                            })
                        })
                        .text_size(px(font_size::CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme::fg),
                    )
                    .child(app_button(
                        ButtonKind::Ghost,
                        ButtonSize::Xs,
                        move || {
                            SharedString::from(if dns_zones_expanded.get() {
                                "收起"
                            } else {
                                "展开配置"
                            })
                        },
                        move || dns_zones_expanded.update(|v| *v = !*v),
                    )),
            )
            .child(when(
                move || dns_zones_expanded.get(),
                move || {
                    let zones_memo = computed(move || {
                        store.editor_draft.with(|d| {
                            d.as_ref()
                                .and_then(|c| c.dns.as_ref())
                                .map(|dns| dns.zones.clone())
                                .unwrap_or_default()
                        })
                    });
                    view()
                        .w_full()
                        .gap(px(10.0))
                        .child(dynamic(move || {
                            let zones = zones_memo.get();
                            untracked(move || {
                                if zones.is_empty() {
                                    return text("暂无自定义 DNS 区域（如 internal.lan.）")
                                        .text_size(px(font_size::CAPTION))
                                        .text_color(theme::muted_fg)
                                        .into_element();
                                }
                                let mut col = view().w_full().gap(px(8.0));
                                for (z_idx, zone) in zones.into_iter().enumerate() {
                                    let mut z_box = view()
                                        .w_full()
                                        .p(px(10.0))
                                        .rounded(px(radius::INSET))
                                        .bg(theme::surface_inset)
                                        .gap(px(6.0))
                                        .child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    text(SharedString::from(format!(
                                                        "Zone: {}",
                                                        zone.origin
                                                    )))
                                                    .font_family(mono_font())
                                                    .text_size(px(font_size::CAPTION))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(theme::fg),
                                                )
                                                .child(when(
                                                    move || !is_ro(),
                                                    move || {
                                                        app_button_icon(
                                                            ButtonKind::Ghost,
                                                            ButtonSize::Xs,
                                                            Icon::Trash,
                                                            "",
                                                            move || {
                                                                store.update_draft(|d| {
                                                                    if let Some(ref mut dns) = d.dns
                                                                        && z_idx < dns.zones.len()
                                                                    {
                                                                        dns.zones.remove(z_idx);
                                                                    }
                                                                });
                                                            },
                                                        )
                                                    },
                                                )),
                                        );
                                    for (r_idx, rec) in zone.records.into_iter().enumerate() {
                                        z_box = z_box.child(
                                            view()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(6.0))
                                                .child(
                                                    text(SharedString::from(format!(
                                                        "{}  {}  {}",
                                                        rec.name,
                                                        rec.rr_type.as_str(),
                                                        rec.value
                                                    )))
                                                    .font_family(mono_font())
                                                    .text_size(px(11.5))
                                                    .text_color(theme::muted_fg),
                                                )
                                                .child(when(
                                                    move || !is_ro(),
                                                    move || {
                                                        app_button(
                                                            ButtonKind::Ghost,
                                                            ButtonSize::Xs,
                                                            "×",
                                                            move || {
                                                                store.update_draft(|d| {
                                                                    if let Some(ref mut dns) = d.dns
                                                                        && let Some(z) =
                                                                            dns.zones.get_mut(z_idx)
                                                                        && r_idx < z.records.len()
                                                                    {
                                                                        z.records.remove(r_idx);
                                                                    }
                                                                });
                                                            },
                                                        )
                                                    },
                                                )),
                                        );
                                    }
                                    col = col.child(z_box);
                                }
                                col.into_element()
                            })
                        }))
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(new_dns_origin.get()),
                                        "区域 Origin (如 home.lan.)",
                                        is_ro,
                                        true,
                                        move |v| new_dns_origin.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Sm,
                                    Icon::Plus,
                                    "添加区域",
                                    move || {
                                        let origin = new_dns_origin.get_untracked().trim().to_string();
                                        if origin.is_empty() || is_ro() {
                                            return;
                                        }
                                        store.update_draft(|d| {
                                            let dns = d.dns.get_or_insert_with(DnsConfig::default);
                                            if !dns.zones.iter().any(|z| z.origin == origin) {
                                                dns.zones.push(DnsZoneConfig {
                                                    origin,
                                                    ttl: Some(60),
                                                    records: Vec::new(),
                                                });
                                            }
                                        });
                                        new_dns_origin.set(String::new());
                                    },
                                )),
                        )
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(new_dns_rec_name.get()),
                                        "记录名 (如 nas)",
                                        is_ro,
                                        true,
                                        move |v| new_dns_rec_name.set(v),
                                    )
                                    .w(px(120.0)),
                                )
                                .child(app_button(
                                    ButtonKind::Outline,
                                    ButtonSize::Sm,
                                    move || SharedString::from(new_dns_rec_type.get().as_str()),
                                    move || {
                                        new_dns_rec_type.update(|t| {
                                            *t = match *t {
                                                DnsRecordType::A => DnsRecordType::AAAA,
                                                DnsRecordType::AAAA => DnsRecordType::CNAME,
                                                DnsRecordType::CNAME => DnsRecordType::TXT,
                                                DnsRecordType::TXT => DnsRecordType::SRV,
                                                _ => DnsRecordType::A,
                                            };
                                        });
                                    },
                                ))
                                .child(
                                    app_input(
                                        move || SharedString::from(new_dns_rec_val.get()),
                                        "记录值 (10.126.126.2)",
                                        is_ro,
                                        true,
                                        move |v| new_dns_rec_val.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Sm,
                                    Icon::Plus,
                                    "添加记录",
                                    move || {
                                        let rname = new_dns_rec_name.get_untracked().trim().to_string();
                                        let rval = new_dns_rec_val.get_untracked().trim().to_string();
                                        if rname.is_empty() || rval.is_empty() || is_ro() {
                                            return;
                                        }
                                        let rr = new_dns_rec_type.get_untracked();
                                        store.update_draft(|d| {
                                            let dns = d.dns.get_or_insert_with(DnsConfig::default);
                                            if dns.zones.is_empty() {
                                                dns.zones.push(DnsZoneConfig {
                                                    origin: dns
                                                        .domain
                                                        .clone()
                                                        .unwrap_or_else(|| "et.net".to_string()),
                                                    ttl: Some(60),
                                                    records: Vec::new(),
                                                });
                                            }
                                            if let Some(last) = dns.zones.last_mut() {
                                                last.records.push(DnsRecord {
                                                    name: rname,
                                                    rr_type: rr,
                                                    ttl: Some(60),
                                                    value: rval,
                                                });
                                            }
                                        });
                                        new_dns_rec_name.set(String::new());
                                        new_dns_rec_val.set(String::new());
                                    },
                                )),
                        )
                },
            )),
    );

    let proxy_nets_memo = computed(move || {
        store.editor_draft.with(|d| {
            d.as_ref()
                .map(|c| c.proxy_networks.clone())
                .unwrap_or_default()
        })
    });
    let local_subs_memo = computed(move || store.local_subnets.get());

    let add_proxy_action = move || {
        if is_ro() {
            return;
        }
        let cidr = new_cidr.get_untracked().trim().to_string();
        if cidr.is_empty() {
            return;
        }
        let mapped = new_mapped.get_untracked().trim().to_string();
        let allow: Vec<String> = new_allow
            .get_untracked()
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        store.update_draft(|d| {
            d.proxy_networks.push(ProxyNetworkConfig {
                cidr,
                mapped_cidr: (!mapped.is_empty()).then_some(mapped),
                allow,
            });
        });
        new_cidr.set(String::new());
        new_mapped.set(String::new());
        new_allow.set(String::new());
    };

    let proxy_card = section_card(
        if is_phone {
            "子网代理与 CIDR 映射"
        } else {
            "子网代理与 CIDR 映射 (proxy_network)"
        },
        if is_phone {
            None
        } else {
            Some((
                "子网代理 CIDR 映射",
                "将本机可达的局域网段（如 192.168.10.0/24）共享给其他节点，并可选映射为不冲突的目标网段（real -> mapped）。",
            ))
        },
        view()
            .w_full()
            .gap(px(10.0))
            .child(dynamic(move || {
                let nets = proxy_nets_memo.get();
                untracked(move || {
                    if nets.is_empty() {
                        return text("未配置子网代理")
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg)
                            .into_element();
                    }
                    let mut col = view().w_full().gap(px(6.0));
                    for (idx, pn) in nets.into_iter().enumerate() {
                        let label = match &pn.mapped_cidr {
                            Some(m) => format!("{}  →  {}", pn.cidr, m),
                            None => pn.cidr.clone(),
                        };
                        let allow_label = if pn.allow.is_empty() {
                            String::new()
                        } else {
                            format!("allow: {}", pn.allow.join(", "))
                        };
                        col = col.child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(radius::INSET))
                                .bg(theme::surface_inset)
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            text(SharedString::from(label))
                                                .font_family(mono_font())
                                                .text_size(px(font_size::CAPTION))
                                                .text_color(theme::fg),
                                        )
                                        .child({
                                            let has_allow = !allow_label.is_empty();
                                            let al = allow_label.clone();
                                            when(move || has_allow, move || {
                                                meta_chip(al.clone(), true)
                                            })
                                        }),
                                )
                                .child(when(
                                    move || !is_ro(),
                                    move || {
                                        app_button_icon(
                                            ButtonKind::Ghost,
                                            ButtonSize::Xs,
                                            Icon::Trash,
                                            "",
                                            move || {
                                                store.update_draft(|d| {
                                                    if idx < d.proxy_networks.len() {
                                                        d.proxy_networks.remove(idx);
                                                    }
                                                });
                                            },
                                        )
                                    },
                                )),
                        );
                    }
                    col.into_element()
                })
            }))
            .child(if is_phone {
                view()
                    .w_full()
                    .gap(px(8.0))
                    .child(app_input(
                        move || SharedString::from(new_cidr.get()),
                        "真实 CIDR (192.168.10.0/24)",
                        is_ro,
                        true,
                        move |v| new_cidr.set(v),
                    ))
                    .child(app_input(
                        move || SharedString::from(new_mapped.get()),
                        "映射 CIDR（可选 10.20.10.0/24）",
                        is_ro,
                        true,
                        move |v| new_mapped.set(v),
                    ))
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                app_input(
                                    move || SharedString::from(new_allow.get()),
                                    "允许分组（逗号分隔，可选）",
                                    is_ro,
                                    true,
                                    move |v| new_allow.set(v),
                                )
                                .flex_1(),
                            )
                            .child(app_button_icon(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                Icon::Plus,
                                "添加",
                                add_proxy_action,
                            )),
                    )
            } else {
                view()
                    .w_full()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        app_input(
                            move || SharedString::from(new_cidr.get()),
                            "真实 CIDR (192.168.10.0/24)",
                            is_ro,
                            true,
                            move |v| new_cidr.set(v),
                        )
                        .flex_1(),
                    )
                    .child(
                        app_input(
                            move || SharedString::from(new_mapped.get()),
                            "映射 CIDR（可选 10.20.10.0/24）",
                            is_ro,
                            true,
                            move |v| new_mapped.set(v),
                        )
                        .flex_1(),
                    )
                    .child(
                        app_input(
                            move || SharedString::from(new_allow.get()),
                            "允许分组（逗号分隔）",
                            is_ro,
                            true,
                            move |v| new_allow.set(v),
                        )
                        .w(px(150.0)),
                    )
                    .child(app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Md,
                        Icon::Plus,
                        "添加",
                        add_proxy_action,
                    ))
            })
            .child(dynamic(move || {
                let subs = local_subs_memo.get();
                untracked(move || {
                    if subs.is_empty() {
                        return view().into_element();
                    }
                    let mut row = view()
                        .w_full()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            text("本机探测网段：")
                                .text_size(px(font_size::CAPTION))
                                .text_color(theme::muted_fg),
                        );
                    for s in subs {
                        let cidr = s.cidr.clone();
                        row = row.child(app_button(
                            ButtonKind::Outline,
                            ButtonSize::Xs,
                            SharedString::from(format!("+ {}", s.cidr)),
                            move || {
                                if is_ro() {
                                    return;
                                }
                                let c = cidr.clone();
                                store.update_draft(|d| {
                                    if !d.proxy_networks.iter().any(|p| p.cidr == c) {
                                        d.proxy_networks.push(ProxyNetworkConfig {
                                            cidr: c,
                                            mapped_cidr: None,
                                            allow: Vec::new(),
                                        });
                                    }
                                });
                            },
                        ));
                    }
                    row.into_element()
                })
            })),
    );

    let manual_exit_card = section_card(
        if is_phone {
            "手动路由覆盖与出口节点"
        } else {
            "手动路由覆盖与出口节点 (Exit Nodes)"
        },
        None,
        view()
            .w_full()
            .gap(px(10.0))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "手动路由表覆盖"
                } else {
                    "手动路由表覆盖 (manual_routes)"
                },
                Some(SharedString::from(
                    "开启后将覆盖自动下发的子网代理与 WireGuard 路由",
                )),
                manual_on,
                is_ro,
                move |on| store.update_draft(|d| d.enable_manual_routes = on),
            ))
            .child(when(
                manual_on,
                move || {
                    view()
                        .w_full()
                        .gap(px(8.0))
                        .child(alert_banner(
                            Tone::Warn,
                            "手动路由表已激活，自动子网路由将被标记为「手动覆盖」。",
                            None,
                        ))
                        .child(
                            view()
                                .flex_row()
                                .gap(px(8.0))
                                .child(
                                    app_input(
                                        move || SharedString::from(new_manual_route.get()),
                                        "10.0.0.0/8",
                                        is_ro,
                                        true,
                                        move |v| new_manual_route.set(v),
                                    )
                                    .flex_1(),
                                )
                                .child(app_button(
                                    ButtonKind::Default,
                                    ButtonSize::Md,
                                    "添加路由",
                                    move || {
                                        let r = new_manual_route.get_untracked().trim().to_string();
                                        if !r.is_empty() && !is_ro() {
                                            store.update_draft(|d| d.routes.push(r));
                                            new_manual_route.set(String::new());
                                        }
                                    },
                                )),
                        )
                        .child({
                            let routes_memo = computed(move || {
                                store.editor_draft.with(|d| {
                                    d.as_ref().map(|c| c.routes.clone()).unwrap_or_default()
                                })
                            });
                            dynamic(move || {
                                let routes = routes_memo.get();
                                untracked(move || {
                                    let mut wrap = view().flex_row().flex_wrap().gap(px(6.0));
                                    for (i, r) in routes.into_iter().enumerate() {
                                        wrap = wrap.child(app_button(
                                            ButtonKind::Outline,
                                            ButtonSize::Xs,
                                            SharedString::from(format!("{r} ×")),
                                            move || {
                                                if !is_ro() {
                                                    store.update_draft(|d| {
                                                        if i < d.routes.len() {
                                                            d.routes.remove(i);
                                                        }
                                                    });
                                                }
                                            },
                                        ));
                                    }
                                    wrap.into_element()
                                })
                            })
                        })
                },
            ))
            .child(hairline())
            .child(form_bool(
                is_phone,
                if is_phone {
                    "允许本机作为出口节点"
                } else {
                    "允许本机作为出口节点 (enable_exit_node)"
                },
                Some(SharedString::from("允许其他对端通过本机访问外部互联网")),
                move || {
                    store
                        .editor_draft
                        .get()
                        .map(|d| d.flags.enable_exit_node)
                        .unwrap_or(false)
                },
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_exit_node = on),
            ))
            .child(
                view()
                    .flex_row()
                    .gap(px(8.0))
                    .child(
                        app_input(
                            move || SharedString::from(new_exit_node.get()),
                            "指定远端出口节点虚拟 IP（如 10.126.126.1）",
                            is_ro,
                            true,
                            move |v| new_exit_node.set(v),
                        )
                        .flex_1(),
                    )
                    .child(app_button(
                        ButtonKind::Default,
                        ButtonSize::Md,
                        "添加出口",
                        move || {
                            let ip = new_exit_node.get_untracked().trim().to_string();
                            if !ip.is_empty() && !is_ro() {
                                store.update_draft(|d| d.exit_nodes.push(ip));
                                new_exit_node.set(String::new());
                            }
                        },
                    )),
            )
            .child({
                let exits_memo = computed(move || {
                    store
                        .editor_draft
                        .with(|d| d.as_ref().map(|c| c.exit_nodes.clone()).unwrap_or_default())
                });
                dynamic(move || {
                    let exits = exits_memo.get();
                    untracked(move || {
                        if exits.is_empty() {
                            return view().into_element();
                        }
                        let mut wrap = view().flex_row().flex_wrap().gap(px(6.0));
                        for (i, ip) in exits.into_iter().enumerate() {
                            wrap = wrap.child(app_button(
                                ButtonKind::Outline,
                                ButtonSize::Xs,
                                SharedString::from(format!("{ip} ×")),
                                move || {
                                    if !is_ro() {
                                        store.update_draft(|d| {
                                            if i < d.exit_nodes.len() {
                                                d.exit_nodes.remove(i);
                                            }
                                        });
                                    }
                                },
                            ));
                        }
                        wrap.into_element()
                    })
                })
            }),
    );

    view()
        .w_full()
        .gap(px(space::SECTION_GAP))
        .child(host_dns_card)
        .child(proxy_card)
        .child(manual_exit_card)
        .into_element()
}

fn transport_section(store: AppStore, is_phone: bool) -> AnyElement {
    let caps = store.platform_caps();
    let is_ro = move || {
        store
            .editor_draft
            .get()
            .is_some_and(|d| d.permission.is_read_only())
    };
    let enc_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.flags.enable_encryption)
            .unwrap_or(true)
    };
    let p2p_disabled = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.flags.p2p_mode == P2pMode::Disabled)
            .unwrap_or(false)
    };
    let show_adv_relay = signal(false);
    let show_listeners_stun = signal(false);

    let security_card = section_card(
        "加密、压缩与隐私保护",
        None,
        view()
            .w_full()
            .gap(px(12.0))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "端到端流量加密"
                } else {
                    "端到端流量加密 (enable_encryption)"
                },
                Some(SharedString::from("关闭时禁用加密算法选择，所有节点流量将以明文传输")),
                enc_on,
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_encryption = on),
            ))
            .child(when(
                move || !enc_on(),
                move || {
                    alert_banner(
                        Tone::Warn,
                        "已关闭端到端加密，流量将以明文传输，仅建议在受信任内网调试使用。",
                        None,
                    )
                },
            ))
            .child(field_row(
                if is_phone {
                    "加密算法"
                } else {
                    "加密算法 (encryption_algorithm)"
                },
                None,
                app_select(
                    EncryptionAlgorithm::ALL
                        .iter()
                        .map(|a| SelectItem::new(a.as_str(), a.display_name()))
                        .collect(),
                    move || {
                        store
                            .editor_draft
                            .get()
                            .map(|d| SharedString::from(d.flags.encryption_algorithm.as_str()))
                    },
                    "AES-128-GCM",
                    "Encryption algorithm",
                    move || is_ro() || !enc_on(),
                    move |val| {
                        if let Some(s) = val
                            && let Ok(algo) = s.parse::<EncryptionAlgorithm>()
                        {
                            store.update_draft(|d| d.flags.encryption_algorithm = algo);
                        }
                    },
                ),
            ))
            .child(field_row(
                if is_phone {
                    "数据压缩算法"
                } else {
                    "数据压缩算法 (data_compress_algo)"
                },
                None,
                app_select(
                    vec![
                        SelectItem::new("none", "不压缩 (None)"),
                        SelectItem::new("zstd", "Zstd（高压缩比）"),
                        SelectItem::new("lzo", "LZO（低 CPU 占用）"),
                    ],
                    move || {
                        store
                            .editor_draft
                            .get()
                            .map(|d| SharedString::from(d.flags.data_compress_algo.as_toml_str()))
                    },
                    "None",
                    "Compression algorithm",
                    is_ro,
                    move |val| {
                        if let Some(s) = val
                            && let Ok(algo) = s.parse::<CompressionAlgo>()
                        {
                            store.update_draft(|d| d.flags.data_compress_algo = algo);
                        }
                    },
                ),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "私有隔离模式"
                } else {
                    "私有隔离模式 (private_mode)"
                },
                Some(SharedString::from("拒绝不同网络名节点通过本机进行公共中继")),
                move || {
                    store
                        .editor_draft
                        .get()
                        .map(|d| d.flags.private_mode)
                        .unwrap_or(false)
                },
                is_ro,
                move |on| store.update_draft(|d| d.flags.private_mode = on),
            )),
    );

    let p2p_relay_card = section_card(
        "P2P 打洞、延迟优先与中继传输",
        Some((
            "P2P 策略",
            "Auto 自动尝试直连；Lazy 按需打洞省电；P2P Only 拒绝中继；Disabled 强制走中继。",
        )),
        view()
            .w_full()
            .gap(px(10.0))
            .child(segmented_control(
                vec![
                    SegmentOption::new("auto", "自动 P2P"),
                    SegmentOption::new("lazy", "按需 Lazy"),
                    SegmentOption::new("p2p_only", "仅 P2P"),
                    SegmentOption::new("disabled", "禁用 P2P"),
                ],
                move || {
                    SharedString::from(
                        match store
                            .editor_draft
                            .get()
                            .map(|d| d.flags.p2p_mode)
                            .unwrap_or_default()
                        {
                            P2pMode::Auto => "auto",
                            P2pMode::Lazy => "lazy",
                            P2pMode::P2pOnly => "p2p_only",
                            P2pMode::Disabled => "disabled",
                        },
                    )
                },
                true,
                move |sel| {
                    if is_ro() {
                        return;
                    }
                    let mode = match sel.as_ref() {
                        "lazy" => P2pMode::Lazy,
                        "p2p_only" => P2pMode::P2pOnly,
                        "disabled" => P2pMode::Disabled,
                        _ => P2pMode::Auto,
                    };
                    store.update_draft(|d| d.flags.p2p_mode = mode);
                },
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "UDP 打洞"
                } else {
                    "UDP 打洞 (enable_udp_hole_punching)"
                },
                None,
                move || store.editor_draft.get().map(|d| d.flags.enable_udp_hole_punching).unwrap_or(true),
                move || is_ro() || p2p_disabled(),
                move |on| store.update_draft(|d| d.flags.enable_udp_hole_punching = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "TCP 打洞"
                } else {
                    "TCP 打洞 (enable_tcp_hole_punching)"
                },
                None,
                move || store.editor_draft.get().map(|d| d.flags.enable_tcp_hole_punching).unwrap_or(true),
                move || is_ro() || p2p_disabled(),
                move |on| store.update_draft(|d| d.flags.enable_tcp_hole_punching = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "对称 NAT 打洞"
                } else {
                    "对称 NAT 打洞 (enable_sym_hole_punching)"
                },
                None,
                move || store.editor_draft.get().map(|d| d.flags.enable_sym_hole_punching).unwrap_or(true),
                move || is_ro() || p2p_disabled(),
                move |on| store.update_draft(|d| d.flags.enable_sym_hole_punching = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "UPnP / NAT-PMP 端口映射"
                } else {
                    "UPnP / NAT-PMP 端口映射 (enable_upnp)"
                },
                None,
                move || store.editor_draft.get().map(|d| d.flags.enable_upnp).unwrap_or(true),
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_upnp = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "延迟优先路由"
                } else {
                    "延迟优先路由 (latency_first)"
                },
                Some(SharedString::from("优先选择 RTT 更低的中继路径而非绕远直连")),
                move || store.editor_draft.get().map(|d| d.flags.latency_first).unwrap_or(false),
                is_ro,
                move |on| store.update_draft(|d| d.flags.latency_first = on),
            ))
            .child(hairline())
            .child(form_bool(
                is_phone,
                if is_phone {
                    "KCP TCP 代理加速"
                } else {
                    "KCP TCP 代理加速 (enable_kcp_proxy)"
                },
                None,
                move || store.editor_draft.get().map(|d| d.flags.enable_kcp_proxy).unwrap_or(false),
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_kcp_proxy = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "QUIC TCP 代理加速"
                } else {
                    "QUIC TCP 代理加速 (enable_quic_proxy)"
                },
                None,
                move || store.editor_draft.get().map(|d| d.flags.enable_quic_proxy).unwrap_or(false),
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_quic_proxy = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "UDP 前向纠错"
                } else {
                    "UDP 前向纠错 (enable_udp_fec)"
                },
                Some(SharedString::from("高丢包弱网环境下降低重传抖动")),
                move || store.editor_draft.get().map(|d| d.flags.enable_udp_fec).unwrap_or(false),
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_udp_fec = on),
            ))
            .child(field_row(
                if is_phone {
                    "中继网络白名单"
                } else {
                    "中继网络白名单 (relay_network_whitelist)"
                },
                None,
                app_input(
                    move || {
                        SharedString::from(
                            store
                                .editor_draft
                                .get()
                                .map(|d| d.flags.relay_network_whitelist)
                                .unwrap_or_else(|| "*".to_string()),
                        )
                    },
                    "* 表示允许任意网络",
                    is_ro,
                    true,
                    move |v| store.update_draft(|d| d.flags.relay_network_whitelist = v),
                ),
            ))
            .child(hairline())
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text("中继与传输进阶选项 (KCP / QUIC / FEC / 限速)")
                            .text_size(px(font_size::CAPTION))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme::fg),
                    )
                    .child(app_button(
                        ButtonKind::Ghost,
                        ButtonSize::Xs,
                        move || {
                            SharedString::from(if show_adv_relay.get() {
                                "收起"
                            } else {
                                "展开全部"
                            })
                        },
                        move || show_adv_relay.update(|v| *v = !*v),
                    )),
            )
            .child(when(
                move || show_adv_relay.get(),
                move || {
                    view()
                        .w_full()
                        .gap(px(10.0))
                        .child(field_row(
                            "默认传输协议 (default_protocol)",
                            None,
                            app_select(
                                vec![
                                    SelectItem::new("tcp", "TCP"),
                                    SelectItem::new("udp", "UDP"),
                                    SelectItem::new("wg", "WireGuard (WG)"),
                                    SelectItem::new("ws", "WebSocket (WS)"),
                                    SelectItem::new("wss", "WebSocket TLS (WSS)"),
                                    SelectItem::new("quic", "QUIC"),
                                ],
                                move || {
                                    store
                                        .editor_draft
                                        .get()
                                        .map(|d| SharedString::from(d.flags.default_protocol))
                                },
                                "TCP",
                                "Default transport protocol",
                                is_ro,
                                move |val| {
                                    if let Some(p) = val {
                                        store.update_draft(|d| d.flags.default_protocol = p.to_string());
                                    }
                                },
                            ),
                        ))
                        .child(form_bool(
                            is_phone,
                            "需要 P2P 优先协商 (need_p2p)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.need_p2p).unwrap_or(false),
                            move || is_ro() || p2p_disabled(),
                            move |on| store.update_draft(|d| d.flags.need_p2p = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "允许为其他节点转发数据 (enable_relay_data)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.enable_relay_data).unwrap_or(true),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.enable_relay_data = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "优先使用同网对端中继 (prefer_peer_relay)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.prefer_peer_relay).unwrap_or(false),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.prefer_peer_relay = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "转发全部对端 RPC 信令 (relay_all_peer_rpc)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.relay_all_peer_rpc).unwrap_or(false),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.relay_all_peer_rpc = on),
                        ))
                        .child(field_row(
                            "外部网络中继限速 B/s (foreign_relay_bps_limit)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.flags.foreign_relay_bps_limit)
                                            .map(|v| v.to_string())
                                            .unwrap_or_default(),
                                    )
                                },
                                "留空不限速",
                                is_ro,
                                true,
                                move |v| {
                                    store.update_draft(|d| {
                                        d.flags.foreign_relay_bps_limit = v.trim().parse::<u64>().ok();
                                    })
                                },
                            ),
                        ))
                        .child(form_bool(
                            is_phone,
                            "接受入站 KCP 代理 (enable_kcp_input)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.enable_kcp_input).unwrap_or(true),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.enable_kcp_input = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "接受入站 QUIC 代理 (enable_quic_input)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.enable_quic_input).unwrap_or(true),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.enable_quic_input = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "KCP 启用 UDP FEC (enable_udp_fec_kcp)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.enable_udp_fec_kcp).unwrap_or(false),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.enable_udp_fec_kcp = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "QUIC 启用 UDP FEC (enable_udp_fec_quic)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.enable_udp_fec_quic).unwrap_or(false),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.enable_udp_fec_quic = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "中继链路启用 KCP (enable_relay_kcp)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.enable_relay_kcp).unwrap_or(true),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.enable_relay_kcp = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "中继链路启用 QUIC (enable_relay_quic)",
                            None,
                            move || store.editor_draft.get().map(|d| d.flags.enable_relay_quic).unwrap_or(true),
                            is_ro,
                            move |on| store.update_draft(|d| d.flags.enable_relay_quic = on),
                        ))
                        .child(form_bool(
                            is_phone,
                            "外部网络中继启用 KCP (enable_relay_foreign_network_kcp)",
                            None,
                            move || {
                                store
                                    .editor_draft
                                    .get()
                                    .map(|d| d.flags.enable_relay_foreign_network_kcp)
                                    .unwrap_or(false)
                            },
                            is_ro,
                            move |on| {
                                store.update_draft(|d| d.flags.enable_relay_foreign_network_kcp = on)
                            },
                        ))
                        .child(form_bool(
                            is_phone,
                            "外部网络中继启用 QUIC (enable_relay_foreign_network_quic)",
                            None,
                            move || {
                                store
                                    .editor_draft
                                    .get()
                                    .map(|d| d.flags.enable_relay_foreign_network_quic)
                                    .unwrap_or(false)
                            },
                            is_ro,
                            move |on| {
                                store.update_draft(|d| d.flags.enable_relay_foreign_network_quic = on)
                            },
                        ))
                },
            )),
    );

    let tun_runtime_card = section_card(
        "TUN 网卡、监听、SOCKS5 与平台选项",
        None,
        view()
            .w_full()
            .gap(px(12.0))
            .child(when(
                move || !caps.supports_faketcp,
                move || {
                    alert_banner(
                        Tone::Info,
                        "当前平台沙盒不支持 FakeTCP（HarmonyOS / iOS），已自动屏蔽不兼容监听协议。",
                        None,
                    )
                },
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "使用系统虚拟网卡 (TUN)"
                } else {
                    "启用系统虚拟网卡 TUN (enable_tun)"
                },
                Some(SharedString::from("关闭即进入 no_tun 模式（仅提供 SOCKS5 / 中继）")),
                move || store.editor_draft.get().map(|d| d.flags.enable_tun).unwrap_or(true),
                is_ro,
                move |on| store.update_draft(|d| d.flags.enable_tun = on),
            ))
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        field_row(
                            if is_phone {
                                "网卡名称"
                            } else {
                                "网卡名称 (dev_name)"
                            },
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.flags.dev_name)
                                            .unwrap_or_default(),
                                    )
                                },
                                "留空自动分配",
                                is_ro,
                                true,
                                move |v| store.update_draft(|d| d.flags.dev_name = v),
                            ),
                        )
                        .flex_1(),
                    )
                    .child(
                        validated_field_row(
                            store,
                            "flags.mtu",
                            "MTU (400–1380)",
                            true,
                            None,
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .map(|d| d.flags.mtu.to_string())
                                        .unwrap_or_else(|| "1380".to_string()),
                                )
                            },
                            "必填，400–1380，默认 1380",
                            is_ro,
                            true,
                            Some("editor-mtu-input"),
                            move |v| {
                                if let Ok(m) = v.trim().parse::<u32>() {
                                    store.update_draft(|d| d.flags.mtu = m);
                                }
                            },
                        )
                        .w(px(if is_phone { 124.0 } else { 156.0 })),
                    ),
            )
            .child(validated_field_row(
                store,
                "socks5_proxy",
                if is_phone {
                    "本地 SOCKS5 代理监听"
                } else {
                    "本地 SOCKS5 代理监听 (socks5_proxy)"
                },
                false,
                None,
                move || {
                    SharedString::from(
                        store
                            .editor_draft
                            .get()
                            .and_then(|d| d.socks5_proxy)
                            .unwrap_or_default(),
                    )
                },
                "选填，如 socks5://127.0.0.1:1080（留空关闭）",
                is_ro,
                true,
                None,
                move |v| {
                    store.update_draft(|d| {
                        d.socks5_proxy = (!v.trim().is_empty()).then_some(v);
                    })
                },
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "用户态 TCP/IP 协议栈"
                } else {
                    "用户态 TCP/IP 协议栈 (use_smoltcp)"
                },
                Some(SharedString::from("免内核路由依赖，适合无 root 权限或容器环境")),
                move || store.editor_draft.get().map(|d| d.flags.use_smoltcp).unwrap_or(false),
                is_ro,
                move |on| store.update_draft(|d| d.flags.use_smoltcp = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "由系统内核转发子网流量"
                } else {
                    "由系统内核转发子网流量 (proxy_forward_by_system)"
                },
                Some(SharedString::from("将子网代理数据包交由 OS 路由表而非内置 NAT 转发")),
                move || {
                    store
                        .editor_draft
                        .get()
                        .map(|d| d.flags.proxy_forward_by_system)
                        .unwrap_or(false)
                },
                is_ro,
                move |on| store.update_draft(|d| d.flags.proxy_forward_by_system = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "绑定物理出口网卡"
                } else {
                    "绑定物理出口网卡 (bind_device)"
                },
                Some(SharedString::from("防止控制链路回环进入虚拟 TUN 网卡")),
                move || store.editor_draft.get().map(|d| d.flags.bind_device).unwrap_or(true),
                is_ro,
                move |on| store.update_draft(|d| d.flags.bind_device = on),
            ))
            .child(form_bool(
                is_phone,
                if is_phone {
                    "多线程引擎"
                } else {
                    "多线程引擎 (multi_thread)"
                },
                Some(SharedString::from("iOS 网络扩展建议关闭或保持单线程以节约 50MB 内存")),
                move || store.editor_draft.get().map(|d| d.flags.multi_thread).unwrap_or(true),
                is_ro,
                move |on| store.update_draft(|d| d.flags.multi_thread = on),
            ))
            .child(if is_phone {
                view()
                    .w_full()
                    .gap(px(12.0))
                    .child(field_row(
                        "工作线程数",
                        None,
                        app_input(
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .map(|d| d.flags.multi_thread_count.to_string())
                                        .unwrap_or_else(|| "2".to_string()),
                                )
                            },
                            "2",
                            move || {
                                is_ro()
                                    || !store
                                        .editor_draft
                                        .get()
                                        .map(|d| d.flags.multi_thread)
                                        .unwrap_or(true)
                            },
                            true,
                            move |v| {
                                if let Ok(n) = v.trim().parse::<u32>() {
                                    store.update_draft(|d| {
                                        d.flags.multi_thread_count = n.clamp(1, 64);
                                    });
                                }
                            },
                        ),
                    ))
                    .child(field_row(
                        "本机接收限速 (B/s)",
                        None,
                        app_input(
                            move || {
                                SharedString::from(
                                    store
                                        .editor_draft
                                        .get()
                                        .and_then(|d| d.flags.instance_recv_bps_limit)
                                        .map(|v| v.to_string())
                                        .unwrap_or_default(),
                                )
                            },
                            "留空不限速",
                            is_ro,
                            true,
                            move |v| {
                                store.update_draft(|d| {
                                    d.flags.instance_recv_bps_limit = v.trim().parse::<u64>().ok();
                                })
                            },
                        ),
                    ))
            } else {
                view()
                    .w_full()
                    .flex_row()
                    .gap(px(10.0))
                    .child(
                        field_row(
                            "工作线程数 (multi_thread_count)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.flags.multi_thread_count.to_string())
                                            .unwrap_or_else(|| "2".to_string()),
                                    )
                                },
                                "2",
                                move || {
                                    is_ro()
                                        || !store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.flags.multi_thread)
                                            .unwrap_or(true)
                                },
                                true,
                                move |v| {
                                    if let Ok(n) = v.trim().parse::<u32>() {
                                        store.update_draft(|d| {
                                            d.flags.multi_thread_count = n.clamp(1, 64);
                                        });
                                    }
                                },
                            ),
                        )
                        .w(px(170.0)),
                    )
                    .child(
                        field_row(
                            "本机接收限速 B/s (instance_recv_bps_limit)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.flags.instance_recv_bps_limit)
                                            .map(|v| v.to_string())
                                            .unwrap_or_default(),
                                    )
                                },
                                "留空不限速",
                                is_ro,
                                true,
                                move |v| {
                                    store.update_draft(|d| {
                                        d.flags.instance_recv_bps_limit =
                                            v.trim().parse::<u64>().ok();
                                    })
                                },
                            ),
                        )
                        .flex_1(),
                    )
            })
            .child(when(
                move || caps.supports_socket_mark,
                move || {
                    view()
                        .w_full()
                        .gap(px(10.0))
                        .child(field_row(
                            "Linux Socket Mark (SO_MARK)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.flags.socket_mark)
                                            .map(|m| m.to_string())
                                            .unwrap_or_default(),
                                    )
                                },
                                "例如：255（仅 Linux）",
                                is_ro,
                                true,
                                move |v| {
                                    store.update_draft(|d| {
                                        d.flags.socket_mark = v.trim().parse::<u32>().ok();
                                    })
                                },
                            ),
                        ))
                        .child(field_row(
                            "Linux 网络命名空间 (netns)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.netns)
                                            .unwrap_or_default(),
                                    )
                                },
                                "留空使用默认命名空间",
                                is_ro,
                                true,
                                move |v| {
                                    store.update_draft(|d| {
                                        d.netns = (!v.trim().is_empty()).then_some(v);
                                    })
                                },
                            ),
                        ))
                },
            ))
            .child(when(
                move || caps.supports_udp_broadcast_relay,
                move || {
                    form_bool(
                        is_phone,
                        "UDP 广播中继 (仅 Windows)",
                        Some(SharedString::from("支持局域网联机游戏广播发现")),
                        move || {
                            store
                                .editor_draft
                                .get()
                                .map(|d| d.flags.enable_udp_broadcast_relay)
                                .unwrap_or(false)
                        },
                        is_ro,
                        move |on| store.update_draft(|d| d.flags.enable_udp_broadcast_relay = on),
                    )
                },
            )),
    );

    let parse_csv = |raw: &str| -> Vec<String> {
        raw.split([',', '\n'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect()
    };

    let listeners_stun_card = section_card(
        "监听地址、STUN 服务器与访问白名单",
        None,
        view()
            .w_full()
            .gap(px(10.0))
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text("自定义 Listeners / Mapped Listeners / STUN / RPC 与端口白名单")
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg),
                    )
                    .child(app_button(
                        ButtonKind::Ghost,
                        ButtonSize::Xs,
                        move || {
                            SharedString::from(if show_listeners_stun.get() {
                                "收起"
                            } else {
                                "展开配置"
                            })
                        },
                        move || show_listeners_stun.update(|v| *v = !*v),
                    )),
            )
            .child(when(
                move || show_listeners_stun.get(),
                move || {
                    view()
                        .w_full()
                        .gap(px(10.0))
                        .child(field_row(
                            "监听地址列表 (listeners，逗号分隔)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .and_then(|d| d.listeners)
                                            .unwrap_or_default()
                                            .join(", "),
                                    )
                                },
                                "tcp://0.0.0.0:11010, udp://0.0.0.0:11010, wg://0.0.0.0:11011",
                                is_ro,
                                true,
                                move |v| {
                                    let list = parse_csv(&v);
                                    store.update_draft(|d| {
                                        d.listeners = (!list.is_empty()).then_some(list);
                                    });
                                },
                            ),
                        ))
                        .child(field_row(
                            "公网映射监听 (mapped_listeners，逗号分隔)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.mapped_listeners.join(", "))
                                            .unwrap_or_default(),
                                    )
                                },
                                "tcp://my.ddns.example:11010",
                                is_ro,
                                true,
                                move |v| {
                                    let list = parse_csv(&v);
                                    store.update_draft(|d| d.mapped_listeners = list);
                                },
                            ),
                        ))
                        .child(field_row(
                            "UDP STUN 服务器 (stun_servers)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.stun_servers.join(", "))
                                            .unwrap_or_default(),
                                    )
                                },
                                "stun.miwifi.com:3478, stun.cloudflare.com:3478",
                                is_ro,
                                true,
                                move |v| {
                                    let list = parse_csv(&v);
                                    store.update_draft(|d| d.stun_servers = list);
                                },
                            ),
                        ))
                        .child(field_row(
                            "TCP STUN 服务器 (tcp_stun_servers)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.tcp_stun_servers.join(", "))
                                            .unwrap_or_default(),
                                    )
                                },
                                "stun.cloudflare.com:3478",
                                is_ro,
                                true,
                                move |v| {
                                    let list = parse_csv(&v);
                                    store.update_draft(|d| d.tcp_stun_servers = list);
                                },
                            ),
                        ))
                        .child(field_row(
                            "IPv6 STUN 服务器 (stun_servers_v6)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.stun_servers_v6.join(", "))
                                            .unwrap_or_default(),
                                    )
                                },
                                "stun.miwifi.com:3478",
                                is_ro,
                                true,
                                move |v| {
                                    let list = parse_csv(&v);
                                    store.update_draft(|d| d.stun_servers_v6 = list);
                                },
                            ),
                        ))
                        .child(field_row(
                            "RPC Portal 白名单 (rpc_portal_whitelist)",
                            None,
                            app_input(
                                move || {
                                    SharedString::from(
                                        store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.rpc_portal_whitelist.join(", "))
                                            .unwrap_or_default(),
                                    )
                                },
                                "127.0.0.1/32, 10.126.126.0/24",
                                is_ro,
                                true,
                                move |v| {
                                    let list = parse_csv(&v);
                                    store.update_draft(|d| d.rpc_portal_whitelist = list);
                                },
                            ),
                        ))
                        .child(
                            view()
                                .w_full()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    field_row(
                                        "TCP 放行端口白名单 (tcp_whitelist)",
                                        None,
                                        app_input(
                                            move || {
                                                SharedString::from(
                                                    store
                                                        .editor_draft
                                                        .get()
                                                        .map(|d| d.tcp_whitelist.join(", "))
                                                        .unwrap_or_default(),
                                                )
                                            },
                                            "22, 80, 443",
                                            is_ro,
                                            true,
                                            move |v| {
                                                let list = parse_csv(&v);
                                                store.update_draft(|d| d.tcp_whitelist = list);
                                            },
                                        ),
                                    )
                                    .flex_1(),
                                )
                                .child(
                                    field_row(
                                        "UDP 放行端口白名单 (udp_whitelist)",
                                        None,
                                        app_input(
                                            move || {
                                                SharedString::from(
                                                    store
                                                        .editor_draft
                                                        .get()
                                                        .map(|d| d.udp_whitelist.join(", "))
                                                        .unwrap_or_default(),
                                                )
                                            },
                                            "53, 51820",
                                            is_ro,
                                            true,
                                            move |v| {
                                                let list = parse_csv(&v);
                                                store.update_draft(|d| d.udp_whitelist = list);
                                            },
                                        ),
                                    )
                                    .flex_1(),
                                ),
                        )
                },
            )),
    );

    view()
        .w_full()
        .gap(px(space::SECTION_GAP))
        .child(security_card)
        .child(p2p_relay_card)
        .child(tun_runtime_card)
        .child(listeners_stun_card)
        .into_element()
}

fn forwards_acl_section(store: AppStore, is_phone: bool) -> AnyElement {
    let is_ro = move || {
        store
            .editor_draft
            .get()
            .is_some_and(|d| d.permission.is_read_only())
    };
    let wg_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.vpn_portal.enabled)
            .unwrap_or(false)
    };
    let acl_on = move || {
        store
            .editor_draft
            .get()
            .map(|d| d.acl.enabled)
            .unwrap_or(false)
    };

    let pf_proto = signal(PortForwardProto::Tcp);
    let pf_bind_port = signal("8443".to_string());
    let pf_dst_ip = signal("10.126.126.1".to_string());
    let pf_dst_port = signal("443".to_string());
    let pf_comment = signal(String::new());

    let acl_rule_name = signal(String::new());
    let acl_ports = signal("22".to_string());
    let acl_action = signal(AclAction::Allow);
    let acl_chain = signal(AclChainType::Inbound);
    let acl_proto = signal(AclProtocol::Tcp);
    let acl_src = signal("*".to_string());
    let acl_dst = signal("*".to_string());
    let acl_editing_target: Signal<Option<(usize, usize)>> = signal(None);
    let acl_group_name = signal(String::new());
    let acl_group_secret = signal(String::new());
    let acl_member_input = signal(String::new());

    let wg_card = section_card(
        if is_phone {
            "WireGuard VPN 入口"
        } else {
            "WireGuard VPN 入口 (vpn_portal_config)"
        },
        None,
        view()
            .w_full()
            .gap(px(10.0))
            .child(form_bool(
                is_phone,
                "启用 WireGuard VPN 入口",
                Some(SharedString::from("允许原生 WireGuard 客户端免安装 EasyTier 接入虚拟网")),
                wg_on,
                is_ro,
                move |on| {
                    store.update_draft(|d| {
                        d.vpn_portal.enabled = on;
                        if on && d.vpn_portal.wireguard_private_key.is_none() {
                            d.vpn_portal.wireguard_private_key =
                                Some(generate_x25519_keypair().private_key);
                        }
                    })
                },
            ))
            .child(when(
                wg_on,
                move || {
                    view()
                        .w_full()
                        .gap(px(10.0))
                        .child(if is_phone {
                            view()
                                .w_full()
                                .gap(px(10.0))
                                .child(validated_field_row(
                                    store,
                                    "vpn_portal.wireguard_listen",
                                    "监听地址",
                                    true,
                                    None,
                                    move || {
                                        SharedString::from(
                                            store
                                                .editor_draft
                                                .get()
                                                .map(|d| d.vpn_portal.wireguard_listen)
                                                .unwrap_or_default(),
                                        )
                                    },
                                    "必填，如 0.0.0.0:22022",
                                    is_ro,
                                    true,
                                    None,
                                    move |v| {
                                        store.update_draft(|d| {
                                            d.vpn_portal.wireguard_listen = v
                                        })
                                    },
                                ))
                                .child(field_row(
                                    "公网 / DDNS 覆盖端点",
                                    None,
                                    app_input(
                                        move || {
                                            SharedString::from(
                                                store
                                                    .editor_draft
                                                    .get()
                                                    .and_then(|d| {
                                                        d.vpn_portal.external_endpoint_override
                                                    })
                                                    .unwrap_or_default(),
                                            )
                                        },
                                        "选填，如 vpn.example.com:22022",
                                        is_ro,
                                        true,
                                        move |v| {
                                            store.update_draft(|d| {
                                                d.vpn_portal.external_endpoint_override =
                                                    (!v.trim().is_empty()).then_some(v);
                                            })
                                        },
                                    ),
                                ))
                        } else {
                            view()
                                .flex_row()
                                .gap(px(10.0))
                                .child(
                                    validated_field_row(
                                        store,
                                        "vpn_portal.wireguard_listen",
                                        "监听地址 (wireguard_listen)",
                                        true,
                                        None,
                                        move || {
                                            SharedString::from(
                                                store
                                                    .editor_draft
                                                    .get()
                                                    .map(|d| d.vpn_portal.wireguard_listen)
                                                    .unwrap_or_default(),
                                            )
                                        },
                                        "必填，如 0.0.0.0:22022",
                                        is_ro,
                                        true,
                                        None,
                                        move |v| {
                                            store.update_draft(|d| {
                                                d.vpn_portal.wireguard_listen = v
                                            })
                                        },
                                    )
                                    .flex_1(),
                                )
                                .child(
                                    field_row(
                                        "公网 / DDNS 覆盖端点",
                                        None,
                                        app_input(
                                            move || {
                                                SharedString::from(
                                                    store
                                                        .editor_draft
                                                        .get()
                                                        .and_then(|d| {
                                                            d.vpn_portal.external_endpoint_override
                                                        })
                                                        .unwrap_or_default(),
                                                )
                                            },
                                            "选填，如 vpn.example.com:22022",
                                            is_ro,
                                            true,
                                            move |v| {
                                                store.update_draft(|d| {
                                                    d.vpn_portal.external_endpoint_override =
                                                        (!v.trim().is_empty()).then_some(v);
                                                })
                                            },
                                        ),
                                    )
                                    .flex_1(),
                                )
                        })
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(move || {
                                        let n = store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.vpn_portal.clients.len())
                                            .unwrap_or(0);
                                        SharedString::from(format!("已配置客户端：{n} / 64（可在「节点与路由 → VPN 入口」分发二维码）"))
                                    })
                                    .text_size(px(font_size::CAPTION))
                                    .text_color(theme::muted_fg),
                                )
                                .child(app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Xs,
                                    Icon::Refresh,
                                    "重置 X25519 密钥",
                                    move || {
                                        if !is_ro() {
                                            let kp = generate_x25519_keypair();
                                            store.update_draft(|d| {
                                                d.vpn_portal.wireguard_private_key = Some(kp.private_key);
                                            });
                                            store.show_toast("wg-key", ToastKind::Info, "已生成新 WireGuard X25519 密钥对");
                                        }
                                    },
                                )),
                        )
                },
            )),
    );

    let pfs_memo = computed(move || {
        store.editor_draft.with(|d| {
            d.as_ref()
                .map(|c| c.port_forwards.clone())
                .unwrap_or_default()
        })
    });

    let add_pf_action = move || {
        if is_ro() {
            return;
        }
        let bp = pf_bind_port.get_untracked().trim().parse::<u16>().unwrap_or(0);
        let dp = pf_dst_port.get_untracked().trim().parse::<u16>().unwrap_or(0);
        let dip = pf_dst_ip.get_untracked().trim().to_string();
        if bp == 0 || dp == 0 || dip.is_empty() {
            store.show_toast("pf-invalid", ToastKind::Warn, "请填写有效端口与目标 IP");
            return;
        }
        let cmt = pf_comment.get_untracked().trim().to_string();
        store.update_draft(|d| {
            d.port_forwards.push(PortForwardConfig {
                proto: pf_proto.get_untracked(),
                bind_ip: "127.0.0.1".into(),
                bind_port: bp,
                dst_ip: dip,
                dst_port: dp,
                comment: (!cmt.is_empty()).then_some(cmt),
            });
        });
        pf_comment.set(String::new());
    };

    let pf_card = section_card(
        if is_phone {
            "端口转发规则"
        } else {
            "端口转发规则 (port_forward)"
        },
        None,
        view()
            .w_full()
            .gap(px(10.0))
            .child(dynamic(move || {
                let pfs = pfs_memo.get();
                untracked(move || {
                    if pfs.is_empty() {
                        return text("未配置端口转发规则")
                            .text_size(px(font_size::CAPTION))
                            .text_color(theme::muted_fg)
                            .into_element();
                    }
                    let mut col = view().w_full().gap(px(6.0));
                    for (idx, pf) in pfs.into_iter().enumerate() {
                        let rule_text = format!(
                            "{} {}:{} → {}:{}",
                            pf.proto.as_str().to_uppercase(),
                            pf.bind_ip,
                            pf.bind_port,
                            pf.dst_ip,
                            pf.dst_port
                        );
                        col = col.child(
                            view()
                                .w_full()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px(px(10.0))
                                .py(px(7.0))
                                .rounded(px(radius::INSET))
                                .bg(theme::surface_inset)
                                .child(
                                    view()
                                        .gap(px(2.0))
                                        .child(
                                            text(SharedString::from(rule_text))
                                                .font_family(mono_font())
                                                .text_size(px(font_size::CAPTION))
                                                .text_color(theme::fg),
                                        )
                                        .child({
                                            let has_comment = pf.comment.is_some();
                                            let c = pf.comment.clone().unwrap_or_default();
                                            when(move || has_comment, move || {
                                                text(SharedString::from(c.clone()))
                                                    .text_size(px(11.5))
                                                    .text_color(theme::muted_fg)
                                            })
                                        }),
                                )
                                .child(when(
                                    move || !is_ro(),
                                    move || {
                                        app_button_icon(
                                            ButtonKind::Ghost,
                                            ButtonSize::Xs,
                                            Icon::Trash,
                                            "",
                                            move || {
                                                store.update_draft(|d| {
                                                    if idx < d.port_forwards.len() {
                                                        d.port_forwards.remove(idx);
                                                    }
                                                });
                                            },
                                        )
                                    },
                                )),
                        );
                    }
                    col.into_element()
                })
            }))
            .child(if is_phone {
                view()
                    .w_full()
                    .gap(px(8.0))
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(app_button(
                                ButtonKind::Outline,
                                ButtonSize::Sm,
                                move || SharedString::from(pf_proto.get().as_str().to_uppercase()),
                                move || {
                                    pf_proto.update(|p| {
                                        *p = match *p {
                                            PortForwardProto::Tcp => PortForwardProto::Udp,
                                            PortForwardProto::Udp => PortForwardProto::Tcp,
                                        };
                                    });
                                },
                            ))
                            .child(
                                app_input(
                                    move || SharedString::from(pf_bind_port.get()),
                                    "本机端口",
                                    is_ro,
                                    true,
                                    move |v| pf_bind_port.set(v),
                                )
                                .flex_1(),
                            )
                            .child(
                                app_input(
                                    move || SharedString::from(pf_dst_port.get()),
                                    "目标端口",
                                    is_ro,
                                    true,
                                    move |v| pf_dst_port.set(v),
                                )
                                .flex_1(),
                            ),
                    )
                    .child(app_input(
                        move || SharedString::from(pf_dst_ip.get()),
                        "目标虚拟 IP (如 10.126.126.1)",
                        is_ro,
                        true,
                        move |v| pf_dst_ip.set(v),
                    ))
                    .child(
                        view()
                            .w_full()
                            .flex_row()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                app_input(
                                    move || SharedString::from(pf_comment.get()),
                                    "备注（可选）",
                                    is_ro,
                                    false,
                                    move |v| pf_comment.set(v),
                                )
                                .flex_1(),
                            )
                            .child(app_button_icon(
                                ButtonKind::Default,
                                ButtonSize::Md,
                                Icon::Plus,
                                "添加",
                                add_pf_action,
                            )),
                    )
            } else {
                view()
                    .w_full()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(app_button(
                        ButtonKind::Outline,
                        ButtonSize::Sm,
                        move || SharedString::from(pf_proto.get().as_str().to_uppercase()),
                        move || {
                            pf_proto.update(|p| {
                                *p = match *p {
                                    PortForwardProto::Tcp => PortForwardProto::Udp,
                                    PortForwardProto::Udp => PortForwardProto::Tcp,
                                };
                            });
                        },
                    ))
                    .child(
                        app_input(
                            move || SharedString::from(pf_bind_port.get()),
                            "本机端口",
                            is_ro,
                            true,
                            move |v| pf_bind_port.set(v),
                        )
                        .w(px(90.0)),
                    )
                    .child(
                        app_input(
                            move || SharedString::from(pf_dst_ip.get()),
                            "目标虚拟 IP",
                            is_ro,
                            true,
                            move |v| pf_dst_ip.set(v),
                        )
                        .flex_1(),
                    )
                    .child(
                        app_input(
                            move || SharedString::from(pf_dst_port.get()),
                            "目标端口",
                            is_ro,
                            true,
                            move |v| pf_dst_port.set(v),
                        )
                        .w(px(90.0)),
                    )
                    .child(
                        app_input(
                            move || SharedString::from(pf_comment.get()),
                            "备注",
                            is_ro,
                            false,
                            move |v| pf_comment.set(v),
                        )
                        .w(px(120.0)),
                    )
                    .child(app_button_icon(
                        ButtonKind::Default,
                        ButtonSize::Md,
                        Icon::Plus,
                        "添加",
                        add_pf_action,
                    ))
            }),
    );

    let acl_card = section_card(
        "访问控制策略 (ACL v1)",
        None,
        view()
            .test_id("editor-acl-card")
            .w_full()
            .gap(px(10.0))
            .child(form_bool(
                is_phone,
                "启用 ACL 防火墙策略",
                Some(SharedString::from("支持按分组与端口细粒度控制入站/出站/子网转发流量")),
                acl_on,
                is_ro,
                move |on| store.update_draft(|d| d.acl.enabled = on),
            ))
            .child(when(
                acl_on,
                move || {
                    view()
                        .w_full()
                        .gap(px(12.0))
                        .child(field_row(
                            if is_phone {
                                "入站默认动作"
                            } else {
                                "入站默认动作 (default_inbound_action)"
                            },
                            None,
                            segmented_control(
                                vec![
                                    SegmentOption::new("allow", "默认放行 (Allow)"),
                                    SegmentOption::new("drop", "默认丢弃 (Drop)"),
                                ],
                                move || {
                                    SharedString::from(
                                        match store
                                            .editor_draft
                                            .get()
                                            .map(|d| d.acl.default_inbound_action)
                                            .unwrap_or(AclAction::Allow)
                                        {
                                            AclAction::Drop => "drop",
                                            _ => "allow",
                                        },
                                    )
                                },
                                false,
                                move |sel| {
                                    if is_ro() {
                                        return;
                                    }
                                    let act = if sel.as_ref() == "drop" {
                                        AclAction::Drop
                                    } else {
                                        AclAction::Allow
                                    };
                                    store.update_draft(|d| {
                                        d.acl.default_inbound_action = act;
                                        for c in &mut d.acl.chains {
                                            if c.chain_type == AclChainType::Inbound {
                                                c.default_action = act;
                                            }
                                        }
                                    });
                                },
                            ),
                        ))
                        .child({
                            let chains_memo = computed(move || {
                                store.editor_draft.with(|d| {
                                    d.as_ref()
                                        .map(|c| c.acl.chains.clone())
                                        .unwrap_or_default()
                                })
                            });
                            dynamic(move || {
                                let chains = chains_memo.get();
                                untracked(move || {
                                    let mut col = view().w_full().gap(px(6.0));
                                    let mut any_rule = false;
                                    for (c_idx, chain) in chains.into_iter().enumerate() {
                                        let chain_type = chain.chain_type;
                                        for (r_idx, rule) in chain.rules.into_iter().enumerate() {
                                            any_rule = true;
                                            let tone = match rule.action {
                                                AclAction::Allow => Tone::Connected,
                                                AclAction::Drop => Tone::Error,
                                                AclAction::Noop => Tone::Neutral,
                                            };
                                            let src_str = if !rule.source_groups.is_empty() {
                                                format!("@{}", rule.source_groups.join(",@"))
                                            } else if !rule.source_ips.is_empty() {
                                                rule.source_ips.join(",")
                                            } else {
                                                "*".to_string()
                                            };
                                            let dst_str = if !rule.destination_groups.is_empty() {
                                                format!("@{}", rule.destination_groups.join(",@"))
                                            } else if !rule.destination_ips.is_empty() {
                                                rule.destination_ips.join(",")
                                            } else {
                                                "*".to_string()
                                            };
                                            let edit_name = rule.name.clone();
                                            let edit_ports = rule.ports.join(",");
                                            let edit_action = rule.action;
                                            let edit_proto = rule.protocol;
                                            let edit_src = src_str.clone();
                                            let edit_dst = dst_str.clone();
                                            let summary_meta = format!(
                                                "{} · {} :{} ({} → {})",
                                                chain_type.as_toml_str(),
                                                rule.protocol.as_toml_str(),
                                                if rule.ports.is_empty() {
                                                    "*".to_string()
                                                } else {
                                                    rule.ports.join(",")
                                                },
                                                src_str,
                                                dst_str
                                            );
                                            col = col.child(
                                                view()
                                                    .w_full()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(6.0))
                                                    .px(px(10.0))
                                                    .py(px(7.0))
                                                    .rounded(px(radius::INSET))
                                                    .bg(theme::surface_inset)
                                                    .child(
                                                        view()
                                                            .flex_1()
                                                            .min_w(px(140.0))
                                                            .gap(px(2.0))
                                                            .child(
                                                                view()
                                                                    .flex_row()
                                                                    .items_center()
                                                                    .gap(px(6.0))
                                                                    .child(status_pill(
                                                                        tone,
                                                                        SharedString::from(
                                                                            rule.action
                                                                                .as_toml_str(),
                                                                        ),
                                                                        false,
                                                                    ))
                                                                    .child(
                                                                        text(SharedString::from(
                                                                            rule.name,
                                                                        ))
                                                                        .text_size(px(
                                                                            font_size::CAPTION,
                                                                        ))
                                                                        .font_weight(
                                                                            FontWeight::MEDIUM,
                                                                        )
                                                                        .text_color(theme::fg),
                                                                    ),
                                                            )
                                                            .child(
                                                                text(SharedString::from(
                                                                    summary_meta,
                                                                ))
                                                                .font_family(mono_font())
                                                                .text_size(px(11.0))
                                                                .text_color(theme::muted_fg),
                                                            ),
                                                    )
                                                    .child(when(
                                                        move || !is_ro(),
                                                        move || {
                                                            let en = edit_name.clone();
                                                            let ep = edit_ports.clone();
                                                            let es = edit_src.clone();
                                                            let ed = edit_dst.clone();
                                                            view()
                                                                .flex_row()
                                                                .items_center()
                                                                .gap(px(4.0))
                                                                .child(app_button_icon(
                                                                    ButtonKind::Ghost,
                                                                    ButtonSize::Xs,
                                                                    Icon::Edit,
                                                                    "",
                                                                    move || {
                                                                        acl_rule_name
                                                                            .set(en.clone());
                                                                        acl_ports.set(ep.clone());
                                                                        acl_action.set(edit_action);
                                                                        acl_chain.set(chain_type);
                                                                        acl_proto.set(edit_proto);
                                                                        acl_src.set(es.clone());
                                                                        acl_dst.set(ed.clone());
                                                                        acl_editing_target.set(
                                                                            Some((c_idx, r_idx)),
                                                                        );
                                                                    },
                                                                ))
                                                                .child(app_button_icon(
                                                                    ButtonKind::Ghost,
                                                                    ButtonSize::Xs,
                                                                    Icon::Trash,
                                                                    "",
                                                                    move || {
                                                                        if acl_editing_target
                                                                            .get_untracked()
                                                                            == Some((c_idx, r_idx))
                                                                        {
                                                                            acl_editing_target
                                                                                .set(None);
                                                                        }
                                                                        store.update_draft(|d| {
                                                                            if let Some(ch) = d
                                                                                .acl
                                                                                .chains
                                                                                .get_mut(c_idx)
                                                                                && r_idx
                                                                                    < ch.rules.len()
                                                                            {
                                                                                ch.rules
                                                                                    .remove(r_idx);
                                                                            }
                                                                        });
                                                                    },
                                                                ))
                                                        },
                                                    )),
                                            );
                                        }
                                    }
                                    if !any_rule {
                                        return text("暂无 ACL 规则，请在下方添加")
                                            .text_size(px(font_size::CAPTION))
                                            .text_color(theme::muted_fg)
                                            .into_element();
                                    }
                                    col.into_element()
                                })
                            })
                        })
                        .child(
                            view()
                                .w_full()
                                .gap(px(8.0))
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            app_input(
                                                move || SharedString::from(acl_rule_name.get()),
                                                "规则名称（如 Allow SSH）",
                                                is_ro,
                                                false,
                                                move |v| acl_rule_name.set(v),
                                            )
                                            .test_id("editor-acl-rule-name")
                                            .flex_1(),
                                        )
                                        .child(app_button(
                                            ButtonKind::Outline,
                                            ButtonSize::Sm,
                                            move || {
                                                SharedString::from(acl_chain.get().as_toml_str())
                                            },
                                            move || {
                                                acl_chain.update(|c| {
                                                    *c = match *c {
                                                        AclChainType::Inbound => {
                                                            AclChainType::Outbound
                                                        }
                                                        AclChainType::Outbound => {
                                                            AclChainType::Forward
                                                        }
                                                        AclChainType::Forward => {
                                                            AclChainType::Inbound
                                                        }
                                                    };
                                                });
                                            },
                                        ))
                                        .child(app_button(
                                            ButtonKind::Outline,
                                            ButtonSize::Sm,
                                            move || {
                                                SharedString::from(acl_proto.get().as_toml_str())
                                            },
                                            move || {
                                                acl_proto.update(|p| {
                                                    *p = match *p {
                                                        AclProtocol::Tcp => AclProtocol::Udp,
                                                        AclProtocol::Udp => AclProtocol::Icmp,
                                                        AclProtocol::Icmp => AclProtocol::Any,
                                                        _ => AclProtocol::Tcp,
                                                    };
                                                });
                                            },
                                        ))
                                        .child(app_button(
                                            ButtonKind::Outline,
                                            ButtonSize::Sm,
                                            move || {
                                                SharedString::from(acl_action.get().as_toml_str())
                                            },
                                            move || {
                                                acl_action.update(|a| {
                                                    *a = match *a {
                                                        AclAction::Allow => AclAction::Drop,
                                                        AclAction::Drop => AclAction::Noop,
                                                        AclAction::Noop => AclAction::Allow,
                                                    };
                                                });
                                            },
                                        )),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            app_input(
                                                move || SharedString::from(acl_src.get()),
                                                "源 (* / IP / @group)",
                                                is_ro,
                                                true,
                                                move |v| acl_src.set(v),
                                            )
                                            .flex_1(),
                                        )
                                        .child(
                                            app_input(
                                                move || SharedString::from(acl_dst.get()),
                                                "目标 (* / IP / @group)",
                                                is_ro,
                                                true,
                                                move |v| acl_dst.set(v),
                                            )
                                            .flex_1(),
                                        )
                                        .child(
                                            app_input(
                                                move || SharedString::from(acl_ports.get()),
                                                "端口 (22,443)",
                                                is_ro,
                                                true,
                                                move |v| acl_ports.set(v),
                                            )
                                            .w(px(110.0)),
                                        )
                                        .child(
                                            app_button_icon(
                                                ButtonKind::Default,
                                                ButtonSize::Md,
                                                Icon::Plus,
                                                move || {
                                                    SharedString::from(
                                                        if acl_editing_target.get().is_some() {
                                                            "保存规则"
                                                        } else {
                                                            "添加规则"
                                                        },
                                                    )
                                                },
                                                move || {
                                                    if is_ro() {
                                                        return;
                                                    }
                                                    let name =
                                                        acl_rule_name.get_untracked().trim().to_string();
                                                    let name = if name.is_empty() {
                                                        "Custom Rule".to_string()
                                                    } else {
                                                        name
                                                    };
                                                    let ports: Vec<String> = acl_ports
                                                        .get_untracked()
                                                        .split(',')
                                                        .map(|s| s.trim().to_string())
                                                        .filter(|s| !s.is_empty())
                                                        .collect();
                                                    let target_chain = acl_chain.get_untracked();
                                                    let intent = AclIntentRule {
                                                        name,
                                                        enabled: true,
                                                        chain_type: target_chain,
                                                        action: acl_action.get_untracked(),
                                                        protocol: acl_proto.get_untracked(),
                                                        ports,
                                                        source: acl_src.get_untracked(),
                                                        destination: acl_dst.get_untracked(),
                                                    };
                                                    let editing = acl_editing_target.get_untracked();
                                                    store.update_draft(|d| {
                                                        if let Some((old_c, old_r)) = editing
                                                            && let Some(ch) =
                                                                d.acl.chains.get_mut(old_c)
                                                            && old_r < ch.rules.len()
                                                        {
                                                            ch.rules.remove(old_r);
                                                        }
                                                        let built = AclConfig::from_intent_rules(
                                                            true,
                                                            d.acl.default_inbound_action,
                                                            &[intent],
                                                            d.acl.group.clone(),
                                                        );
                                                        if let Some(new_chain) = built
                                                            .chains
                                                            .into_iter()
                                                            .find(|c| c.chain_type == target_chain)
                                                        {
                                                            if let Some(dst) = d
                                                                .acl
                                                                .chains
                                                                .iter_mut()
                                                                .find(|c| {
                                                                    c.chain_type == target_chain
                                                                })
                                                            {
                                                                dst.rules.extend(new_chain.rules);
                                                            } else {
                                                                d.acl.chains.push(AclChain {
                                                                    ..new_chain
                                                                });
                                                            }
                                                        }
                                                    });
                                                    acl_rule_name.set(String::new());
                                                    acl_editing_target.set(None);
                                                },
                                            )
                                            .test_id("editor-acl-add-rule-btn"),
                                        ),
                                ),
                        )
                        .child(hairline())
                        .child(
                            view()
                                .test_id("editor-acl-groups")
                                .w_full()
                                .gap(px(8.0))
                                .child(
                                    text("ACL 安全分组 ([acl.group])")
                                        .text_size(px(font_size::CAPTION))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme::fg),
                                )
                                .child({
                                    let grp_memo = computed(move || {
                                        store.editor_draft.with(|d| {
                                            d.as_ref()
                                                .map(|c| c.acl.group.clone())
                                                .unwrap_or_default()
                                        })
                                    });
                                    dynamic(move || {
                                        let grp = grp_memo.get();
                                        untracked(move || {
                                            let mut col = view().w_full().gap(px(6.0));
                                            for (idx, decl) in grp.declares.into_iter().enumerate()
                                            {
                                                col = col.child(
                                                    view()
                                                        .w_full()
                                                        .flex_row()
                                                        .items_center()
                                                        .justify_between()
                                                        .px(px(10.0))
                                                        .py(px(6.0))
                                                        .rounded(px(radius::INSET))
                                                        .bg(theme::surface_inset)
                                                        .child(
                                                            text(SharedString::from(format!(
                                                                "声明分组 @{} (secret: {} chars)",
                                                                decl.group_name,
                                                                decl.group_secret.len()
                                                            )))
                                                            .font_family(mono_font())
                                                            .text_size(px(11.5))
                                                            .text_color(theme::fg),
                                                        )
                                                        .child(when(
                                                            move || !is_ro(),
                                                            move || {
                                                                app_button_icon(
                                                                    ButtonKind::Ghost,
                                                                    ButtonSize::Xs,
                                                                    Icon::Trash,
                                                                    "",
                                                                    move || {
                                                                        store.update_draft(|d| {
                                                                            if idx
                                                                                < d.acl
                                                                                    .group
                                                                                    .declares
                                                                                    .len()
                                                                            {
                                                                                d.acl
                                                                                    .group
                                                                                    .declares
                                                                                    .remove(idx);
                                                                            }
                                                                        });
                                                                    },
                                                                )
                                                            },
                                                        )),
                                                );
                                            }
                                            if !grp.members.is_empty() {
                                                let mut chips = view()
                                                    .flex_row()
                                                    .flex_wrap()
                                                    .items_center()
                                                    .gap(px(6.0))
                                                    .child(
                                                        text("本机所属分组：")
                                                            .text_size(px(font_size::CAPTION))
                                                            .text_color(theme::muted_fg),
                                                    );
                                                for (m_idx, mem) in
                                                    grp.members.into_iter().enumerate()
                                                {
                                                    chips = chips.child(app_button(
                                                        ButtonKind::Outline,
                                                        ButtonSize::Xs,
                                                        SharedString::from(format!("@{mem} ×")),
                                                        move || {
                                                            if !is_ro() {
                                                                store.update_draft(|d| {
                                                                    if m_idx
                                                                        < d.acl.group.members.len()
                                                                    {
                                                                        d.acl
                                                                            .group
                                                                            .members
                                                                            .remove(m_idx);
                                                                    }
                                                                });
                                                            }
                                                        },
                                                    ));
                                                }
                                                col = col.child(chips);
                                            }
                                            col.into_element()
                                        })
                                    })
                                })
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            app_input(
                                                move || SharedString::from(acl_group_name.get()),
                                                "分组名 (如 admin)",
                                                is_ro,
                                                true,
                                                move |v| acl_group_name.set(v),
                                            )
                                            .test_id("editor-acl-group-name")
                                            .w(px(140.0)),
                                        )
                                        .child(
                                            app_input(
                                                move || SharedString::from(acl_group_secret.get()),
                                                "分组密钥",
                                                is_ro,
                                                true,
                                                move |v| acl_group_secret.set(v),
                                            )
                                            .test_id("editor-acl-group-secret")
                                            .flex_1(),
                                        )
                                        .child(
                                            app_button_icon(
                                                ButtonKind::Default,
                                                ButtonSize::Sm,
                                                Icon::Plus,
                                                "声明分组",
                                                move || {
                                                    let gn = acl_group_name
                                                        .get_untracked()
                                                        .trim()
                                                        .to_string();
                                                    let gs = acl_group_secret
                                                        .get_untracked()
                                                        .trim()
                                                        .to_string();
                                                    if gn.is_empty() || is_ro() {
                                                        return;
                                                    }
                                                    let secret = if gs.is_empty() {
                                                        generate_random_secret(12)
                                                    } else {
                                                        gs
                                                    };
                                                    store.update_draft(|d| {
                                                        d.acl.group.declares.push(
                                                            AclGroupDeclaration {
                                                                group_name: gn,
                                                                group_secret: secret,
                                                            },
                                                        );
                                                    });
                                                    acl_group_name.set(String::new());
                                                    acl_group_secret.set(String::new());
                                                },
                                            )
                                            .test_id("editor-acl-add-group-btn"),
                                        ),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(
                                            app_input(
                                                move || SharedString::from(acl_member_input.get()),
                                                "加入分组名 (如 ops)",
                                                is_ro,
                                                true,
                                                move |v| acl_member_input.set(v),
                                            )
                                            .flex_1(),
                                        )
                                        .child(app_button_icon(
                                            ButtonKind::Default,
                                            ButtonSize::Sm,
                                            Icon::Plus,
                                            "加入分组",
                                            move || {
                                                let mem = acl_member_input
                                                    .get_untracked()
                                                    .trim()
                                                    .trim_start_matches('@')
                                                    .to_string();
                                                if mem.is_empty() || is_ro() {
                                                    return;
                                                }
                                                store.update_draft(|d| {
                                                    if !d.acl.group.members.contains(&mem) {
                                                        d.acl.group.members.push(mem);
                                                    }
                                                });
                                                acl_member_input.set(String::new());
                                            },
                                        )),
                                ),
                        )
                },
            )),
    );

    view()
        .w_full()
        .gap(px(space::SECTION_GAP))
        .child(wg_card)
        .child(pf_card)
        .child(acl_card)
        .into_element()
}

fn toml_section(store: AppStore, is_phone: bool) -> AnyElement {
    let ro = computed(move || {
        store
            .editor_draft
            .with(|d| d.as_ref().is_some_and(|c| c.permission.is_read_only()))
    });
    let toml_err_memo = computed(move || store.editor_toml_error.get());

    let surface = if is_phone {
        mobile_card().p(px(16.0)).gap(px(10.0))
    } else {
        card().p(px(14.0)).gap(px(10.0))
    };

    surface
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    text("TOML 配置源码")
                        .text_size(px(font_size::LABEL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme::fg),
                )
                .child(
                    view()
                        .flex_row()
                        .gap(px(8.0))
                        .child(app_button_icon(
                            ButtonKind::Default,
                            ButtonSize::Sm,
                            Icon::Copy,
                            if is_phone { "复制" } else { "复制 TOML" },
                            move || {
                                store.copy_text(
                                    store.editor_toml_text.get_untracked(),
                                    "copy-toml",
                                    "已复制 TOML 配置",
                                );
                            },
                        ))
                        .child(when(
                            move || !is_phone,
                            move || {
                                app_button_icon(
                                    ButtonKind::Default,
                                    ButtonSize::Sm,
                                    Icon::Download,
                                    "导出 .toml",
                                    move || {
                                        let content = store.editor_toml_text.get_untracked();
                                        let default_name = store
                                            .editor_draft
                                            .get_untracked()
                                            .map(|d| format!("{}.toml", d.instance_name))
                                            .unwrap_or_else(|| "easytier.toml".to_string());
                                        store.spawn_app(async move {
                                            if let Ok(Some(path)) = file_dialog()
                                                .file_name(default_name)
                                                .filter(FileFilter::new("TOML", ["toml"]))
                                                .save_file()
                                                .await
                                                && std::fs::write(&path, content).is_ok()
                                            {
                                                store.show_toast(
                                                    "export-toml",
                                                    ToastKind::Success,
                                                    "已导出 .toml 文件",
                                                );
                                            }
                                        });
                                    },
                                )
                            },
                        )),
                ),
        )
        .child(when(
            move || toml_err_memo.with(|e| e.is_some()),
            move || {
                alert_banner(
                    Tone::Error,
                    move || {
                        let err = toml_err_memo.get().unwrap_or_default();
                        SharedString::from(format!("TOML 语法错误：{err}"))
                    },
                    None,
                )
            },
        ))
        .child(toml_editor_widget(
            store,
            move || ro.get(),
            if is_phone { 340.0 } else { 460.0 },
        ))
        .into_element()
}

fn toml_editor_widget(
    store: AppStore,
    read_only: impl IntoReactive<bool>,
    height_pt: f32,
) -> View {
    let ro_rx = read_only.into_reactive();
    let ro_for_ed = ro_rx.clone();
    let ro_for_cb = ro_rx;
    let has_toml_err = move || store.editor_toml_error.get().is_some();

    view()
        .w_full()
        .h(px(height_pt))
        .rounded(px(radius::INSET))
        .border_1()
        .border_color(move || {
            if has_toml_err() {
                theme::status_error()
            } else {
                theme::border()
            }
        })
        .bg(theme::surface_inset)
        .overflow_hidden()
        .child(
            code_editor()
                .value(move || Some(SharedString::from(store.editor_toml_text.get())))
                .language(Some(SharedString::from("toml")))
                .read_only(move || ro_for_ed.get())
                .line_numbers(true)
                .soft_wrap(true)
                .font_size(px(12.5))
                .line_height(px(19.0))
                .on_change(move |val: &SharedString| {
                    if !ro_for_cb.get() {
                        store.update_editor_toml(val.to_string());
                    }
                })
                .w_full()
                .h_full(),
        )
}

// ============================================================================
// Layout & Validation Micro-Helpers
// ============================================================================

fn attempt_desktop_commit_save(store: AppStore, reconnect_now: bool) {
    if store.editor_toml_error.get_untracked().is_some() {
        store.request_save_editor();
        return;
    }
    if let Some(draft) = store.editor_draft.get_untracked()
        && !draft.validate(store.target_platform().os_hint()).is_valid()
    {
        store.request_save_editor();
        return;
    }
    store.commit_editor_save(reconnect_now);
}

fn editor_has_error_prefix(store: AppStore, prefix: &'static str) -> bool {
    store
        .editor_field_errors
        .with(|m| m.keys().any(|k| k.starts_with(prefix)))
}

fn first_editor_error_with_prefix(store: AppStore, prefix: &'static str) -> Option<String> {
    store.editor_field_errors.with(|m| {
        m.iter()
            .find(|(k, _)| k.starts_with(prefix))
            .map(|(_, v)| v.clone())
    })
}

fn first_phone_subpage_for_errors(store: AppStore) -> Option<PhoneEditorPage> {
    store.editor_field_errors.with_untracked(|errs| {
        if errs.is_empty() {
            return None;
        }
        // If any root-level Phone field has an error, stay on Root so the user sees it inline.
        let has_root_err = errs.keys().any(|k| {
            matches!(
                k.as_str(),
                "network_name"
                    | "hostname"
                    | "ipv4"
                    | "dhcp_ipv4_cidr"
                    | "ipv6"
                    | "dhcp_ipv6_cidr"
                    | "secure_mode.local_private_key"
            )
        });
        if has_root_err {
            return None;
        }
        if errs.keys().any(|k| k.starts_with("peers")) {
            Some(PhoneEditorPage::Peers)
        } else if errs.keys().any(|k| {
            k.starts_with("proxy_networks")
                || k.starts_with("routes")
                || k.starts_with("exit_nodes")
                || k.starts_with("dns")
        }) {
            Some(PhoneEditorPage::Routing)
        } else if errs.keys().any(|k| {
            k.starts_with("listeners")
                || k.starts_with("mapped_listeners")
                || k.starts_with("flags")
                || k.starts_with("stun")
        }) {
            Some(PhoneEditorPage::Transport)
        } else if errs.keys().any(|k| {
            k.starts_with("port_forwards")
                || k.starts_with("socks5_proxy")
                || k.starts_with("vpn_portal")
                || k.starts_with("acl")
        }) {
            Some(PhoneEditorPage::ForwardsAcl)
        } else if errs.contains_key("toml") {
            Some(PhoneEditorPage::Toml)
        } else {
            None
        }
    })
}

#[allow(clippy::too_many_arguments)]
fn validated_field_row(
    store: AppStore,
    field_key: &'static str,
    label: &'static str,
    required: bool,
    help: Option<(&'static str, &'static str)>,
    value: impl IntoReactive<SharedString>,
    placeholder: &'static str,
    disabled: impl IntoReactive<bool>,
    monospace: bool,
    test_id: Option<&'static str>,
    on_change: impl Fn(String) + 'static,
) -> View {
    let trailing = help.map(|(ht, hb)| help_popover_trigger(ht, hb).into_element());
    let err_for_field = move || store.editor_field_error(field_key).map(SharedString::from);
    let err_for_inp = move || store.editor_field_error(field_key).map(SharedString::from);
    let mut inp = app_validated_input(
        value,
        placeholder,
        disabled,
        monospace,
        err_for_inp,
        on_change,
    );
    if let Some(tid) = test_id {
        inp = inp.test_id(tid);
    }
    app_form_field(label, required, trailing, err_for_field, inp)
}

#[allow(clippy::too_many_arguments)]
fn phone_validated_input_row(
    store: AppStore,
    field_key: &'static str,
    label: &'static str,
    required: bool,
    value: impl IntoReactive<SharedString>,
    placeholder: &'static str,
    disabled: impl IntoReactive<bool>,
    monospace: bool,
    test_id: Option<&'static str>,
    on_change: impl Fn(String) + 'static,
) -> AnyElement {
    let err_for_field = move || store.editor_field_error(field_key).map(SharedString::from);
    let err_for_inp = move || store.editor_field_error(field_key).map(SharedString::from);
    let mut inp = app_validated_input(
        value,
        placeholder,
        disabled,
        monospace,
        err_for_inp,
        on_change,
    );
    if let Some(tid) = test_id {
        inp = inp.test_id(tid);
    }
    view()
        .w_full()
        .px(px(16.0))
        .py(px(10.0))
        .child(app_form_field(label, required, None, err_for_field, inp))
        .into_element()
}

fn section_card(
    title: &'static str,
    help: Option<(&'static str, &'static str)>,
    body: impl IntoElement,
) -> View {
    let trailing = help.map(|(ht, hb)| help_popover_trigger(ht, hb).into_element());
    let container = if theme::detect_device_form() == DeviceForm::Phone {
        mobile_card().p(px(16.0)).gap(px(12.0)).child(body)
    } else {
        card().p(px(16.0)).gap(px(12.0)).child(body)
    };
    view()
        .w_full()
        .gap(px(8.0))
        .child(section_head(title, trailing))
        .child(container)
}

fn field_row(
    label: &'static str,
    help: Option<(&'static str, &'static str)>,
    control: impl IntoElement,
) -> View {
    let mut top = view().flex_row().items_center().gap(px(6.0)).child(
        text(label)
            .text_size(px(font_size::CAPTION))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme::muted_fg),
    );
    if let Some((ht, hb)) = help {
        top = top.child(help_popover_trigger(ht, hb));
    }
    view().w_full().gap(px(5.0)).child(top).child(control)
}

fn phone_input_row(
    label: &'static str,
    value: impl IntoReactive<SharedString>,
    placeholder: &'static str,
    disabled: impl IntoReactive<bool>,
    monospace: bool,
    on_change: impl Fn(String) + 'static,
) -> AnyElement {
    view()
        .w_full()
        .px(px(16.0))
        .py(px(10.0))
        .gap(px(6.0))
        .child(
            text(label)
                .text_size(px(font_size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme::muted_fg),
        )
        .child(app_input(value, placeholder, disabled, monospace, on_change))
        .into_element()
}

/// Inline VPN Coexistence Mode (`no_tun` + local SOCKS5) helper panel inside Config Editor.
fn editor_coexistence_inline_panel(
    store: AppStore,
    is_phone: bool,
    is_ro: impl Fn() -> bool + Copy + 'static,
) -> View {
    let socks_inp = app_input(
        move || {
            SharedString::from(
                store
                    .editor_draft
                    .get()
                    .and_then(|d| d.socks5_proxy)
                    .unwrap_or_default(),
            )
        },
        SharedString::from(DEFAULT_COEXISTENCE_SOCKS5_URI),
        is_ro,
        true,
        move |v| {
            store.update_draft(|d| {
                d.socks5_proxy = (!v.trim().is_empty()).then_some(v);
            });
        },
    )
    .test_id("editor-coexistence-socks5-input");

    let clash_btn = app_button_icon(
        ButtonKind::Default,
        ButtonSize::Sm,
        Icon::Copy,
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "复制 Clash / Mihomo 规则"
            } else {
                "Copy Clash / Mihomo Rules"
            })
        },
        move || {
            if let Some(draft) = store.editor_draft.get_untracked() {
                store.copy_coexistence_clash_rules(&draft);
            }
        },
    )
    .test_id("editor-copy-clash-rules");

    let singbox_btn = app_button_icon(
        ButtonKind::Default,
        ButtonSize::Sm,
        Icon::Copy,
        move || {
            SharedString::from(if store.language() == Language::ZhCn {
                "复制 sing-box 规则"
            } else {
                "Copy sing-box Rules"
            })
        },
        move || {
            if let Some(draft) = store.editor_draft.get_untracked() {
                store.copy_coexistence_singbox_rules(&draft);
            }
        },
    )
    .test_id("editor-copy-singbox-rules");

    let actions: View = if is_phone {
        view()
            .w_full()
            .gap(px(6.0))
            .child(clash_btn.w_full())
            .child(singbox_btn.w_full())
    } else {
        view()
            .w_full()
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(clash_btn)
            .child(singbox_btn)
    };

    view()
        .test_id("editor-coexistence-panel")
        .w_full()
        .px(px(if is_phone { 16.0 } else { 12.0 }))
        .py(px(10.0))
        .rounded(px(if is_phone { 0.0 } else { radius::INSET }))
        .bg(theme::surface_inset)
        .gap(px(8.0))
        .child(
            text(move || {
                if store.language() == Language::ZhCn {
                    "连接后复制 Clash 规则，在 Paws 的「配置覆写 → 组网」中导入。请监听 127.0.0.1。鸿蒙版 Paws 还可转发 UDP、ping 和解析节点名（.et.net）。"
                } else {
                    "Connect, then copy Clash rules into Paws → Overrides → Mesh. Bind to 127.0.0.1. Paws on HarmonyOS also supports UDP, ping and .et.net names."
                }
            })
            .text_size(px(font_size::MICRO))
            .text_color(theme::muted_fg),
        )
        .child(socks_inp)
        .child(actions)
}
