use crate::{Bevel, Border, Color, Rect, RoundedRectNode, Shadow};

pub(super) fn push_shape(
    vertices: &mut Vec<[f32; 18]>,
    rect: Rect,
    viewport: Rect,
    color: Color,
    corner_radius: f32,
    border: Option<Border>,
    bevel: Option<Bevel>,
) {
    push_shape_quad(
        vertices,
        rect,
        rect,
        [0.0, 0.0],
        viewport,
        color,
        corner_radius,
        border,
        bevel.map_or(0.0, |bevel| bevel.intensity),
        0.0,
    );
}

pub(super) fn push_shadow(
    vertices: &mut Vec<[f32; 18]>,
    node: &RoundedRectNode,
    shadow: Shadow,
    viewport: Rect,
) {
    let offset_x = if shadow.offset_x.is_finite() {
        shadow.offset_x
    } else {
        0.0
    };
    let offset_y = if shadow.offset_y.is_finite() {
        shadow.offset_y
    } else {
        0.0
    };
    let blur_radius = if shadow.blur_radius.is_finite() {
        shadow.blur_radius.max(0.0)
    } else {
        0.0
    };
    push_shape_quad(
        vertices,
        node.visual_bounds(),
        node.bounds,
        [offset_x, offset_y],
        viewport,
        shadow.color,
        node.corner_radius,
        None,
        0.0,
        blur_radius,
    );
}

fn push_shape_quad(
    vertices: &mut Vec<[f32; 18]>,
    quad: Rect,
    shape: Rect,
    shape_offset: [f32; 2],
    viewport: Rect,
    color: Color,
    corner_radius: f32,
    border: Option<Border>,
    bevel_strength: f32,
    blur_radius: f32,
) {
    let x0 = quad.x / viewport.width * 2.0 - 1.0;
    let x1 = (quad.x + quad.width) / viewport.width * 2.0 - 1.0;
    let y0 = 1.0 - quad.y / viewport.height * 2.0;
    let y1 = 1.0 - (quad.y + quad.height) / viewport.height * 2.0;
    let corner_radius = if corner_radius.is_finite() {
        corner_radius.max(0.0)
    } else {
        0.0
    };
    let bevel_strength = if bevel_strength.is_finite() {
        bevel_strength.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (border_width, border_color) = border.map_or((0.0, Color::TRANSPARENT), |border| {
        let width = if border.width.is_finite() {
            border
                .width
                .max(0.0)
                .min(shape.width.min(shape.height).max(0.0) * 0.5)
        } else {
            0.0
        };
        (width, border.color)
    });
    let fill_color = [color.red, color.green, color.blue, color.alpha];
    let border_color = [
        border_color.red,
        border_color.green,
        border_color.blue,
        border_color.alpha,
    ];
    let vertex = |x, y, local_x, local_y| {
        [
            x,
            y,
            fill_color[0],
            fill_color[1],
            fill_color[2],
            fill_color[3],
            local_x,
            local_y,
            shape.width,
            shape.height,
            corner_radius,
            border_width,
            border_color[0],
            border_color[1],
            border_color[2],
            border_color[3],
            blur_radius,
            bevel_strength,
        ]
    };
    vertices.extend([
        vertex(
            x0,
            y0,
            quad.x - shape.x - shape_offset[0],
            quad.y - shape.y - shape_offset[1],
        ),
        vertex(
            x0,
            y1,
            quad.x - shape.x - shape_offset[0],
            quad.y + quad.height - shape.y - shape_offset[1],
        ),
        vertex(
            x1,
            y0,
            quad.x + quad.width - shape.x - shape_offset[0],
            quad.y - shape.y - shape_offset[1],
        ),
        vertex(
            x1,
            y0,
            quad.x + quad.width - shape.x - shape_offset[0],
            quad.y - shape.y - shape_offset[1],
        ),
        vertex(
            x0,
            y1,
            quad.x - shape.x - shape_offset[0],
            quad.y + quad.height - shape.y - shape_offset[1],
        ),
        vertex(
            x1,
            y1,
            quad.x + quad.width - shape.x - shape_offset[0],
            quad.y + quad.height - shape.y - shape_offset[1],
        ),
    ]);
}

pub(super) fn push_rect(vertices: &mut Vec<[f32; 18]>, rect: Rect, viewport: Rect, color: Color) {
    push_shape(vertices, rect, viewport, color, 0.0, None, None);
}

pub(super) fn scissor_rect(rect: Rect, viewport: [u32; 2], scale_factor: f32) -> Option<[u32; 4]> {
    let left = (rect.x * scale_factor)
        .floor()
        .clamp(0.0, viewport[0] as f32) as u32;
    let top = (rect.y * scale_factor)
        .floor()
        .clamp(0.0, viewport[1] as f32) as u32;
    let right = ((rect.x + rect.width) * scale_factor)
        .ceil()
        .clamp(0.0, viewport[0] as f32) as u32;
    let bottom = ((rect.y + rect.height) * scale_factor)
        .ceil()
        .clamp(0.0, viewport[1] as f32) as u32;
    (right > left && bottom > top).then_some([left, top, right - left, bottom - top])
}

pub(super) fn intersects(left: Rect, right: Rect) -> bool {
    left.x <= right.x + right.width
        && right.x <= left.x + left.width
        && left.y <= right.y + right.height
        && right.y <= left.y + left.height
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WidgetId;

    #[test]
    fn scissor_rect_scales_and_clips_to_the_physical_viewport() {
        assert_eq!(
            scissor_rect(
                Rect {
                    x: -2.0,
                    y: 3.0,
                    width: 10.0,
                    height: 8.0,
                },
                [100, 80],
                2.0,
            ),
            Some([0, 6, 16, 16])
        );
    }

    #[test]
    fn scissor_rect_discards_damage_outside_the_viewport() {
        assert_eq!(
            scissor_rect(
                Rect {
                    x: 110.0,
                    y: 0.0,
                    width: 10.0,
                    height: 10.0,
                },
                [100, 80],
                1.0,
            ),
            None
        );
    }

    #[test]
    fn rectangle_vertices_convert_logical_coordinates_to_ndc() {
        let mut vertices = Vec::new();
        push_rect(
            &mut vertices,
            Rect {
                x: 25.0,
                y: 10.0,
                width: 50.0,
                height: 20.0,
            },
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            Color::rgba(0.1, 0.2, 0.3, 1.0),
        );

        assert_eq!(vertices.len(), 6);
        assert!((vertices[0][0] + 0.5).abs() < f32::EPSILON);
        assert!((vertices[0][1] - 0.6).abs() < f32::EPSILON);
        assert!((vertices[5][0] - 0.5).abs() < f32::EPSILON);
        assert!((vertices[5][1] + 0.2).abs() < f32::EPSILON);
        assert_eq!(&vertices[0][2..6], &[0.1, 0.2, 0.3, 1.0]);
        assert_eq!(&vertices[0][6..12], &[0.0, 0.0, 50.0, 20.0, 0.0, 0.0]);
    }

    #[test]
    fn rounded_rectangle_vertices_include_radius_and_border() {
        let mut vertices = Vec::new();
        push_shape(
            &mut vertices,
            Rect {
                x: 10.0,
                y: 5.0,
                width: 40.0,
                height: 20.0,
            },
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 50.0,
            },
            Color::rgba(0.1, 0.2, 0.3, 1.0),
            8.0,
            Some(Border {
                width: 3.0,
                color: Color::rgba(1.0, 1.0, 1.0, 1.0),
            }),
            Some(Bevel { intensity: 0.15 }),
        );

        assert_eq!(vertices.len(), 6);
        assert_eq!(&vertices[0][10..16], &[8.0, 3.0, 1.0, 1.0, 1.0, 1.0]);
        assert_eq!(vertices[0][17], 0.15);
    }

    #[test]
    fn shadow_vertices_expand_and_preserve_offset_shape_coordinates() {
        let shadow = Shadow {
            offset_x: 4.0,
            offset_y: 6.0,
            blur_radius: 2.0,
            color: Color::rgba(0.0, 0.0, 0.0, 0.4),
        };
        let node = RoundedRectNode {
            id: WidgetId::from_raw(95),
            bounds: Rect {
                x: 20.0,
                y: 30.0,
                width: 40.0,
                height: 20.0,
            },
            corner_radius: 5.0,
            color: Color::rgba(0.2, 0.4, 0.8, 1.0),
            border: None,
            shadow: Some(shadow),
            bevel: None,
            z_index: 0,
        };
        let mut vertices = Vec::new();
        push_shadow(
            &mut vertices,
            &node,
            shadow,
            Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            },
        );

        assert_eq!(vertices.len(), 6);
        assert!((vertices[0][0] + 0.66).abs() < f32::EPSILON);
        assert!((vertices[0][1] - 0.42).abs() < f32::EPSILON);
        assert_eq!(&vertices[0][6..12], &[-7.0, -7.0, 40.0, 20.0, 5.0, 0.0]);
        assert_eq!(vertices[0][16], 2.0);
    }
}
