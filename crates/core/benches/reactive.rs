use criterion::{Criterion, criterion_group, criterion_main};
use snow_ui::{AppContext, Board, Object, State, World, bench_support::Bindings};
use std::{hint::black_box, sync::mpsc, time::Instant};

fn reactive(c: &mut Criterion) {
    let mut group = c.benchmark_group("reactive");
    for (name, total, affected, writes) in [
        ("one_of_10000", 10000, 1, 1),
        ("fanout_1000", 1000, 1000, 1),
        ("burst_1000", 1, 1, 1000),
        ("unobserved", 0, 0, 1),
    ] {
        let mut bindings = Bindings::default();
        let source = State::new(0u64);
        for _ in 0..affected {
            bindings.bind(&source);
        }
        for _ in affected..total {
            bindings.bind(&State::new(0));
        }
        group.bench_function(name, |b| {
            b.iter(|| {
                for _ in 0..writes {
                    source.update(|n| *n += 1);
                }
                assert_eq!(bindings.refresh(), affected);
            })
        });
    }
    let mut list = Board {
        children: (0..10000).map(|_| Object::from("label")).collect(),
        ..Default::default()
    };
    let last = list.children.last().unwrap().id();
    let mut world = World::new(list.clone());
    list.children.reverse();
    world.reconcile(list.clone());
    let Object::Element(snow_ui::Element::Board(result)) = &world.root else {
        unreachable!()
    };
    assert_eq!(result.children[0].id(), last);
    assert_eq!(result.children.len(), 10000);
    group.bench_function("reverse_10000", |b| {
        b.iter_batched(
            || {
                list.children.reverse();
                list.clone()
            },
            |next| {
                world.reconcile(next);
                black_box(&world);
            },
            criterion::BatchSize::PerIteration,
        )
    });
    group.bench_function("four_apps", |b| {
        b.iter_custom(|iterations| {
            std::thread::scope(|scope| {
                let (ready, initialized) = mpsc::channel();
                let (done, completed) = mpsc::channel();
                for _ in 0..4 {
                    let ready = ready.clone();
                    let done = done.clone();
                    scope.spawn(move || {
                        AppContext::new().enter(|| {
                            let mut bindings = Bindings::default();
                            let source = State::new(0);
                            bindings.bind(&source);
                            let (start, wait) = mpsc::channel();
                            ready.send(start).unwrap();
                            drop(ready);
                            wait.recv().unwrap();
                            for i in 1..=iterations {
                                source.set(i);
                                assert_eq!(bindings.refresh(), 1);
                            }
                            done.send(()).unwrap();
                        })
                    });
                }
                drop(ready);
                drop(done);
                let workers: Vec<_> = initialized.iter().take(4).collect();
                assert_eq!(workers.len(), 4);
                let start = Instant::now();
                for worker in workers {
                    worker.send(()).unwrap();
                }
                for _ in 0..4 {
                    completed.recv().unwrap();
                }
                start.elapsed()
            })
        })
    });
    group.finish();
}
criterion_group!(benches, reactive);
criterion_main!(benches);
