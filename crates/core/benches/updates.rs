//! CPU cost of targeted and broadcast updates and switch selection.
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use snow_ui::{Board, Button, Object, Switch, Text, World};
use std::hint::black_box;

fn updates(c: &mut Criterion) {
    let mut group = c.benchmark_group("updates");
    for size in [64_u64, 1024] {
        let mut children: Vec<Object> = (1..size).map(|_| "label".into()).collect();
        let button = Button::new("button");
        let id = button.id;
        children.push(button.into());
        let mut world = World::new(Board {
            children,
            ..Default::default()
        });
        group.bench_function(BenchmarkId::new("last_button", size), |b| {
            b.iter(|| {
                world.set_button_text(Some(black_box(id)), "updated");
                black_box(&world);
            })
        });
        group.bench_function(BenchmarkId::new("broadcast_labels", size), |b| {
            b.iter(|| {
                world.set_text(None, "updated");
                black_box(&world);
            })
        });

        let mut switch = Switch {
            children: (0..size).map(|_| Text::default().into()).collect(),
            ..Default::default()
        };
        let observer = switch.clone();
        let last = size as usize - 1;
        group.bench_function(BenchmarkId::new("switch_selection", size), |b| {
            b.iter(|| {
                switch.switch_to(last - observer.active_index());
                black_box(observer.active_index())
            })
        });
    }
    group.finish();
}

criterion_group!(benches, updates);
criterion_main!(benches);
