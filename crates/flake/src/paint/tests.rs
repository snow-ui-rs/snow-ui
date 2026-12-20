use super::*;
use crate::{LayoutNode, LayoutTree, RefreshBatch};
use taffy::{Dimension, Display, FlexDirection, Size, Style};

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

fn node(id: u64, bounds: Rect, z_index: i32) -> PaintNode {
    PaintNode {
        id: WidgetId::from_raw(id),
        bounds,
        color: Color::rgba(0.2, 0.4, 0.8, 1.0),
        z_index,
    }
}

#[test]
fn sync_layout_updates_bounds_and_marks_old_and_new_damage() {
    let spacer_id = WidgetId::from_raw(101);
    let target_id = WidgetId::from_raw(102);
    let root = LayoutNode::with_children(
        WidgetId::from_raw(100),
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            size: Size {
                width: Dimension::length(100.0),
                height: Dimension::length(40.0),
            },
            ..Style::default()
        },
        vec![
            LayoutNode::new(
                spacer_id,
                Style {
                    size: Size {
                        width: Dimension::length(12.0),
                        height: Dimension::length(20.0),
                    },
                    ..Style::default()
                },
            ),
            LayoutNode::new(
                target_id,
                Style {
                    size: Size {
                        width: Dimension::length(20.0),
                        height: Dimension::length(20.0),
                    },
                    ..Style::default()
                },
            ),
        ],
    );
    let mut layout = LayoutTree::new(root).unwrap();
    layout.compute_layout(100.0, 40.0).unwrap();

    let mut scene = PaintScene::default();
    scene.upsert(node(102, rect(0.0, 0.0, 20.0, 20.0), 0));
    let _ = scene.take_frame(rect(0.0, 0.0, 100.0, 40.0), &RefreshBatch::default());

    scene.sync_layout(&layout).unwrap();
    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 40.0), &RefreshBatch::default());
    assert_eq!(frame.commands[0].bounds, rect(12.0, 0.0, 20.0, 20.0));
    assert!(!frame.damage.is_empty());
}

#[test]
fn remove_widget_clears_rectangle_and_text_nodes() {
    let id = WidgetId::from_raw(90);
    let bounds = rect(4.0, 5.0, 30.0, 12.0);
    let mut scene = PaintScene::default();
    scene.upsert(node(id.get(), bounds, 0));
    scene.upsert_text(TextNode {
        id,
        text: "label".into(),
        bounds,
        font_size: 12.0,
        line_height: 14.0,
        color: Color::rgba(0.0, 0.0, 0.0, 1.0),
        z_index: 1,
    });

    let (rect_node, text_node) = scene.remove_widget(id);
    assert!(rect_node.is_some());
    assert!(text_node.is_some());
    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());
    assert_eq!(frame.commands, Vec::<FillRect>::new());
    assert!(frame.rounded_rects.is_empty());
    assert_eq!(frame.text, Vec::<TextNode>::new());
    assert_eq!(frame.damage, vec![bounds]);
}

#[test]
fn rounded_rect_updates_and_removal_damage_its_bounds() {
    let id = WidgetId::from_raw(91);
    let bounds = rect(4.0, 5.0, 30.0, 20.0);
    let original = RoundedRectNode {
        id,
        bounds,
        corner_radius: 6.0,
        color: Color::rgba(0.2, 0.4, 0.8, 1.0),
        border: None,
        shadow: None,
        bevel: None,
        z_index: 1,
    };
    let mut scene = PaintScene::default();
    scene.upsert_rounded_rect(original);
    let _ = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());

    let updated = RoundedRectNode {
        corner_radius: 10.0,
        border: Some(Border {
            width: 2.0,
            color: Color::rgba(1.0, 1.0, 1.0, 1.0),
        }),
        shadow: Some(Shadow {
            offset_x: 0.0,
            offset_y: 3.0,
            blur_radius: 4.0,
            color: Color::rgba(0.0, 0.0, 0.0, 0.3),
        }),
        bevel: Some(Bevel { intensity: 0.1 }),
        ..original
    };
    scene.upsert_rounded_rect(updated);
    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());
    assert_eq!(frame.rounded_rects, vec![updated]);
    assert_eq!(frame.damage, vec![updated.visual_bounds()]);

    assert_eq!(scene.remove_widget_with_shapes(id).1, Some(updated));
    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());
    assert!(frame.rounded_rects.is_empty());
    assert_eq!(frame.damage, vec![updated.visual_bounds()]);
}

#[test]
fn rectangle_shapes_share_z_order() {
    let rect_node = node(92, rect(0.0, 0.0, 20.0, 20.0), 2);
    let rounded_rect = RoundedRectNode {
        id: WidgetId::from_raw(93),
        bounds: rect(0.0, 0.0, 20.0, 20.0),
        corner_radius: 4.0,
        color: Color::rgba(0.2, 0.4, 0.8, 1.0),
        border: None,
        shadow: None,
        bevel: None,
        z_index: 1,
    };
    let mut scene = PaintScene::default();
    scene.upsert(rect_node);
    scene.upsert_rounded_rect(rounded_rect);

    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());
    assert_eq!(frame.rounded_rects, vec![rounded_rect]);
    assert_eq!(
        frame.commands,
        vec![FillRect {
            id: rect_node.id,
            bounds: rect_node.bounds,
            color: rect_node.color,
            z_index: rect_node.z_index,
        }]
    );
    assert!(frame.rounded_rects[0].z_index < frame.commands[0].z_index);
}

#[test]
fn shadow_invalidation_covers_offset_and_blur_extent() {
    let node = RoundedRectNode {
        id: WidgetId::from_raw(94),
        bounds: rect(20.0, 30.0, 40.0, 20.0),
        corner_radius: 5.0,
        color: Color::rgba(0.2, 0.4, 0.8, 1.0),
        border: None,
        shadow: Some(Shadow {
            offset_x: 4.0,
            offset_y: 6.0,
            blur_radius: 2.0,
            color: Color::rgba(0.0, 0.0, 0.0, 0.4),
        }),
        bevel: None,
        z_index: 0,
    };
    let mut scene = PaintScene::default();
    scene.upsert_rounded_rect(node);

    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());
    assert_eq!(frame.damage, vec![rect(17.0, 29.0, 54.0, 34.0)]);
    assert_eq!(frame.rounded_rects, vec![node]);
}

#[test]
fn local_refresh_repaints_overlapping_nodes_in_z_order() {
    let changed = node(2, rect(10.0, 10.0, 20.0, 20.0), 1);
    let overlap = node(1, rect(15.0, 15.0, 20.0, 20.0), 0);
    let mut scene = PaintScene::default();
    scene.upsert(changed);
    scene.upsert(overlap);
    let _ = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());

    let refresh = RefreshBatch {
        full: false,
        layout_nodes: Vec::new(),
        paint_nodes: vec![changed.id],
    };
    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &refresh);

    assert_eq!(frame.damage, vec![changed.bounds]);
    assert_eq!(frame.commands.len(), 2);
    assert_eq!(frame.commands[0].id, overlap.id);
    assert_eq!(frame.commands[1].id, changed.id);
}

#[test]
fn moving_a_node_damages_both_old_and_new_bounds() {
    let id = WidgetId::from_raw(4);
    let mut scene = PaintScene::default();
    scene.upsert(node(4, rect(0.0, 0.0, 10.0, 10.0), 0));
    let _ = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());

    let moved = node(4, rect(40.0, 0.0, 10.0, 10.0), 0);
    scene.upsert(moved);
    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());

    assert_eq!(frame.damage, vec![rect(0.0, 0.0, 10.0, 10.0), moved.bounds]);
    assert_eq!(frame.commands.len(), 1);
    assert_eq!(frame.commands[0].id, id);
}

#[test]
fn removal_damages_the_old_bounds_and_full_refresh_uses_viewport() {
    let id = WidgetId::from_raw(7);
    let mut scene = PaintScene::default();
    scene.upsert(node(7, rect(5.0, 6.0, 7.0, 8.0), 0));
    let _ = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());
    assert!(scene.remove(id).is_some());

    let frame = scene.take_frame(
        rect(0.0, 0.0, 100.0, 100.0),
        &RefreshBatch {
            full: true,
            layout_nodes: Vec::new(),
            paint_nodes: Vec::new(),
        },
    );

    assert!(frame.full);
    assert_eq!(frame.damage, vec![rect(0.0, 0.0, 100.0, 100.0)]);
    assert!(frame.commands.is_empty());
}

#[test]
fn updating_text_damages_old_and_new_bounds() {
    let id = WidgetId::from_raw(9);
    let mut scene = PaintScene::default();
    let old = TextNode {
        id,
        text: "before".to_owned(),
        bounds: rect(2.0, 3.0, 20.0, 10.0),
        font_size: 12.0,
        line_height: 14.0,
        color: Color::rgba(1.0, 1.0, 1.0, 1.0),
        z_index: 0,
    };
    scene.upsert_text(old.clone());
    let _ = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());

    let new = TextNode {
        text: "after".to_owned(),
        bounds: rect(40.0, 30.0, 24.0, 10.0),
        ..old
    };
    scene.upsert_text(new.clone());
    let frame = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());

    assert_eq!(frame.damage, vec![old.bounds, new.bounds]);
    assert_eq!(frame.text, vec![new]);
}

#[test]
fn local_refresh_includes_text_nodes() {
    let id = WidgetId::from_raw(11);
    let text = TextNode {
        id,
        text: "refresh".to_owned(),
        bounds: rect(12.0, 15.0, 36.0, 14.0),
        font_size: 12.0,
        line_height: 14.0,
        color: Color::rgba(1.0, 1.0, 1.0, 1.0),
        z_index: 0,
    };
    let mut scene = PaintScene::default();
    scene.upsert_text(text.clone());
    let _ = scene.take_frame(rect(0.0, 0.0, 100.0, 100.0), &RefreshBatch::default());

    let frame = scene.take_frame(
        rect(0.0, 0.0, 100.0, 100.0),
        &RefreshBatch {
            full: false,
            layout_nodes: Vec::new(),
            paint_nodes: vec![id],
        },
    );

    assert_eq!(frame.damage, vec![text.bounds]);
    assert_eq!(frame.text, vec![text]);
}
