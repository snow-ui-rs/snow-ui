use std::sync::{Arc, mpsc};

use snow_ui::prelude::*;

fn sample_form(field: TextInput) -> Form {
    Form {
        children: vec![field.into()],
        ..Form::default()
    }
}

#[test]
fn form_json_contains_current_values_and_escapes_json_strings() {
    let field = TextInput {
        name: "message",
        label: "Message",
        ..TextInput::default()
    }
    .with_value("initial");
    field
        .value
        .set("quote: \" slash: \\ newline:\n雪".to_owned());
    let form = sample_form(field);

    let json = form.to_json().expect("form should serialize");
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid JSON expected");
    assert_eq!(
        parsed["fields"][0]["value"],
        "quote: \" slash: \\ newline:\n雪"
    );
    assert_eq!(parsed["fields"][0]["name"], "message");
    assert_eq!(
        form.values(),
        vec![(
            "message".to_owned(),
            "quote: \" slash: \\ newline:\n雪".to_owned()
        )]
    );
}

#[test]
fn submit_handler_observes_values_updated_after_form_conversion() {
    let (received, result) = mpsc::channel();
    let (release, gate) = futures::channel::oneshot::channel();
    let gate = std::sync::Mutex::new(Some(gate));
    let field = TextInput {
        name: "username",
        ..TextInput::default()
    };
    let form = Form {
        submit_handler: Arc::new(move |form: &Form| {
            let form = form.clone();
            let gate = gate.lock().unwrap().take().unwrap();
            let received = received.clone();
            async move {
                gate.await.unwrap();
                received.send(form.values()).unwrap();
            }
        }),
        children: vec![field.clone().into()],
        ..Form::default()
    };

    let world = World::new(form);
    let Object::Form(form) = world.root else {
        unreachable!()
    };
    field.value.set("snow-user".to_owned());
    let timeout = std::time::Duration::from_secs(3);
    let (returned, signal) = mpsc::channel();
    std::thread::spawn(move || {
        form.submit();
        returned.send(()).unwrap();
    });
    signal
        .recv_timeout(timeout)
        .expect("submission must return before completion");
    field.value.set("later edit".into());
    release.send(()).unwrap();
    assert_eq!(
        result.recv_timeout(timeout).unwrap(),
        vec![("username".to_owned(), "snow-user".to_owned())]
    );
}

#[test]
fn reset_button_restores_initial_values() {
    let field = TextInput {
        name: "password",
        ..TextInput::default()
    }
    .with_value("starter");
    let form = Form {
        children: vec![field.clone().into()],
        ..Form::default()
    };
    let world = World::new(form);
    let Object::Form(form) = world.root else {
        unreachable!()
    };

    field.value.set("edited".to_owned());
    form.reset_values();

    assert_eq!(field.value.get(), "starter");
}

#[test]
fn password_debug_redacts_initial_and_live_values() {
    let field = TextInput {
        input_type: InputType::Password,
        ..Default::default()
    }
    .with_value("initial-secret");
    field.value.set("current-secret".into());
    let debug = format!("{:?}", sample_form(field));
    assert!(!debug.contains("initial-secret"));
    assert!(!debug.contains("current-secret"));
}

#[test]
fn converting_a_form_does_not_register_or_retain_callbacks() {
    let token = Arc::new(());
    let weak = Arc::downgrade(&token);
    let world = World::new(Form {
        submit_handler: Arc::new(move |_: &Form| {
            let _ = &token;
            async {}
        }),
        ..Default::default()
    });
    drop(world);
    assert!(weak.upgrade().is_none());
}

#[test]
fn input_types_use_html_names_in_form_json() {
    assert_eq!(TextInput::default().input_type, InputType::Text);
    for (input_type, expected) in [
        (InputType::Text, "text"),
        (InputType::Password, "password"),
        (InputType::Email, "email"),
        (InputType::Number, "number"),
        (InputType::Search, "search"),
        (InputType::Url, "url"),
    ] {
        let form = sample_form(TextInput {
            input_type,
            ..default()
        });
        let payload: serde_json::Value = serde_json::from_str(&form.to_json().unwrap()).unwrap();
        assert_eq!(payload["fields"][0]["type"], expected);
    }
}
