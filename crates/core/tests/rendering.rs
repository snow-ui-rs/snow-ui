use snow_ui::prelude::*;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::{wasm_bindgen_test, wasm_bindgen_test_configure};

#[cfg(target_arch = "wasm32")]
wasm_bindgen_test_configure!(run_in_browser);

fn pages() -> Switch {
    Switch {
        children: vec![
            TextInput {
                name: "first",
                ..default()
            }
            .with_value("one")
            .into(),
            TextInput {
                name: "second",
                ..default()
            }
            .with_value("two")
            .into(),
        ],
        ..default()
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn selection_follows_clones_but_not_identical_siblings() {
    let mut switch = pages();
    let copy = switch.clone();
    let sibling = Switch {
        children: switch.children.clone(),
        ..default()
    };
    switch.switch_to(usize::MAX);
    assert_eq!(switch.id, copy.id);
    assert_ne!(switch.id, sibling.id);
    assert_eq!(copy.active_index(), 1);
    assert_eq!(sibling.active_index(), 0);
    let empty = Switch {
        active: 9,
        ..default()
    };
    assert_eq!(empty.active_index(), 0);
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn edits_survive_remount_and_reset_only_affects_visible_fields() {
    let mut switch = pages();
    let form = Form {
        children: vec![switch.clone().into()],
        ..default()
    };
    switch.switch_to(1);
    let Object::Element(snow_ui::Element::TextInput(field)) = &switch.children[1] else {
        unreachable!()
    };
    field.value.set("edited".into());
    assert_eq!(form.values(), [("second".into(), "edited".into())]);
    switch.switch_to(0);
    form.reset_values();
    switch.switch_to(1);
    assert_eq!(form.values(), [("second".into(), "edited".into())]);
    form.reset_values();
    assert_eq!(form.values(), [("second".into(), "two".into())]);
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn switching_preserves_sibling_focus_and_releases_detached_listeners() {
    use wasm_bindgen::JsCast;
    use web_sys::{Event, HtmlInputElement};
    async fn flush() {
        wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(
            &wasm_bindgen::JsValue::NULL,
        ))
        .await
        .unwrap();
    }
    let doc = web_sys::window().unwrap().document().unwrap();
    let root = doc.create_element("div").unwrap();
    root.set_id("snow-root");
    doc.body().unwrap().append_child(&root).unwrap();
    let switch = pages();
    let Object::Element(snow_ui::Element::TextInput(first)) = &switch.children[0] else {
        unreachable!()
    };
    let saved = first.value.clone();
    let toggle = Button::new("toggle");
    let control = std::sync::Mutex::new(switch.clone());
    AppContext::new().launch(|| {
        register_click_handler(toggle.id, move || {
            let mut switch = control.lock().unwrap();
            let next = 1 - switch.active_index();
            switch.switch_to(next);
        });
        World {
            root: Board {
                children: vec![
                    TextInput {
                        name: "outside",
                        ..default()
                    }
                    .with_value("stable")
                    .into(),
                    switch.into(),
                    toggle.into(),
                ],
                ..default()
            }
            .into(),
            ..default()
        }
    });
    let input = |name: &str| {
        root.query_selector(&format!("input[name='{name}']"))
            .unwrap()
            .unwrap()
            .dyn_into::<HtmlInputElement>()
            .unwrap()
    };
    let first = input("first");
    first.set_value("draft");
    first.dispatch_event(&Event::new("input").unwrap()).unwrap();
    flush().await;
    let outside = input("outside");
    outside.focus().unwrap();
    outside.set_selection_range(1, 4).unwrap();
    let button = root.query_selector("button").unwrap().unwrap();
    let toggle = || {
        button
            .dispatch_event(&Event::new("click").unwrap())
            .unwrap()
    };
    toggle();
    flush().await;
    assert_eq!(input("second").value(), "two");
    assert_eq!(outside, input("outside"));
    assert_eq!(
        doc.active_element().unwrap(),
        outside.clone().unchecked_into::<web_sys::Element>()
    );
    assert_eq!(outside.selection_start().unwrap(), Some(1));
    assert_eq!(outside.selection_end().unwrap(), Some(4));
    first.set_value("stale");
    first.dispatch_event(&Event::new("input").unwrap()).unwrap();
    assert_eq!(saved.get(), "draft");
    toggle();
    flush().await;
    assert_eq!(input("first").value(), "draft");
    snow_ui::launch(World::default);
    root.remove();
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn model_updates_target_only_the_named_widget_across_conversions() {
    use snow_ui::{SnowComponent, SnowNode, SnowUpdate};
    let mut world = SnowComponent::row(vec![
        SnowComponent::button(71, "first"),
        SnowComponent::button(72, "second"),
        SnowComponent::text(73, "label"),
    ])
    .into_world();
    assert_eq!(world.button_ids(), [71, 72]);
    world.apply_update(&SnowUpdate::SetButtonText {
        id: 72,
        text: "changed".into(),
    });
    world.apply_update(&SnowUpdate::SetText {
        id: 99,
        text: "missing".into(),
    });
    let snapshot = SnowNode::from(world.root);
    assert!(
        matches!(snapshot.find_button(71), Some(SnowNode::Button {text, ..}) if text == "first")
    );
    assert!(
        matches!(snapshot.find_button(72), Some(SnowNode::Button {text, ..}) if text == "changed")
    );
    assert!(matches!(snapshot.find_text(73), Some(SnowNode::Text {text, ..}) if text == "label"));
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn direct_writes_update_bound_text_without_replacing_unchanged_nodes() {
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    root.set_id("snow-root");
    document.body().unwrap().append_child(&root).unwrap();
    let state = State::new(1);
    AppContext::new().launch(|| World {
        root: Text::from_state(&state).into(),
        ..default()
    });
    let label = root.first_child().unwrap();
    let original = label.first_child().unwrap();
    state.set(1);
    wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&wasm_bindgen::JsValue::NULL))
        .await
        .unwrap();
    assert_eq!(original, label.first_child().unwrap());
    state.set(2);
    state.update(|value| *value += 1);
    wasm_bindgen_futures::JsFuture::from(js_sys::Promise::resolve(&wasm_bindgen::JsValue::NULL))
        .await
        .unwrap();
    assert_eq!(label.text_content().unwrap(), "3");
    assert_eq!(label, root.first_child().unwrap());
    snow_ui::launch(World::default);
    root.remove();
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn dynamic_text_is_released_after_the_last_owner_drops() {
    use snow_ui::{Element, SnowNode};
    use std::sync::Arc;

    let Object::Element(Element::Text(mut label)) = Object::from(SnowNode::text(1, "before"))
    else {
        unreachable!()
    };
    let Object::Element(Element::Button(mut button)) = Object::from(SnowNode::button(2, "before"))
    else {
        unreachable!()
    };
    let clone = button.clone();
    let original = Arc::downgrade(&button.text);
    button.set_text("after");
    assert_eq!(clone.text.as_ref(), "before");
    drop(clone);
    assert!(original.upgrade().is_none());

    for index in 0..1000 {
        let previous_label = Arc::downgrade(&label.text);
        let previous_button = Arc::downgrade(&button.text);
        label.set_text(format!("label {index}"));
        button.set_text(format!("button {index}"));
        assert!(previous_label.upgrade().is_none());
        assert!(previous_button.upgrade().is_none());
    }
    assert_eq!(label.visible_text(), "label 999");
    assert_eq!(button.text.as_ref(), "button 999");
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn macros_accept_owned_and_borrowed_labels() {
    #[derive(IntoObject)]
    struct Borrowed<'a>(&'a str);
    #[derive(IntoObject)]
    struct Owned(String);
    let items: Vec<Object> = {
        let source = String::from("雪");
        let text = source.as_str();
        let first: Object = obj!(Text { text });
        list![
            first,
            Borrowed(text),
            Owned(source.clone()),
            Button {
                text: format!("{source}!")
            }
        ]
    };
    for item in &items[..3] {
        assert!(
            matches!(item, Object::Element(snow_ui::Element::Text(label)) if label.visible_text() == "雪")
        );
    }
    assert!(
        matches!(&items[3], Object::Element(snow_ui::Element::Button(button)) if button.text.as_ref() == "雪!")
    );
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn world_conversion_preserves_live_fields_branches_and_application_data() {
    use snow_ui::{Element, SnowApp, SnowWorld};
    let button = Button::new("save");
    let id = button.id;
    let restored = Object::from(snow_ui::SnowNode::from(Object::from(button)));
    assert!(matches!(restored, Object::Element(Element::Button(b)) if b.id == id));
    let mut switch = pages();
    let world = World {
        root: switch.clone().into(),
        data: Data::default(),
    };
    let count = world.data.insert("count", 1usize);
    let app = SnowApp::from_world(world);
    let model: SnowWorld = app.world().clone();
    let restored: World = model.into();
    count.set(9);
    assert_eq!(restored.data.get::<usize>("count").unwrap().get(), 9);
    switch.switch_to(1);
    let Object::Element(Element::TextInput(input)) = &switch.children[1] else {
        unreachable!()
    };
    input.value.set("still live".into());
    let Object::Element(Element::Switch(saved)) = restored.root else {
        panic!("lost switch")
    };
    assert_eq!(saved.id, switch.id);
    assert_eq!(saved.active_index(), 1);
    assert_eq!(saved.children.len(), 2);
    let Object::Element(Element::TextInput(saved_input)) = &saved.children[1] else {
        panic!("lost input")
    };
    assert_eq!(saved_input.id, input.id);
    assert_eq!(saved_input.value.get(), "still live");
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn mounting_a_view_keeps_existing_overrides_and_typed_updates_in_sync() {
    use snow_ui::{SnowApp, SnowComponent, SnowNode, SnowUpdate, SnowView};
    let mut view = SnowView::new(SnowComponent::button(1, "initial"));
    view.set_text(1, "edited");
    let mut app = SnowApp::from_view(view);
    assert_eq!(app.instance().unwrap().state[&1], "edited");
    app.update_view(&SnowUpdate::SetText {
        id: 1,
        text: "wrong type".into(),
    });
    assert_eq!(app.instance().unwrap().state[&1], "edited");
    app.update_view(&SnowUpdate::SetButtonText {
        id: 0,
        text: "all".into(),
    });
    assert_eq!(app.instance().unwrap().state[&1], "all");
    assert!(matches!(&app.world().root, SnowNode::Button {text, ..} if text == "all"));
}

async fn check_handler_progress() {
    use futures::{
        StreamExt,
        channel::{mpsc, oneshot},
    };
    use std::sync::Arc;
    struct Work(u8);
    impl Message for Work {}
    struct Other;
    impl Message for Other {}
    struct Worker {
        events: mpsc::UnboundedSender<u8>,
        gate: Option<oneshot::Receiver<()>>,
    }
    impl MessageHandler<Work> for Worker {
        async fn handle(&mut self, msg: &Work, _: &mut MessageContext) {
            if let Some(gate) = self.gate.take() {
                self.events.unbounded_send(0).unwrap();
                gate.await.unwrap();
            }
            self.events.unbounded_send(msg.0).unwrap();
        }
    }
    impl MessageHandler<Other> for Worker {
        async fn handle(&mut self, _: &Other, _: &mut MessageContext) {
            self.events.unbounded_send(3).unwrap();
        }
    }

    let bus = snow_ui::EventBus::new();
    let (release, gate) = oneshot::channel();
    let (events, mut rx) = mpsc::unbounded();
    let slow = Arc::new(HandlerMutex::new(Worker {
        events: events.clone(),
        gate: Some(gate),
    }));
    bus.register_handler::<_, Work>(slow.clone());
    bus.register_handler::<_, Other>(slow);
    bus.send(Work(1));
    assert_eq!(rx.next().await, Some(0));
    bus.send(Work(2));
    bus.register_handler::<_, Other>(Arc::new(HandlerMutex::new(Worker { events, gate: None })));
    bus.send(Other);
    assert_eq!(rx.next().await, Some(3));
    release.send(()).unwrap();
    for expected in [1, 2, 3] {
        assert_eq!(rx.next().await, Some(expected));
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn unrelated_handlers_make_progress_while_one_is_suspended() {
    snow_ui::runtime::run(async {
        tokio::time::timeout(std::time::Duration::from_secs(3), check_handler_progress())
            .await
            .unwrap();
    });
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn unrelated_handlers_make_progress_while_one_is_suspended() {
    check_handler_progress().await;
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn contexts_isolate_messages_and_identical_click_ids() {
    use futures::FutureExt;
    struct Ping;
    impl Message for Ping {}
    let first = AppContext::new();
    let second = AppContext::new();
    let id = WidgetId::new();
    for app in [&first, &second] {
        app.enter(|| register_click_handler(id, || event_bus().send(Ping)));
    }
    let mut a = first.event_bus().subscribe::<Ping>();
    let mut b = second.event_bus().subscribe::<Ping>();
    first.enter(|| {
        second.enter(|| trigger_click_handler(id));
        assert!(a.recv().now_or_never().is_none());
        assert_eq!(b.recv().now_or_never(), Some(Ok(())));
        trigger_click_handler(id);
    });
    assert_eq!(a.recv().now_or_never(), Some(Ok(())));
    assert!(b.recv().now_or_never().is_none());
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn captured_bus_does_not_keep_application_alive() {
    use futures::FutureExt;
    use std::sync::Arc;
    struct Ping;
    impl Message for Ping {}
    struct Handler;
    impl MessageHandler<Ping> for Handler {
        async fn handle(&mut self, _: &Ping, _: &mut MessageContext) {}
    }

    let app = AppContext::new();
    let bus = app.event_bus();
    let mut receiver = bus.subscribe::<Ping>();
    let value = Arc::new(());
    let probe = Arc::downgrade(&value);
    app.enter(|| {
        let captured = event_bus();
        let id = WidgetId::new();
        register_click_handler(id, move || {
            let _ = &value;
            captured.send(Ping);
        });
        trigger_click_handler(id);
    });
    assert_eq!(receiver.recv().now_or_never(), Some(Ok(())));
    drop(app);
    assert!(probe.upgrade().is_none());
    assert!(matches!(receiver.recv().now_or_never(), Some(Err(_))));
    assert!(matches!(
        bus.subscribe::<Ping>().recv().now_or_never(),
        Some(Err(_))
    ));
    let other = AppContext::new();
    let mut unrelated = other.event_bus().subscribe::<Ping>();
    other.enter(|| {
        bus.send(Ping);
        let handler = Arc::new(HandlerMutex::new(Handler));
        let weak = Arc::downgrade(&handler);
        bus.register_handler::<_, Ping>(handler);
        assert!(weak.upgrade().is_none());
    });
    assert!(unrelated.recv().now_or_never().is_none());
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn mounted_instance_edits_reach_the_world_without_losing_data() {
    use snow_ui::{SnowApp, SnowNode, SnowUpdate};
    let mut app = SnowApp::from_component(SnowNode::row(vec![
        SnowNode::text(1, "before"),
        SnowNode::button(2, "save"),
    ]));
    app.world().data.insert("n", 42usize);
    app.instance_mut().unwrap().set_text(1, "edited");
    assert!(
        matches!(app.world().root.find_text(1),Some(SnowNode::Text{text,..}) if text=="edited")
    );
    app.instance_mut()
        .unwrap()
        .state
        .insert(1, "override".into());
    app.update_view(&SnowUpdate::SetButtonText {
        id: 0,
        text: "done".into(),
    });
    assert!(
        matches!(app.world().root.find_text(1),Some(SnowNode::Text{text,..}) if text=="override")
    );
    assert_eq!(app.world().data.get::<usize>("n").unwrap().get(), 42);
    app.set_root(SnowNode::text(3, "new"));
    assert!(app.instance().is_none());
    assert!(app.world().root.find_text(3).is_some());
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn anonymous_labels_are_independent_and_broadcasts_are_typed() {
    use snow_ui::{SnowNode, SnowUpdate, SnowView};
    let mut view = SnowView::new(SnowNode::row(vec![
        SnowNode::text(0, "a"),
        SnowNode::button(0, "b"),
        SnowNode::text(0, "c"),
    ]));
    assert!(!view.state.contains_key(&0));
    let SnowNode::Row { children } = view.bind_state() else {
        unreachable!()
    };
    assert!(matches!(&children[0], SnowNode::Text{text,..} if text=="a"));
    assert!(matches!(&children[2], SnowNode::Text{text,..} if text=="c"));
    view.apply_update(&SnowUpdate::SetText {
        id: 0,
        text: "all".into(),
    });
    let SnowNode::Row { children } = view.bind_state() else {
        unreachable!()
    };
    assert!(matches!(&children[0], SnowNode::Text{text,..} if text=="all"));
    assert!(matches!(&children[1], SnowNode::Button{text,..} if text=="b"));
    assert!(matches!(&children[2], SnowNode::Text{text,..} if text=="all"));
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn nested_column_and_box_roundtrip() {
    use snow_ui::SnowNode;
    let root = SnowNode::column(vec![SnowNode::box_(
        123.5,
        64.,
        vec![SnowNode::text(7, "item")],
    )]);
    let SnowNode::Column { children } = SnowNode::from(Object::from(root)) else {
        panic!("lost column")
    };
    assert!(
        matches!(&children[0], SnowNode::Box{width,height,children} if *width==123.5 && *height==64. && children[0].find_text(7).is_some())
    );
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn reconcile_follows_keys_and_uses_the_new_structure() {
    use snow_ui::SnowNode as N;
    let old = N::box_(
        10.,
        20.,
        vec![
            N::text(1, "edit"),
            N::button(2, "pressed"),
            N::text(3, "removed"),
            N::button(4, "old"),
        ],
    );
    let next = N::box_(
        40.,
        50.,
        vec![
            N::text(5, "new"),
            N::button(2, "default"),
            N::text(4, "changed type"),
            N::text(1, "original"),
        ],
    );
    let N::Box {
        width,
        height,
        children,
    } = old.reconcile(&next)
    else {
        unreachable!()
    };
    assert_eq!((width, height, children.len()), (40., 50., 4));
    assert!(matches!(&children[0], N::Text { id: 5, .. }));
    assert!(matches!(&children[1],N::Button{text,..} if text=="pressed"));
    assert!(matches!(&children[2],N::Text{text,..} if text=="changed type"));
    assert!(matches!(&children[3],N::Text{text,..} if text=="edit"));
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn vertical_layout_and_pixel_dimensions_reach_the_dom() {
    use snow_ui::SnowNode as N;
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    root.set_id("snow-root");
    document.body().unwrap().append_child(&root).unwrap();
    snow_ui::launch_root(N::column(vec![N::box_(123.5, 64., vec![])]));
    let column = root.first_element_child().unwrap();
    assert!(
        column
            .get_attribute("style")
            .unwrap()
            .contains("flex-direction:column")
    );
    let child = column.first_element_child().unwrap();
    assert_eq!(child.client_width(), 124);
    assert_eq!(child.client_height(), 64);
    snow_ui::launch(World::default);
    root.remove();
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn reordered_inputs_keep_values_but_ambiguous_keys_use_fresh_content() {
    use snow_ui::SnowNode as N;
    let input = TextInput::default().with_value("original");
    let mut replacement = TextInput::default().with_value("new");
    replacement.id = input.id;
    input.value.set("edited".into());
    let old = N::column(vec![
        N::from(Object::from(input)),
        N::text(1, "old"),
        N::text(2, "old"),
    ]);
    let next = N::column(vec![
        N::text(1, "a"),
        N::text(1, "b"),
        N::from(Object::from(replacement)),
        N::text(0, "anonymous"),
    ]);
    let N::Column { children } = old.reconcile(&next) else {
        unreachable!()
    };
    assert!(matches!(&children[0],N::Text{text,..} if text=="a"));
    assert!(matches!(&children[1],N::Text{text,..} if text=="b"));
    let N::Widget(saved) = &children[2] else {
        unreachable!()
    };
    assert!(
        matches!(saved.as_ref(),Object::Element(snow_ui::Element::TextInput(field)) if field.value.get()=="edited")
    );
}
