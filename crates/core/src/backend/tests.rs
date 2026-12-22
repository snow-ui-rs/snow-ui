#[cfg(not(target_arch = "wasm32"))]
use super::masonry_backend::MasonryAdapter;
use super::{SnowMessage, SnowNode, SnowUpdate, SnowWorld};

#[test]
fn button_click_updates_live_world_text() {
    let mut adapter = MasonryAdapter::new();
    let initial = SnowWorld {
        data: Default::default(),
        root: SnowNode::Column {
            children: vec![
                SnowNode::Text {
                    text: "Snow UI + Masonry".to_string(),
                    id: 1,
                },
                SnowNode::Button {
                    text: "Clicked 0 times".to_string(),
                    id: 2,
                },
            ],
        },
    };
    adapter.set_world(initial.clone());

    let next = SnowWorld {
        data: Default::default(),
        root: SnowNode::Column {
            children: vec![
                SnowNode::Text {
                    text: "Snow UI + Masonry".to_string(),
                    id: 1,
                },
                SnowNode::Button {
                    text: "Clicked 0 times".to_string(),
                    id: 2,
                },
            ],
        },
    };

    let _ = adapter.apply_message_and_rebuild(
        &next,
        &SnowMessage::ButtonClicked {
            button_id: 2,
            count: 1,
        },
    );

    let button = adapter.world().root.find_button(2);
    assert!(button.is_some());
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 1 times"));
}

#[test]
fn adapter_syncs_state_from_world() {
    let mut adapter = MasonryAdapter::new();
    adapter.set_world(SnowWorld {
        data: Default::default(),
        root: SnowNode::Column {
            children: vec![
                SnowNode::Text {
                    text: "Snow UI + Masonry".to_string(),
                    id: 1,
                },
                SnowNode::Button {
                    text: "Clicked 7 times".to_string(),
                    id: 2,
                },
            ],
        },
    });

    adapter.sync_state_from_world();

    assert_eq!(adapter.state().get(1, ""), "Snow UI + Masonry");
    assert_eq!(adapter.state().get(2, ""), "Clicked 7 times");
}

#[test]
fn update_api_changes_node_text_by_id() {
    let mut root = SnowNode::Column {
        children: vec![
            SnowNode::Text {
                text: "before".to_string(),
                id: 5,
            },
            SnowNode::Button {
                text: "old".to_string(),
                id: 6,
            },
        ],
    };

    root.apply_update(&SnowUpdate::SetText {
        id: 5,
        text: "after".to_string(),
    });
    root.apply_update(&SnowUpdate::SetButtonText {
        id: 6,
        text: "new".to_string(),
    });

    assert!(matches!(root.find_button(6), Some(SnowNode::Button { text, .. }) if text == "new"));
    assert!(matches!(root.find_text(5), Some(SnowNode::Text { text, .. }) if text == "after"));
}

#[test]
fn button_click_message_creates_expected_updates() {
    let updates = SnowMessage::ButtonClicked {
        button_id: 2,
        count: 3,
    }
    .to_updates();

    assert_eq!(updates.len(), 2);
    assert!(matches!(
        updates[0],
        SnowUpdate::SetButtonText { id: 2, ref text } if text == "Clicked 3 times"
    ));
    assert!(matches!(
        updates[1],
        SnowUpdate::SetText { id: 1, ref text } if text == "Snow UI + Masonry (3)"
    ));
}

#[test]
fn runtime_mount_and_dispatch_update_world() {
    let mut runtime = super::SnowRuntime::new();
    let world = SnowWorld {
        data: Default::default(),
        root: SnowNode::Column {
            children: vec![
                SnowNode::Text {
                    text: "Snow UI + Masonry".to_string(),
                    id: 1,
                },
                SnowNode::Button {
                    text: "Clicked 0 times".to_string(),
                    id: 2,
                },
            ],
        },
    };

    runtime.mount(world.clone());
    runtime.dispatch(&SnowMessage::ButtonClicked {
        button_id: 2,
        count: 1,
    });

    let button = runtime.world().root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 1 times"));
}

#[test]
fn runtime_step_handles_message_and_renders() {
    let mut runtime = super::SnowRuntime::new();
    runtime.mount(SnowWorld {
        data: Default::default(),
        root: SnowNode::Column {
            children: vec![
                SnowNode::Text {
                    text: "Snow UI + Masonry".to_string(),
                    id: 1,
                },
                SnowNode::Button {
                    text: "Clicked 0 times".to_string(),
                    id: 2,
                },
            ],
        },
    });

    let _ = runtime.step(&SnowMessage::ButtonClicked {
        button_id: 2,
        count: 2,
    });

    let button = runtime.world().root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 2 times"));
}

#[test]
fn app_wrapper_steps_world_and_updates_button() {
    let mut app = super::SnowApp::new(SnowWorld {
        data: Default::default(),
        root: SnowNode::Column {
            children: vec![
                SnowNode::Text {
                    text: "Snow UI + Masonry".to_string(),
                    id: 1,
                },
                SnowNode::Button {
                    text: "Clicked 0 times".to_string(),
                    id: 2,
                },
            ],
        },
    });

    let _ = app.step(&SnowMessage::ButtonClicked {
        button_id: 2,
        count: 4,
    });

    let button = app.world().root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 4 times"));
}

#[test]
fn app_run_updates_and_renders_in_one_call() {
    let mut app = super::SnowApp::new(SnowWorld {
        data: Default::default(),
        root: SnowNode::Column {
            children: vec![
                SnowNode::Text {
                    text: "Snow UI + Masonry".to_string(),
                    id: 1,
                },
                SnowNode::Button {
                    text: "Clicked 0 times".to_string(),
                    id: 2,
                },
            ],
        },
    });

    let _ = app.run(&SnowMessage::ButtonClicked {
        button_id: 2,
        count: 5,
    });

    let button = app.world().root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 5 times"));
}

#[test]
fn component_constructors_and_world_builder_work() {
    let root = SnowNode::column(vec![
        SnowNode::text(1, "hello"),
        SnowNode::button(2, "press"),
    ]);

    let world = SnowWorld::new(root.clone());
    let app = super::SnowApp::with_root(root.clone());

    assert!(matches!(world.root, SnowNode::Column { .. }));
    assert!(matches!(app.world().root, SnowNode::Column { .. }));
}

#[test]
fn app_mount_and_root_replacement_keep_runtime_in_sync() {
    let mut app = super::SnowApp::new(SnowWorld::new(SnowNode::text(1, "before")));
    app.mount(SnowWorld::new(SnowNode::button(2, "after")));
    app.set_root(SnowNode::button(3, "final"));

    let button = app.world().root.find_button(3);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "final"));
}

#[test]
fn component_api_builds_a_root_tree() {
    let component = super::SnowComponent::column(vec![
        super::SnowComponent::text(1, "hello"),
        super::SnowComponent::button(2, "press"),
    ]);

    let root = component.clone().into_node();
    let app = super::SnowApp::with_component(component);

    assert!(matches!(root, SnowNode::Column { .. }));
    assert!(matches!(app.world().root, SnowNode::Column { .. }));
}

#[test]
fn stateful_view_tracks_component_state_and_mounts_into_app() {
    let mut view = super::SnowView::new(super::SnowComponent::column(vec![
        super::SnowComponent::text(1, "hello"),
        super::SnowComponent::button(2, "press"),
    ]));

    view.set_text(1, "hello again");
    let app = super::SnowApp::with_view(view.clone());

    assert_eq!(view.state.get(&1).unwrap(), "hello again");
    assert!(matches!(app.world().root, SnowNode::Column { .. }));
}

#[test]
fn app_lifecycle_supports_mount_component_and_handle_event() {
    let mut app = super::SnowApp::new(super::SnowWorld::new(super::SnowNode::column(vec![
        super::SnowNode::text(1, "before"),
        super::SnowNode::button(2, "Clicked 0 times"),
    ])));

    app.mount_component(super::SnowComponent::column(vec![
        super::SnowComponent::text(1, "Snow UI + Masonry"),
        super::SnowComponent::button(2, "Clicked 0 times"),
    ]));
    app.handle_event(&super::SnowMessage::ButtonClicked {
        button_id: 2,
        count: 7,
    });

    let button = app.world().root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 7 times"));
}

#[test]
fn view_apply_message_updates_its_bound_component() {
    let mut view = super::SnowView::new(super::SnowComponent::column(vec![
        super::SnowComponent::text(1, "before"),
        super::SnowComponent::button(2, "Clicked 0 times"),
    ]));

    view.apply_message(&super::SnowMessage::ButtonClicked {
        button_id: 2,
        count: 3,
    });

    assert_eq!(view.state.get(&2), Some(&"Clicked 3 times".to_string()));
    assert!(matches!(
        view.component.into_node(),
        SnowNode::Column { .. }
    ));
}

#[test]
fn app_public_constructors_and_view_mount_are_stable() {
    let view = super::SnowView::new(super::SnowComponent::column(vec![
        super::SnowComponent::text(1, "hello"),
        super::SnowComponent::button(2, "view"),
    ]));

    let from_root = super::SnowApp::from_root(super::SnowNode::text(3, "root"));
    let from_component = super::SnowApp::from_component(super::SnowComponent::text(4, "component"));
    let from_view = super::SnowApp::from_view(view);

    assert!(matches!(from_root.world().root, SnowNode::Text { .. }));
    assert!(matches!(from_component.world().root, SnowNode::Text { .. }));
    assert!(matches!(from_view.world().root, SnowNode::Column { .. }));
}

#[test]
fn reducer_style_updates_are_supported_by_view_and_app() {
    let mut view = super::SnowView::new(super::SnowComponent::button(2, "before"));
    view.update_button_text(2, "after");

    let mut app = super::SnowApp::from_view(view.clone());
    app.update_view(&super::SnowUpdate::SetButtonText {
        id: 2,
        text: "final".to_string(),
    });

    assert_eq!(view.state.get(&2), Some(&"after".to_string()));
    assert!(
        matches!(app.world().root.find_button(2), Some(SnowNode::Button { text, .. }) if text == "final")
    );
}

#[test]
fn action_layer_converts_to_message_and_dispatches() {
    let mut app = super::SnowApp::from_component(super::SnowComponent::button(2, "before"));
    app.dispatch_action(&super::SnowAction::ButtonClicked {
        button_id: 2,
        count: 8,
    });

    let button = app.world().root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 8 times"));
}

#[test]
fn app_launch_and_start_methods_follow_the_same_lifecycle() {
    let mut app = super::SnowApp::from_component(super::SnowComponent::button(2, "before"));
    let _ = app.launch(&super::SnowMessage::ButtonClicked {
        button_id: 2,
        count: 9,
    });
    let _ = app.start(&super::SnowMessage::ButtonClicked {
        button_id: 2,
        count: 10,
    });

    let button = app.world().root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "Clicked 10 times"));
}

#[test]
fn state_binding_syncs_view_state_back_into_the_root_tree() {
    let mut view = super::SnowView::new(super::SnowComponent::button(2, "before"));
    view.update_button_text(2, "after");

    let root = view.bind_state_to_node();
    let button = root.find_button(2);
    assert!(matches!(button, Some(SnowNode::Button { text, .. }) if text == "after"));
}

#[test]
fn component_roundtrips_into_library_object_and_world() {
    let component = super::SnowComponent::column(vec![
        super::SnowComponent::text(1, "hello"),
        super::SnowComponent::button(2, "press"),
    ]);

    let object: crate::object::Object = component.clone().into();
    let world: crate::object::World = super::SnowWorld::new(component.into_node()).into();

    assert!(matches!(
        object,
        crate::object::Object::Element(crate::elements::Element::Board(_))
    ));
    assert!(matches!(
        world.root,
        crate::object::Object::Element(crate::elements::Element::Board(_))
    ));
}

#[test]
fn component_into_world_matches_the_library_world_bridge() {
    let component = super::SnowComponent::column(vec![
        super::SnowComponent::text(1, "hello"),
        super::SnowComponent::button(2, "press"),
    ]);

    let world = component.into_world();
    assert!(matches!(
        world.root,
        crate::object::Object::Element(crate::elements::Element::Board(_))
    ));
}

#[test]
fn component_instance_owns_state_and_converts_to_world() {
    let mut instance = super::SnowComponentInstance::new(super::SnowComponent::button(2, "before"));
    instance.update_text(2, "after");

    let world = instance.into_world();
    let button = world.root.clone();
    let _ = button;

    assert!(matches!(
        world.root,
        crate::object::Object::Element(crate::elements::Element::Button(_))
    ));
}

#[test]
fn library_world_applies_runtime_message_to_button_text() {
    let mut world = crate::object::World {
        root: crate::object::Object::Element(crate::elements::Element::Button(
            crate::elements::Button::new("before"),
        )),
        data: crate::data::Data::default(),
    };

    world.apply_message(&super::SnowMessage::ButtonClicked {
        button_id: 0,
        count: 3,
    });

    match &world.root {
        crate::object::Object::Element(crate::elements::Element::Button(button)) => {
            assert_eq!(button.text.as_ref(), "Clicked 3 times");
        }
        other => panic!("unexpected object shape: {other:?}"),
    }
}

#[test]
fn app_exposes_active_component_instance_state() {
    let mut app = super::SnowApp::from_component(super::SnowComponent::button(2, "before"));
    app.update(&super::SnowMessage::ButtonClicked {
        button_id: 2,
        count: 6,
    });

    assert!(app.instance().is_some());
    assert_eq!(
        app.instance().unwrap().state.get(&2),
        Some(&"Clicked 6 times".to_string())
    );
}

#[test]
fn app_can_be_built_from_real_library_world() {
    let world = crate::object::World {
        root: crate::object::Object::Element(crate::elements::Element::Row(crate::layout::Row {
            children: vec![crate::object::Object::Element(
                crate::elements::Element::Button(crate::elements::Button::new("hello")),
            )],
            ..crate::layout::Row::default()
        })),
        data: crate::data::Data::default(),
    };

    let app = super::SnowApp::from_world(world.clone());
    let app2 = super::SnowApp::with_world(world);

    assert!(matches!(app.world().root, SnowNode::Row { .. }));
    assert!(matches!(app2.world().root, SnowNode::Row { .. }));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn box_dimensions_reach_native_renderers() {
    use masonry::{layout::Length, properties::Dimensions};
    let world = SnowWorld::new(SnowNode::box_(123.5, 64., vec![]));
    let expected = Dimensions::width(Length::px(123.5)).with_height(Length::px(64.));
    let mut adapter = MasonryAdapter::new();
    let direct = adapter.build_world(&world);
    let library: crate::World = world.into();
    for widget in [
        direct,
        adapter.render_library_world(&library),
        library.into_masonry_widget(),
    ] {
        assert_eq!(widget.properties.get::<Dimensions>(), Some(&expected));
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn rebuild_keeps_the_snapshot_order_after_dispatch() {
    let mut adapter = MasonryAdapter::new();
    adapter.set_world(SnowWorld::new(SnowNode::row(vec![
        SnowNode::button(2, "click"),
        SnowNode::text(3, "edited"),
    ])));
    let snapshot = SnowWorld::new(SnowNode::row(vec![
        SnowNode::text(3, "original"),
        SnowNode::button(4, "added"),
        SnowNode::button(2, "click"),
    ]));
    let _ = adapter.apply_message_and_rebuild(
        &snapshot,
        &SnowMessage::ButtonClicked {
            button_id: 2,
            count: 1,
        },
    );
    let SnowNode::Row { children } = &adapter.world().root else {
        unreachable!()
    };
    assert_eq!(children.len(), 3);
    assert!(matches!(&children[0],SnowNode::Text{text,..} if text=="edited"));
    assert_eq!(adapter.world().button_ids(), vec![4, 2]);
    assert!(matches!(&children[2], SnowNode::Button{text,..} if text=="Clicked 1 times"));
}

#[test]
fn legacy_setters_do_not_share_an_anonymous_state_slot() {
    let mut root = SnowNode::row(vec![
        SnowNode::text(0, "a"),
        SnowNode::button(0, "b"),
        SnowNode::button(0, "c"),
    ]);
    root.set_text_by_id(0, "label");
    root.set_button_text(0, "button");
    let SnowNode::Row { children } = root else {
        unreachable!()
    };
    assert!(matches!(&children[0],SnowNode::Text{text,..} if text=="label"));
    for child in &children[1..] {
        assert!(matches!(child,SnowNode::Button{text,..} if text=="button"));
    }
    let mut state = super::SnowState::default();
    state.set(0, "shared");
    assert_eq!(state.get(0, "original"), "original");
}
