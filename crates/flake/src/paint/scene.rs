use std::collections::BTreeMap;

use super::{FillRect, PaintFrame, PaintNode, Rect, RoundedRectNode, TextNode};
use crate::{LayoutTree, LayoutTreeError, RefreshBatch, WidgetId};

/// Retained paint nodes with damage tracking for local redraws.
#[derive(Debug, Default)]
pub struct PaintScene {
    nodes: BTreeMap<WidgetId, PaintNode>,
    rounded_rects: BTreeMap<WidgetId, RoundedRectNode>,
    text_nodes: BTreeMap<WidgetId, TextNode>,
    pending_damage: Vec<Rect>,
}

impl PaintScene {
    /// Synchronize retained paint-node bounds with the latest computed layout.
    ///
    /// All layout queries are completed before any nodes are changed, so an
    /// unknown widget leaves the scene untouched. Changed bounds mark both the
    /// previous and new rectangles as damage for the next frame.
    pub fn sync_layout(&mut self, layout: &LayoutTree) -> Result<(), LayoutTreeError> {
        let mut updates =
            Vec::with_capacity(self.nodes.len() + self.rounded_rects.len() + self.text_nodes.len());
        for id in self
            .nodes
            .keys()
            .chain(self.rounded_rects.keys())
            .chain(self.text_nodes.keys())
        {
            let rect = layout.layout(*id)?;
            updates.push((
                *id,
                Rect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                },
            ));
        }

        for (id, bounds) in updates {
            if let Some(node) = self.nodes.get_mut(&id) {
                if node.bounds != bounds {
                    self.pending_damage.push(node.bounds);
                    self.pending_damage.push(bounds);
                    node.bounds = bounds;
                }
            }
            if let Some(node) = self.rounded_rects.get_mut(&id) {
                if node.bounds != bounds {
                    self.pending_damage.push(node.visual_bounds());
                    node.bounds = bounds;
                    self.pending_damage.push(node.visual_bounds());
                }
            }
            if let Some(node) = self.text_nodes.get_mut(&id) {
                if node.bounds != bounds {
                    self.pending_damage.push(node.bounds);
                    self.pending_damage.push(bounds);
                    node.bounds = bounds;
                }
            }
        }
        Ok(())
    }

    /// Add or update a rectangle, recording both old and new bounds as damage.
    pub fn upsert(&mut self, node: PaintNode) {
        if let Some(previous) = self.rounded_rects.remove(&node.id) {
            self.add_damage(previous.visual_bounds());
        }
        let previous = self.nodes.insert(node.id, node);
        if let Some(previous) = previous {
            if previous != node {
                self.add_damage(previous.bounds);
                self.add_damage(node.bounds);
            }
        } else {
            self.add_damage(node.bounds);
        }
    }

    /// Add or update a rounded rectangle, recording old and new bounds as damage.
    pub fn upsert_rounded_rect(&mut self, node: RoundedRectNode) {
        if let Some(previous) = self.nodes.remove(&node.id) {
            self.add_damage(previous.bounds);
        }
        let previous = self.rounded_rects.insert(node.id, node);
        if let Some(previous) = previous {
            if previous != node {
                self.add_damage(previous.visual_bounds());
                self.add_damage(node.visual_bounds());
            }
        } else {
            self.add_damage(node.visual_bounds());
        }
    }

    /// Remove a node and mark its former bounds for clearing.
    pub fn remove(&mut self, id: WidgetId) -> Option<PaintNode> {
        let removed = self.nodes.remove(&id)?;
        self.add_damage(removed.bounds);
        Some(removed)
    }

    /// Remove a rounded rectangle and mark its former bounds for clearing.
    pub fn remove_rounded_rect(&mut self, id: WidgetId) -> Option<RoundedRectNode> {
        let removed = self.rounded_rects.remove(&id)?;
        self.add_damage(removed.visual_bounds());
        Some(removed)
    }

    /// Add or update a text run, recording old and new bounds as damage.
    pub fn upsert_text(&mut self, node: TextNode) {
        let previous = self.text_nodes.insert(node.id, node.clone());
        if let Some(previous) = previous {
            if previous != node {
                self.add_damage(previous.bounds);
                self.add_damage(node.bounds);
            }
        } else {
            self.add_damage(node.bounds);
        }
    }

    /// Remove a text run and mark its former bounds for clearing.
    pub fn remove_text(&mut self, id: WidgetId) -> Option<TextNode> {
        let removed = self.text_nodes.remove(&id)?;
        self.add_damage(removed.bounds);
        Some(removed)
    }

    /// Remove any retained shape and text node for a widget, damaging all former
    /// bounds. This is useful when `LayoutTree::remove_subtree` returns the IDs
    /// that have left the tree.
    pub fn remove_widget(&mut self, id: WidgetId) -> (Option<PaintNode>, Option<TextNode>) {
        let (rect, _, text) = self.remove_widget_with_shapes(id);
        (rect, text)
    }

    /// Remove all retained shapes and text for a widget, including rounded
    /// rectangles, and return the removed nodes.
    pub fn remove_widget_with_shapes(
        &mut self,
        id: WidgetId,
    ) -> (Option<PaintNode>, Option<RoundedRectNode>, Option<TextNode>) {
        let rect = self.remove(id);
        let rounded_rect = self.remove_rounded_rect(id);
        let text = self.remove_text(id);
        (rect, rounded_rect, text)
    }

    /// Build a frame from accumulated geometry changes and paint invalidations.
    /// Shapes and text include retained nodes intersecting damage regions.
    /// Shapes are sorted together by `(z_index, WidgetId)`.
    pub fn take_frame(&mut self, viewport: Rect, refresh: &RefreshBatch) -> PaintFrame {
        let full = refresh.full;
        let mut damage = if full {
            self.pending_damage.clear();
            vec![viewport]
        } else {
            std::mem::take(&mut self.pending_damage)
        };

        if !full {
            for id in &refresh.paint_nodes {
                if let Some(node) = self.nodes.get(id) {
                    damage.push(node.bounds);
                }
                if let Some(node) = self.rounded_rects.get(id) {
                    damage.push(node.visual_bounds());
                }
                if let Some(node) = self.text_nodes.get(id) {
                    damage.push(node.bounds);
                }
            }
        }

        damage.retain(|rect| !rect.is_empty());
        let damage = merge_damage(damage);
        let mut commands: Vec<_> = self
            .nodes
            .values()
            .filter(|node| {
                damage
                    .iter()
                    .any(|region| node.bounds.intersects_or_touches(*region))
            })
            .map(|node| FillRect {
                id: node.id,
                bounds: node.bounds,
                color: node.color,
                z_index: node.z_index,
            })
            .collect();
        commands.sort_by_key(|command| (command.z_index, command.id));
        let mut rounded_rects: Vec<_> = self
            .rounded_rects
            .values()
            .filter(|node| {
                damage
                    .iter()
                    .any(|region| node.visual_bounds().intersects_or_touches(*region))
            })
            .copied()
            .collect();
        rounded_rects.sort_by_key(|command| (command.z_index, command.id));
        let mut text: Vec<_> = self
            .text_nodes
            .values()
            .filter(|node| {
                damage
                    .iter()
                    .any(|region| node.bounds.intersects_or_touches(*region))
            })
            .cloned()
            .collect();
        text.sort_by_key(|node| (node.z_index, node.id));

        tracing::trace!(
            full,
            regions = damage.len(),
            rectangles = commands.len(),
            rounded = rounded_rects.len(),
            text = text.len(),
            "prepared paint frame"
        );
        PaintFrame {
            full,
            damage,
            commands,
            rounded_rects,
            text,
        }
    }

    fn add_damage(&mut self, rect: Rect) {
        if !rect.is_empty() {
            self.pending_damage.push(rect);
        }
    }
}

fn merge_damage(regions: Vec<Rect>) -> Vec<Rect> {
    let mut merged: Vec<Rect> = Vec::new();
    for mut candidate in regions {
        let mut index = 0;
        while index < merged.len() {
            if candidate.intersects_or_touches(merged[index]) {
                candidate = candidate.union(merged.swap_remove(index));
                index = 0;
            } else {
                index += 1;
            }
        }
        merged.push(candidate);
    }
    merged.sort_by(|left, right| left.y.total_cmp(&right.y).then(left.x.total_cmp(&right.x)));
    merged
}
