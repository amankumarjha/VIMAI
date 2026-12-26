use std::collections::HashSet;

use super::super::card::FlowCard;
use super::super::edge::FlowEdge;
use super::super::engine::ZoomLevel;
use super::graph::topological_order_for;
use super::scaling::{place_card_at, LayoutSpacing};

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_cards_grid_indices(
    cards: &mut [FlowCard],
    indices: &[usize],
    origin_x: u16,
    origin_y: u16,
    available_width: u16,
    zoom: ZoomLevel,
    is_inner: bool,
    spacing: LayoutSpacing,
) -> u16 {
    if indices.is_empty() {
        return origin_y;
    }

    let (cw, _) = zoom.dimensions();
    let min_x = if is_inner { 0 } else { 1 };
    let min_y = if is_inner { 0 } else { 2 };
    let max_cols = if is_inner {
        ((available_width + 4) / (cw + 4)).clamp(1, 4) as usize
    } else {
        let eff = available_width.max(cw);
        ((eff + (spacing.col_gap.saturating_sub(cw))) / spacing.col_gap).clamp(1, 8) as usize
    };

    let mut cur_x = origin_x;
    let mut cur_y = origin_y;
    let mut row_max_h = 0u16;
    let mut col_in_row = 0usize;
    let mut max_bottom = origin_y;

    for &idx in indices {
        let card_w = cards[idx].width;
        let card_h = cards[idx].height;
        let exceeds_w = col_in_row > 0
            && (col_in_row >= max_cols || cur_x + card_w > origin_x + available_width);
        if exceeds_w {
            cur_x = origin_x;
            cur_y += row_max_h + spacing.v_gap;
            row_max_h = 0;
            col_in_row = 0;
        }

        let target_x = cur_x.max(min_x);
        let target_y = cur_y.max(min_y);
        place_card_at(&mut cards[idx], target_x, target_y, zoom);

        let stride = (card_w + 4).max(spacing.col_gap);
        cur_x += stride;
        row_max_h = row_max_h.max(card_h);
        max_bottom = max_bottom.max(target_y + card_h);
        col_in_row += 1;
    }

    max_bottom
}

#[allow(clippy::too_many_arguments)]
pub(super) fn layout_dag_component_indices(
    cards: &mut [FlowCard],
    indices: &[usize],
    edges: &[FlowEdge],
    origin_x: u16,
    origin_y: u16,
    available_width: u16,
    zoom: ZoomLevel,
    is_inner: bool,
    spacing: LayoutSpacing,
) -> u16 {
    if indices.is_empty() {
        return origin_y;
    }

    let (cw, ch) = zoom.dimensions();
    let min_x = if is_inner { 0 } else { 1 };
    let min_y = if is_inner { 0 } else { 2 };

    let comp_ids: HashSet<&str> = indices.iter().map(|&i| cards[i].id.as_str()).collect();
    let comp_cards: Vec<FlowCard> = indices
        .iter()
        .map(|&i| {
            let mut c = cards[i].clone();
            c.inner_cards.clear();
            c.inner_edges.clear();
            c
        })
        .collect();
    let comp_edges: Vec<FlowEdge> = edges
        .iter()
        .filter(|e| comp_ids.contains(e.from_id.as_str()) && comp_ids.contains(e.to_id.as_str()))
        .cloned()
        .collect();

    let (_order, layer_map) = topological_order_for(&comp_cards, &comp_edges);
    let max_layer = layer_map.values().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); max_layer + 1];
    for &idx in indices {
        let l = layer_map.get(&cards[idx].id).copied().unwrap_or(0);
        layers[l].push(idx);
    }

    let layer_widths: Vec<u16> = layers
        .iter()
        .map(|idxs| idxs.iter().map(|&i| cards[i].width).max().unwrap_or(cw))
        .collect();

    let max_cols_limit = if is_inner {
        4usize
    } else {
        let eff = available_width.max(cw);
        ((eff + (spacing.col_gap.saturating_sub(cw))) / spacing.col_gap).clamp(1, 8) as usize
    };

    let mut tiers: Vec<std::ops::Range<usize>> = Vec::new();
    let mut tier_start = 0usize;
    while tier_start < layers.len() {
        let mut tier_end = tier_start;
        let mut used_w = 0u16;
        while tier_end < layers.len() {
            let lw = layer_widths[tier_end];
            let count_in_tier = tier_end - tier_start;
            let stride = (lw + 4).max(spacing.col_gap);
            if count_in_tier > 0
                && (count_in_tier >= max_cols_limit || used_w + lw > available_width)
            {
                break;
            }
            used_w += stride;
            tier_end += 1;
        }
        if tier_end == tier_start {
            tier_end = tier_start + 1;
        }
        tiers.push(tier_start..tier_end);
        tier_start = tier_end;
    }

    let mut current_tier_y = origin_y;
    let mut max_bottom = origin_y;

    for tier_range in tiers {
        let tier_col_heights: Vec<u16> = tier_range
            .clone()
            .map(|l_idx| {
                let idxs = &layers[l_idx];
                if idxs.is_empty() {
                    return ch + spacing.v_gap;
                }
                idxs.iter().map(|&i| cards[i].height + spacing.v_gap).sum()
            })
            .collect();

        let max_tier_h = tier_col_heights
            .iter()
            .copied()
            .max()
            .unwrap_or(ch + spacing.v_gap);
        let mut col_x = origin_x;

        for (offset, l_idx) in tier_range.enumerate() {
            let col_h = tier_col_heights[offset];
            let y_offset = (max_tier_h.saturating_sub(col_h)) / 2;
            let mut card_y = current_tier_y + y_offset;
            let col_stride = (layer_widths[l_idx] + 4).max(spacing.col_gap);

            for &idx in &layers[l_idx] {
                let target_x = col_x.max(min_x);
                let target_y = card_y.max(min_y);
                place_card_at(&mut cards[idx], target_x, target_y, zoom);
                let card_h = cards[idx].height;
                max_bottom = max_bottom.max(target_y + card_h);
                card_y += card_h + spacing.v_gap;
            }
            col_x += col_stride;
        }

        current_tier_y += max_tier_h + spacing.tier_gap;
    }

    max_bottom
}
