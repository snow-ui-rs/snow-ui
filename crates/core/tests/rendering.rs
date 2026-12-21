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
    snow_ui::launch(|| {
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
    snow_ui::launch(|| World {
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
