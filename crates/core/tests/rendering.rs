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
fn targeted_updates_and_broadcasts_use_widget_identity() {
    use snow_ui::Element;
    let first = Button::new("first");
    let second = Button::new("second");
    let target = second.id;
    let label = Object::from("label");
    let mut world = World::new(Row {
        children: vec![first.into(), second.into(), label],
        ..default()
    });
    world.set_button_text(Some(target), "edited");
    world.set_text(Some(target), "wrong type");
    world.set_button_text(Some(WidgetId::new()), "missing");
    let Object::Element(Element::Row(row)) = &world.root else {
        unreachable!()
    };
    assert!(
        matches!(&row.children[0], Object::Element(Element::Button(b)) if b.text.as_ref()=="first")
    );
    assert!(
        matches!(&row.children[1], Object::Element(Element::Button(b)) if b.text.as_ref()=="edited")
    );
    world.set_text(None, "all");
    let Object::Element(Element::Row(row)) = &world.root else {
        unreachable!()
    };
    assert!(
        matches!(&row.children[1], Object::Element(Element::Button(b)) if b.text.as_ref()=="edited")
    );
    assert!(
        matches!(&row.children[2], Object::Element(Element::Text(t)) if t.visible_text()=="all")
    );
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
    use std::sync::Arc;
    let mut label = Text {
        text: "before".into(),
        ..default()
    };
    let mut button = Button::new("before");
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
fn world_clones_share_live_fields_branches_and_application_data() {
    use snow_ui::Element;
    let mut switch = pages();
    let world = World::new(switch.clone());
    let count = world.data.insert("count", 1usize);
    let restored = world.clone();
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
fn reconcile_keeps_inputs_and_edits_in_the_new_order() {
    use snow_ui::Element;
    let input = TextInput::default().with_value("before");
    let mut replacement = TextInput::default().with_value("default");
    replacement.id = input.id;
    let button = Button::new("save");
    let mut world = World::new(Board {
        children: vec![
            input.clone().into(),
            button.clone().into(),
            "removed".into(),
        ],
        ..default()
    });
    world.data.insert("count", 42usize);
    input.value.set("draft".into());
    world.set_button_text(Some(button.id), "edited");
    world.reconcile(Board {
        width: Size::Pixels(90.),
        children: vec![button.into(), "added".into(), replacement.into()],
        ..default()
    });
    assert_eq!(world.data.get::<usize>("count").unwrap().get(), 42);
    let Object::Element(Element::Board(board)) = world.root else {
        unreachable!()
    };
    assert!(matches!(board.width, Size::Pixels(90.)));
    assert_eq!(board.children.len(), 3);
    assert!(
        matches!(&board.children[0], Object::Element(Element::Button(b)) if b.text.as_ref()=="edited")
    );
    assert!(
        matches!(&board.children[1], Object::Element(Element::Text(t)) if t.visible_text()=="added")
    );
    assert!(
        matches!(&board.children[2], Object::Element(Element::TextInput(t)) if t.value.get()=="draft")
    );
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn duplicate_sibling_ids_do_not_inherit_edits() {
    use snow_ui::Element;
    let label = Text {
        text: "original".into(),
        ..default()
    };
    let mut world = World::new(Row {
        children: vec![label.clone().into()],
        ..default()
    });
    world.set_text(Some(label.id), "edited");
    world.reconcile(Row {
        children: vec![label.clone().into(), label.into()],
        ..default()
    });
    let Object::Element(Element::Row(row)) = world.root else {
        unreachable!()
    };
    for child in row.children {
        assert!(matches!(child, Object::Element(Element::Text(t)) if t.visible_text()=="original"));
    }
}

fn sized_board() -> Board {
    Board {
        width: Size::Pixels(123.5),
        height: Size::Pixels(64.),
        ..default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn pixel_dimensions_reach_native_renderer() {
    use masonry::{layout::Length, properties::Dimensions};
    let expected = Dimensions::width(Length::px(123.5)).with_height(Length::px(64.));
    let widget = World::new(sized_board()).into_masonry_widget();
    assert_eq!(widget.properties.get::<Dimensions>(), Some(&expected));
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
fn vertical_layout_and_pixel_dimensions_reach_the_dom() {
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    root.set_id("snow-root");
    document.body().unwrap().append_child(&root).unwrap();
    snow_ui::launch(|| {
        World::new(Board {
            children: vec![sized_board().into()],
            ..default()
        })
    });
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

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn mounted_password_form_submits_visible_values_and_resets_live_state() {
    use std::sync::{Arc, Mutex};
    use wasm_bindgen::JsCast;
    use web_sys::{Event, HtmlInputElement};
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document.create_element("div").unwrap();
    root.set_id("snow-root");
    document.body().unwrap().append_child(&root).unwrap();
    let old = TextInput {
        r#type: "password",
        ..default()
    }
    .with_value("old");
    let mut world = World::new(Form {
        children: vec![old.clone().into()],
        ..default()
    });
    old.value.set("edit".into());
    let field = TextInput {
        id: old.id,
        r#type: "password",
        max_len: 4,
        ..default()
    }
    .with_value("init");
    let (tx, rx) = futures::channel::oneshot::channel();
    let tx = Mutex::new(Some(tx));
    world.reconcile(Form {
        children: vec![field.into()],
        submit_handler: Arc::new(move |form: &Form| {
            tx.lock()
                .unwrap()
                .take()
                .unwrap()
                .send(form.values())
                .unwrap();
            async {}
        }),
        ..default()
    });
    snow_ui::launch(|| world);
    let input = root
        .query_selector("input")
        .unwrap()
        .unwrap()
        .dyn_into::<HtmlInputElement>()
        .unwrap();
    assert_eq!(input.type_(), "password");
    assert_eq!(input.max_length(), 4);
    assert!(!input.has_attribute("value"));
    assert_eq!(input.value(), "edit");
    input.set_value("雪😀ab");
    input.dispatch_event(&Event::new("input").unwrap()).unwrap();
    assert_eq!(input.value(), "雪😀a");
    for selector in ["button:first-child", "button:last-child"] {
        root.query_selector(selector)
            .unwrap()
            .unwrap()
            .dispatch_event(&Event::new("click").unwrap())
            .unwrap();
    }
    assert_eq!(rx.await.unwrap()[0].1, "雪😀a");
    assert_eq!(old.value.get(), "init");
    assert_eq!(input.value(), "init");
    snow_ui::launch(World::default);
    root.remove();
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn switch_reordering_preserves_page_identity_across_clones() {
    use snow_ui::Element;
    let mut original = pages();
    original.switch_to(1);
    let mut world = World::new(original.clone());
    let mut next = original.clone();
    next.children.reverse();
    world.reconcile(next);
    let Object::Element(Element::Switch(active)) = &world.root else {
        unreachable!()
    };
    assert_eq!(active.active_index(), 0);
    assert_eq!(original.active_index(), 1);
    original.switch_to(0);
    assert_eq!(active.active_index(), 1);
    let mut removed = active.clone();
    removed.children.pop();
    world.reconcile(removed);
    let Object::Element(Element::Switch(active)) = &world.root else {
        unreachable!()
    };
    assert_eq!(active.active_index(), 0);
    assert_eq!(original.active_index(), 1);
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn initial_switch_selection_handles_insertions_duplicates_and_empty_lists() {
    use snow_ui::Element;
    let mut initial = pages();
    initial.active = 1;
    let mut world = World::new(initial.clone());
    let mut next = initial.clone();
    next.children.insert(0, "new".into());
    world.reconcile(next.clone());
    let selected = |world: &World| {
        let Object::Element(Element::Switch(s)) = &world.root else {
            unreachable!()
        };
        s.active_index()
    };
    assert_eq!(selected(&world), 2);
    let duplicate = next.children.pop().unwrap();
    next.children.insert(0, duplicate.clone());
    next.children.insert(1, duplicate);
    world.reconcile(next.clone());
    assert_eq!(selected(&world), 2);
    next.children.clear();
    world.reconcile(next);
    assert_eq!(selected(&world), 0);
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen_test)]
#[cfg_attr(not(target_arch = "wasm32"), test)]
fn stalled_subscribers_are_bounded_and_do_not_block_other_receivers() {
    use futures::FutureExt;
    struct Tick;
    impl Message for Tick {}
    let bus = snow_ui::EventBus::new();
    let mut slow = bus.subscribe::<Tick>();
    let mut fast = bus.subscribe::<Tick>();
    for _ in 0..10000 {
        bus.send(Tick);
        assert_eq!(fast.recv().now_or_never(), Some(Ok(())));
    }
    assert_eq!(fast.missed(), 0);
    assert_eq!(slow.missed(), 10000 - 256);
    for _ in 0..256 {
        assert_eq!(slow.recv().now_or_never(), Some(Ok(())));
    }
    assert!(slow.recv().now_or_never().is_none());
    bus.send(Tick);
    assert_eq!(slow.recv().now_or_never(), Some(Ok(())));
}

async fn check_callback_pressure() {
    use futures::{
        StreamExt,
        channel::{mpsc, oneshot},
    };
    use std::sync::Arc;
    struct Work(usize);
    impl Message for Work {}
    struct Worker {
        gate: Option<oneshot::Receiver<()>>,
        progress: mpsc::UnboundedSender<usize>,
    }
    impl MessageHandler<Work> for Worker {
        async fn handle(&mut self, work: &Work, _: &mut MessageContext) {
            if let Some(gate) = self.gate.take() {
                gate.await.unwrap();
            }
            self.progress.unbounded_send(work.0).unwrap();
        }
    }
    let app = AppContext::new();
    app.set_callback_limit(2.try_into().unwrap());
    let bus = app.event_bus();
    let (release, gate) = oneshot::channel();
    let (progress, mut events) = mpsc::unbounded();
    bus.register_handler::<_, Work>(Arc::new(HandlerMutex::new(Worker {
        gate: Some(gate),
        progress,
    })));
    for i in 0..10000 {
        bus.send(Work(i));
    }
    assert_eq!(app.rejected_callbacks(), 9998);
    release.send(()).unwrap();
    assert_eq!(events.next().await, Some(0));
    assert_eq!(events.next().await, Some(1));
    bus.send(Work(10000));
    assert_eq!(events.next().await, Some(10000));
    assert_eq!(app.rejected_callbacks(), 9998);
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn overloaded_handlers_keep_fifo_order_and_recover() {
    check_callback_pressure().await;
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn overloaded_handlers_keep_fifo_order_and_recover() {
    snow_ui::runtime::run(async {
        tokio::time::timeout(std::time::Duration::from_secs(3), check_callback_pressure())
            .await
            .unwrap();
    });
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test]
async fn detached_form_buttons_cannot_submit_or_reset_after_branch_exit() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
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
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let input = TextInput::default().with_value("original");
    let form = Form {
        children: vec![input.clone().into()],
        submit_handler: Arc::new(move |_: &Form| {
            calls.fetch_add(1, Ordering::Relaxed);
            async {}
        }),
        ..default()
    };
    let mut switch = Switch {
        children: vec![form.into(), "other".into()],
        ..default()
    };
    snow_ui::launch(|| World::new(switch.clone()));
    let button = |selector| root.query_selector(selector).unwrap().unwrap();
    let submit = button("button:first-child");
    let reset = button("button:last-child");
    let click = |node: &web_sys::Element| {
        node.dispatch_event(&web_sys::Event::new("click").unwrap())
            .unwrap()
    };
    switch.switch_to(1);
    flush().await;
    assert!(root.query_selector("form").unwrap().is_none());
    input.value.set("edited".into());
    click(&submit);
    click(&reset);
    flush().await;
    assert_eq!(count.load(Ordering::Relaxed), 0);
    assert_eq!(input.value.get(), "edited");
    switch.switch_to(0);
    flush().await;
    click(&button("button:first-child"));
    click(&button("button:last-child"));
    flush().await;
    assert_eq!(count.load(Ordering::Relaxed), 1);
    assert_eq!(input.value.get(), "original");
    snow_ui::launch(World::default);
    root.remove();
}
