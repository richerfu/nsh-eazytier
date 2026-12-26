//! Crisp vector SVG QR code display with guaranteed high-contrast white quiet zone
//! in both Light and Dark appearances.

use nsh_core::{element::ImageSrc, prelude::*};

use super::theme::{self, radius};

/// Renders a pre-generated SVG QR code string (from `easytier_gui_core::render_qr_svg`)
/// inside a crisp white quiet-zone container so phone cameras scan reliably in Dark mode too.
pub fn qr_code_view(
    svg_markup: impl IntoReactive<SharedString>,
    size_pt: f32,
    caption: Option<SharedString>,
) -> View {
    let svg_rx = svg_markup.into_reactive();

    let mut box_view = view()
        .items_center()
        .justify_center()
        .gap_2()
        .child(
            view()
                .p_3()
                .rounded(px(radius::INSET))
                .bg(white())
                .border_1()
                .border_color(theme::border)
                .items_center()
                .justify_center()
                .child(
                    svg(move || ImageSrc::svg_markup(&svg_rx.get()))
                        .size(px(size_pt)),
                ),
        );

    if let Some(cap) = caption {
        box_view = box_view.child(
            text(cap)
                .font_family(theme::mono_font)
                .tabular_nums()
                .text_size(px(theme::font_size::CAPTION))
                .text_color(theme::muted_fg),
        );
    }

    box_view
}
