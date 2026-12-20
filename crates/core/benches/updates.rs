//! CPU cost of model lookup, update dispatch and switch selection.
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use snow_ui::{SnowMessage, SnowNode, SnowRuntime, SnowWorld, Switch, Text};
use std::hint::black_box;

fn updates(c: &mut Criterion) {
    let mut group = c.benchmark_group("updates");
    for size in [64_u64, 1024] {
        let mut children: Vec<_> = (1..size).map(|id| SnowNode::text(id, "label")).collect();
        children.push(SnowNode::button(size, "button"));
        let mut root = SnowNode::column(children);
        assert!(root.update_by_id(size, "ready"));
        group.bench_function(BenchmarkId::new("last_button", size), |b| {
            b.iter(|| root.update_by_id(black_box(size), "updated"))
        });

        let mut runtime = SnowRuntime::new();
        runtime.mount(SnowWorld::new(root));
        let mut count = 0;
        group.bench_function(BenchmarkId::new("dispatch", size), |b| {
            b.iter(|| {
                count += 1;
                runtime.dispatch(&SnowMessage::ButtonClicked {
                    button_id: size,
                    count,
                });
                black_box(runtime.world());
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
