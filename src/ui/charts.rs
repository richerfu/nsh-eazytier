//! Native Rust `nsh_base::plot` throughput charts & slim mobile sparklines for EasyTier.
//!
//! Draws dual RX (`traffic_rx`) / TX (`traffic_tx`) time-series with zero JS overhead.

use easytier_gui_core::TrafficSample;
use nsh_base::plot::{Curve, Scale, area, grid, line, plot};
use nsh_core::{
    element::{RowAccessor, Rows},
    prelude::*,
};

use super::theme;

/// Builds [`Rows`] from EasyTier [`TrafficSample`] ring buffer points (in MB/s).
fn samples_to_rows(samples: &[TrafficSample]) -> Rows {
    if samples.is_empty() {
        return Rows::from_columns(
            2,
            [
                (SharedString::from("rx"), vec![0.0, 0.0]),
                (SharedString::from("tx"), vec![0.0, 0.0]),
            ],
        );
    }
    const MB: f64 = 1024.0 * 1024.0;
    let mut rx = Vec::with_capacity(samples.len().max(2));
    let mut tx = Vec::with_capacity(samples.len().max(2));
    for s in samples {
        rx.push((s.rx_bps as f64) / MB);
        tx.push((s.tx_bps as f64) / MB);
    }
    if rx.len() == 1 {
        rx.push(rx[0]);
        tx.push(tx[0]);
    }
    Rows::from_columns(
        rx.len(),
        [
            (SharedString::from("rx"), rx),
            (SharedString::from("tx"), tx),
        ],
    )
}

/// Computes a smooth non-zero y-domain (`[0.0, max]`) so disconnected flat lines sit cleanly at zero.
fn y_domain_for(samples: &[TrafficSample]) -> Option<Scale> {
    const MB: f64 = 1024.0 * 1024.0;
    let peak = samples
        .iter()
        .map(|s| (s.rx_bps.max(s.tx_bps) as f64) / MB)
        .fold(0.0_f64, f64::max);
    let upper = (peak * 1.18).max(1.0);
    Some(Scale::Linear {
        domain: Some([0.0, upper]),
        reverse: false,
    })
}

/// Frameless dual-series RX/TX throughput chart (`104pt` default on Desktop/Tablet Hero).
pub fn throughput_chart(
    samples: impl IntoReactive<Vec<TrafficSample>>,
    height_pt: f32,
    interactive: bool,
) -> View {
    let samples_rx = samples.into_reactive();
    let rows = {
        let s = samples_rx.clone();
        move || samples_to_rows(&s.get())
    };
    let y_scale = {
        let s = samples_rx.clone();
        move || y_domain_for(&s.get())
    };

    view()
        .w_full()
        .h(px(height_pt))
        .overflow_hidden()
        .child(
            plot()
                .data(rows)
                .y_scale(y_scale)
                .interactive(interactive)
                .accessibility_label(Some(SharedString::from("Live RX and TX throughput chart")))
                .w_full()
                .h_full()
                .cross_line_style(|s| s.w(px(1.0)).bg(theme::border))
                .child(
                    grid()
                        .ticks(Some(3))
                        .stroke_color(theme::surface_line)
                        .stroke_width(px(1.0)),
                )
                .child(
                    area()
                        .y1(Some(RowAccessor::from("rx")))
                        .curve(Curve::Natural)
                        .fill_color(move || theme::color_with_alpha(theme::traffic_rx(), 0.14))
                        .stroke_none(),
                )
                .child(
                    area()
                        .y1(Some(RowAccessor::from("tx")))
                        .curve(Curve::Natural)
                        .fill_color(move || theme::color_with_alpha(theme::traffic_tx(), 0.11))
                        .stroke_none(),
                )
                .child(
                    line()
                        .y(Some(RowAccessor::from("rx")))
                        .curve(Curve::Natural)
                        .stroke_color(theme::traffic_rx)
                        .stroke_width(px(1.75)),
                )
                .child(
                    line()
                        .y(Some(RowAccessor::from("tx")))
                        .curve(Curve::Natural)
                        .stroke_color(theme::traffic_tx)
                        .stroke_width(px(1.5)),
                ),
        )
}

/// Zero-focus frameless slim sparkline (`28–36pt`) for Phone Hero & compact summary rows.
pub fn slim_sparkline(
    samples: impl IntoReactive<Vec<TrafficSample>>,
    height_pt: f32,
) -> View {
    let samples_rx = samples.into_reactive();
    let rows = {
        let s = samples_rx.clone();
        move || samples_to_rows(&s.get())
    };
    let y_scale = {
        let s = samples_rx.clone();
        move || y_domain_for(&s.get())
    };

    view()
        .w_full()
        .h(px(height_pt))
        .overflow_hidden()
        .child(
            plot()
                .data(rows)
                .y_scale(y_scale)
                .interactive(false)
                .w_full()
                .h_full()
                .child(
                    area()
                        .y1(Some(RowAccessor::from("rx")))
                        .curve(Curve::Natural)
                        .fill_color(move || theme::color_with_alpha(theme::traffic_rx(), 0.15))
                        .stroke_none(),
                )
                .child(
                    line()
                        .y(Some(RowAccessor::from("rx")))
                        .curve(Curve::Natural)
                        .stroke_color(theme::traffic_rx)
                        .stroke_width(px(1.6)),
                )
                .child(
                    line()
                        .y(Some(RowAccessor::from("tx")))
                        .curve(Curve::Natural)
                        .stroke_color(theme::traffic_tx)
                        .stroke_width(px(1.3)),
                ),
        )
}
