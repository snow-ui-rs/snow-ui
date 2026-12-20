//! CPU frame preparation only. No graphics adapter or display is required.
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use snow_ui_flake::{Color, PaintNode, PaintScene, Rect, RefreshBatch, WidgetId};
use std::hint::black_box;

fn painting(c: &mut Criterion) {
    let mut group = c.benchmark_group("painting");
    for side in [8_u64, 32] {
        let count = side * side;
        let extent = side as f32 * 10.0;
        let viewport = Rect {
            x: 0.0,
            y: 0.0,
            width: extent,
            height: extent,
        };
        let mut scene = PaintScene::default();
        for index in 0..count {
            // The gap prevents a single invalidation from touching adjacent nodes.
            scene.upsert(PaintNode {
                id: WidgetId::from_raw(index + 1),
                bounds: Rect {
                    x: (index % side) as f32 * 10.0,
                    y: (index / side) as f32 * 10.0,
                    width: 8.0,
                    height: 8.0,
                },
                color: Color::rgba(0.2, 0.4, 0.8, 1.0),
                z_index: (index % 4) as i32,
            });
        }
        let full = RefreshBatch {
            full: true,
            ..Default::default()
        };
        let local = RefreshBatch {
            paint_nodes: vec![WidgetId::from_raw(count / 2)],
            ..Default::default()
        };
        let idle = RefreshBatch::default();
        // Drain initial damage and verify the fixtures outside the timed loop.
        for (name, batch, expected) in [
            ("full", full, count as usize),
            ("one_node", local, 1),
            ("idle", idle, 0),
        ] {
            assert_eq!(scene.take_frame(viewport, &batch).commands.len(), expected);
            group.bench_function(BenchmarkId::new(name, count), |b| {
                b.iter(|| scene.take_frame(viewport, black_box(&batch)))
            });
        }
    }
    group.finish();
}

criterion_group!(benches, painting);
criterion_main!(benches);
