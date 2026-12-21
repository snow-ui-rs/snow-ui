use std::sync::mpsc;
use std::time::Duration;

use snow_ui::prelude::*;

static CLICKS: std::sync::OnceLock<mpsc::Sender<WidgetId>> = std::sync::OnceLock::new();
const TIMEOUT: Duration = Duration::from_secs(3);

#[element]
struct FirstButton(Button);

impl ClickHandler for FirstButton {
    async fn on_click(&mut self) {
        CLICKS.get().unwrap().send(self.0.id).unwrap();
    }
}

#[element]
struct SecondButton(Button);

impl ClickHandler for SecondButton {
    async fn on_click(&mut self) {
        CLICKS.get().unwrap().send(self.0.id).unwrap();
    }
}

fn button_id(object: Object) -> WidgetId {
    match object {
        Object::Element(snow_ui::Element::Button(button)) => button.id,
        other => panic!("expected button object, got {other:?}"),
    }
}

#[test]
fn click_dispatch_invokes_only_the_handler_for_the_target_button() {
    let (tx, rx) = mpsc::channel();
    CLICKS.set(tx).unwrap();

    let first_id = button_id(FirstButton(Button::new("First")).into_object());
    let second_id = button_id(SecondButton(Button::new("Second")).into_object());

    assert_ne!(first_id, second_id);

    trigger_click_handler(first_id);
    assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), first_id);
    trigger_click_handler(second_id);
    assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), second_id);
    trigger_click_handler(WidgetId::new());
    assert!(rx.try_recv().is_err());
}

#[test]
fn button_identity_is_unique_and_survives_cloning() {
    let original = Button::new("stable");
    let clone = original.clone();
    let another = Button::new("other");

    assert_eq!(original.id, clone.id);
    assert_ne!(original.id, another.id);
}

#[test]
fn suspended_click_does_not_block_dispatch_or_other_controls() {
    use futures::channel::oneshot;
    use std::sync::{Mutex, OnceLock};

    static GATE: OnceLock<Mutex<Option<oneshot::Receiver<()>>>> = OnceLock::new();
    static EVENTS: OnceLock<mpsc::Sender<&'static str>> = OnceLock::new();

    #[element]
    struct Slow(Button);
    impl ClickHandler for Slow {
        async fn on_click(&mut self) {
            let gate = GATE.get().unwrap().lock().unwrap().take();
            if let Some(gate) = gate {
                let local = std::rc::Rc::new("finished");
                EVENTS.get().unwrap().send("started").unwrap();
                gate.await.unwrap();
                EVENTS.get().unwrap().send(*local).unwrap();
            } else {
                EVENTS.get().unwrap().send("second").unwrap();
            }
        }
    }

    #[element]
    struct Fast(Button);
    impl ClickHandler for Fast {
        async fn on_click(&mut self) {
            EVENTS.get().unwrap().send("fast").unwrap();
        }
    }

    let (release, gate) = oneshot::channel();
    GATE.set(Mutex::new(Some(gate))).unwrap();
    let (tx, rx) = mpsc::channel();
    EVENTS.set(tx).unwrap();
    let slow = button_id(Slow(Button::new("slow")).into_object());
    let fast = button_id(Fast(Button::new("fast")).into_object());
    let (returned, signal) = mpsc::channel();
    std::thread::spawn(move || {
        trigger_click_handler(slow);
        returned.send(()).unwrap();
    });
    assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), "started");
    signal
        .recv_timeout(TIMEOUT)
        .expect("UI must return while callback is suspended");
    trigger_click_handler(slow);
    trigger_click_handler(fast);
    assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), "fast");
    release.send(()).unwrap();
    assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), "finished");
    assert_eq!(rx.recv_timeout(TIMEOUT).unwrap(), "second");
}
