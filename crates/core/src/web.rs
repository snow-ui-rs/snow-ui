use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Document, Element, Event, HtmlInputElement};

use crate::elements::Element as UiElement;
use crate::object::{Object, World};

use crate::mount::{Binding, Click, Platform, Region, Render};

#[derive(Default)]
struct Web {
    listeners: Vec<Listener>,
}

impl Platform for Web {
    type Slot = Element;
    type Label = Element;
    type Input = HtmlInputElement;
}

struct Dom;

impl Render<Web> for Dom {
    fn replace(&mut self, slot: &Element, child: Option<&Object>, region: &mut Region<Web>) {
        let document = slot
            .owner_document()
            .expect("mounted switch has a document");
        let next = child.map(|object| render_object(&document, object, region));
        slot.set_text_content(None);
        if let Some(next) = next {
            slot.append_child(&next)
                .expect("failed to mount switch child");
        }
    }

    fn label(&mut self, node: &Element, value: &str) {
        node.set_text_content(Some(value));
    }

    fn input(&mut self, input: &HtmlInputElement, value: &str) {
        if input.value() != value {
            input.set_value(value);
        }
    }
}

// The browser launcher owns a single document root. Queued work only
// holds weak references so replacing that root retires its listeners.
struct Mount {
    app: crate::AppContext,
    _data: crate::Data,
    region: RefCell<Region<Web>>,
    pending: Cell<bool>,
    clock: RefCell<Option<crate::runtime::Interval>>,
}

thread_local! {
    static MOUNT: RefCell<Option<Rc<Mount>>> = const { RefCell::new(None) };
}

pub fn launch_world(world: World) {
    let mut region = Region::default();
    render_world(&world, &mut region);
    let mount = Rc::new(Mount {
        app: crate::AppContext::current(),
        _data: world.data,
        region: RefCell::new(region),
        pending: Cell::new(false),
        clock: RefCell::new(None),
    });
    mount.sync_clock();
    let pending = mount.region.borrow().has_pending();
    drop(MOUNT.replace(Some(mount)));
    if pending {
        request_render_refresh();
    }
}

impl Mount {
    fn sync_clock(self: &Rc<Self>) {
        let mut clock = self.clock.borrow_mut();
        if self.region.borrow().has_clocks() {
            clock.get_or_insert_with(|| {
                let weak = Rc::downgrade(self);
                crate::runtime::interval(std::time::Duration::from_secs(1), move || {
                    if let Some(mount) = weak.upgrade() {
                        mount.region.borrow_mut().tick(&mut Dom);
                    }
                })
            });
        } else {
            *clock = None;
        }
    }
}

pub(crate) fn request_render_refresh() {
    let Some(mount) = MOUNT.with_borrow(Clone::clone) else {
        return;
    };
    if !std::sync::Arc::ptr_eq(&mount.app.0, &crate::AppContext::current().0)
        || mount.pending.replace(true)
    {
        return;
    }
    let weak = Rc::downgrade(&mount);
    crate::runtime::run(async move {
        if let Some(mount) = weak.upgrade() {
            mount.pending.set(false);
            mount.region.borrow_mut().refresh(&mut Dom);
            mount.sync_clock();
        }
    });
}

// Finish the browser callback before a refresh can unmount its listener.
fn click(action: &Click) {
    if let Some(mount) = MOUNT.with_borrow(Clone::clone) {
        mount.app.enter(|| {
            action.dispatch();
            request_render_refresh();
        });
    }
}

struct Listener {
    target: Element,
    event: &'static str,
    callback: Closure<dyn FnMut(Event)>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        if self
            .target
            .remove_event_listener_with_callback(self.event, self.callback.as_ref().unchecked_ref())
            .is_err()
        {
            tracing::warn!(event = self.event, "failed to detach DOM listener");
        }
    }
}

fn listen(
    region: &mut Region<Web>,
    target: &Element,
    event: &'static str,
    callback: Closure<dyn FnMut(Event)>,
) {
    target
        .add_event_listener_with_callback(event, callback.as_ref().unchecked_ref())
        .expect("failed to register Snow UI event handler");
    region.platform.listeners.push(Listener {
        target: target.clone(),
        event,
        callback,
    });
}

fn render_world(world: &World, region: &mut Region<Web>) {
    let document = web_sys::window().unwrap().document().unwrap();
    let root = document
        .get_element_by_id("snow-root")
        .expect("missing snow-root");
    while let Some(child) = root.first_child() {
        root.remove_child(&child)
            .expect("failed to clear snow-root");
    }
    root.append_child(&render_object(&document, &world.root, region))
        .expect("failed to mount Snow UI root");
}

fn render_object(document: &Document, object: &Object, region: &mut Region<Web>) -> Element {
    match object {
        Object::Element(element) => render_element(document, element, region),
    }
}

fn render_girl(document: &Document) -> Element {
    let image = document
        .create_element("img")
        .expect("failed to create Snow UI girl image");
    image
        .set_attribute("src", "/assets/girl.png")
        .expect("failed to set Snow UI girl image source");
    image
        .set_attribute("alt", "Girl")
        .expect("failed to set Snow UI girl image alt text");
    image
        .set_attribute(
            "style",
            "display:block;max-width:100%;height:auto;object-fit:contain;",
        )
        .expect("failed to style Snow UI girl image");
    image
}

fn render_group(
    document: &Document,
    tag: &str,
    children: &[Object],
    horizontal: bool,
    region: &mut Region<Web>,
) -> Element {
    let element = document
        .create_element(tag)
        .expect("failed to create Snow UI container");
    let style = if horizontal {
        "display:flex;flex-direction:row;gap:0.5rem;"
    } else {
        "display:flex;flex-direction:column;gap:0.5rem;"
    };
    element
        .set_attribute("style", style)
        .expect("failed to style Snow UI container");
    for child in children {
        element
            .append_child(&render_object(document, child, region))
            .expect("failed to append Snow UI child");
    }
    element
}

fn render_element(document: &Document, element: &UiElement, region: &mut Region<Web>) -> Element {
    match element {
        UiElement::Board(board) => {
            let node = render_group(document, "div", &board.children, false, region);
            let mut style = node.get_attribute("style").unwrap_or_default();
            for (axis, size) in [("width", board.width), ("height", board.height)] {
                if let crate::Size::Pixels(px) = size
                    && px.is_finite()
                    && px >= 0.0
                {
                    style.push_str(&format!("{axis}:{px}px;"));
                }
            }
            node.set_attribute("style", &style)
                .expect("failed to size board");
            set_widget_id(&node, board.id);
            node
        }
        UiElement::Card(card) => {
            let node = render_group(document, "div", &card.children, false, region);
            set_widget_id(&node, card.id);
            node
        }
        UiElement::Row(row) => {
            let node = render_group(document, "div", &row.children, true, region);
            set_widget_id(&node, row.id);
            node
        }
        UiElement::Text(text) => {
            let element = document.create_element("span").unwrap();
            let value = if text.state.is_some() {
                region.bind_label(element.clone(), text)
            } else {
                text.text.as_ref()
            };
            element.set_text_content(Some(value));
            element
                .set_attribute("data-snow-text", "")
                .expect("failed to tag Snow UI text");
            set_widget_id(&element, text.id);
            element
        }
        UiElement::TextClock(clock) => {
            let value = clock.visible_text();
            let element = element_with_text(document, "span", &value);
            region
                .clocks
                .push(Binding::new(element.clone(), clock.clone(), value));
            element
                .set_attribute("data-snow-clock", "")
                .expect("failed to tag Snow UI clock");
            set_widget_id(&element, clock.id);
            element
        }
        UiElement::Button(button) => {
            let button_element = element_with_text(document, "button", &button.text);
            set_widget_id(&button_element, button.id);
            let widget_id = button.id;
            let callback =
                Closure::<dyn FnMut(Event)>::new(move |_| click(&Click::Button(widget_id)));
            listen(region, &button_element, "click", callback);
            button_element
        }
        UiElement::Form(form) => {
            let form_element = render_group(document, "form", &form.children, false, region);
            set_widget_id(&form_element, form.id);
            let buttons = document
                .create_element("div")
                .expect("failed to create Snow UI form buttons");
            buttons
                .set_attribute(
                    "style",
                    "display:flex;flex-direction:row;gap:0.5rem;margin-top:0.5rem;",
                )
                .expect("failed to style Snow UI form buttons");

            let submit = element_with_text(document, "button", &form.submit_button.text);
            set_widget_id(&submit, form.submit_button.id);
            submit
                .set_attribute("type", "button")
                .expect("failed to set Snow UI submit button type");
            let (submit_action, reset_action) = Click::form(form);
            let submit_callback = Closure::<dyn FnMut(Event)>::new(move |_| {
                click(&submit_action);
            });
            listen(region, &submit, "click", submit_callback);
            buttons
                .append_child(&submit)
                .expect("failed to append Snow UI submit button");

            let reset = element_with_text(document, "button", &form.reset_button.text);
            set_widget_id(&reset, form.reset_button.id);
            reset
                .set_attribute("type", "button")
                .expect("failed to set Snow UI reset button type");
            reset
                .set_attribute("value", &form.reset_button.text)
                .expect("failed to set Snow UI reset button value");
            let reset_callback = Closure::<dyn FnMut(Event)>::new(move |_| {
                click(&reset_action);
            });
            listen(region, &reset, "click", reset_callback);
            buttons
                .append_child(&reset)
                .expect("failed to append Snow UI reset button");
            form_element
                .append_child(&buttons)
                .expect("failed to append Snow UI form buttons");
            form_element
        }
        UiElement::TextInput(input) => {
            let wrapper = document
                .create_element("label")
                .expect("failed to create Snow UI input label");
            set_widget_id(&wrapper, input.id);
            if !input.label.is_empty() {
                wrapper.set_text_content(Some(input.label));
            }
            let input_element = document
                .create_element("input")
                .expect("failed to create Snow UI input");
            input_element
                .set_attribute("name", input.name)
                .expect("failed to set Snow UI input name");
            input_element
                .set_attribute("data-snow-widget-id", &input.id.get().to_string())
                .expect("failed to set Snow UI input identity");
            input_element
                .set_attribute("type", input.r#type)
                .expect("failed to set Snow UI input type");
            if input.max_len > 0 {
                input_element
                    .set_attribute("maxlength", &input.max_len.to_string())
                    .expect("failed to set Snow UI input length");
            }
            if !input.is_password() {
                input_element
                    .set_attribute("value", &input.initial_value)
                    .expect("failed to set Snow UI initial input value");
            }
            let html_input: HtmlInputElement = input_element
                .clone()
                .dyn_into()
                .expect("Snow UI input should be an HtmlInputElement");
            html_input.set_value(region.bind_input(html_input.clone(), &input.value));
            let max_len = input.max_len;
            let input_callback = Closure::<dyn FnMut(Event)>::new(move |_| {
                let Some(mount) = MOUNT.with_borrow(Clone::clone) else {
                    return;
                };
                mount.app.enter(|| {
                    mount.region.borrow_mut().find(&mut |part| {
                        let binding = part
                            .inputs
                            .iter_mut()
                            .find(|binding| binding.handle == html_input)?;
                        if let Some(corrected) = binding.edit(html_input.value(), max_len) {
                            html_input.set_value(corrected);
                        }
                        Some(())
                    });
                });
            });
            listen(region, &input_element, "input", input_callback);
            wrapper
                .append_child(&input_element)
                .expect("failed to append Snow UI input");
            wrapper
        }
        UiElement::Switch(switch_) => {
            let wrapper = document
                .create_element("div")
                .expect("failed to create Snow UI switch");
            set_widget_id(&wrapper, switch_.id);
            region.branch(switch_, wrapper.clone(), |child, nested| {
                Dom.replace(&wrapper, child, nested);
            });
            wrapper
        }
        UiElement::Girl(girl) => {
            let node = render_girl(document);
            set_widget_id(&node, girl.id);
            node
        }
    }
}

fn set_widget_id(element: &Element, id: crate::types::WidgetId) {
    element
        .set_attribute("data-snow-widget-id", &id.get().to_string())
        .expect("failed to set Snow UI widget identity");
}

fn element_with_text(document: &Document, tag: &str, text: &str) -> Element {
    let element = document
        .create_element(tag)
        .expect("failed to create Snow UI element");
    element.set_text_content(Some(text));
    element
}
