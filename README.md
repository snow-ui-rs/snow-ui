# Snow UI: Pure Rust UI Framework

[![Crates.io](https://img.shields.io/crates/v/snow-ui.svg)](https://crates.io/crates/snow-ui)
[![Documentation](https://docs.rs/snow-ui/badge.svg)](https://docs.rs/snow-ui)
[![License](https://img.shields.io/github/license/snow-ui-rs/snow-ui.svg)](https://github.com/snow-ui-rs/snow-ui/blob/main/LICENSE)
[![Crates.io downloads](https://img.shields.io/crates/d/snow-ui.svg)](https://crates.io/crates/snow-ui)
[![Repository size](https://img.shields.io/github/repo-size/snow-ui-rs/snow-ui.svg)](https://github.com/snow-ui-rs/snow-ui)
[![Source lines](https://img.shields.io/endpoint?url=https://raw.githubusercontent.com/snow-ui-rs/snow-ui/main/.github/badges/rust-lines.json&cacheSeconds=86400)](https://github.com/snow-ui-rs/snow-ui/search?l=Rust)
[![Tests passing](https://github.com/snow-ui-rs/snow-ui/actions/workflows/tests.yml/badge.svg?branch=main)](https://github.com/snow-ui-rs/snow-ui/actions/workflows/tests.yml)
<!--
[![Docs passing](https://github.com/snow-ui-rs/snow-ui/actions/workflows/docs.yml/badge.svg?branch=main)](https://github.com/snow-ui-rs/snow-ui/actions/workflows/docs.yml)
-->

**Current status:** It works, initially, on desktop and web.

<div align="center">
    <img width="354" height="794" alt="screenshot" src="https://github.com/user-attachments/assets/3d4cb671-7529-4ec6-9405-fdd7475c2963" />
</div>



https://github.com/user-attachments/assets/0fdb5bc8-b2de-40e8-bf66-45d266b9a9ee



## Philosophy

The UI is a projection of a virtual world onto the screen.

## Pure Rust

Snow UI's UI DSL is written in pure Rust, using Rust syntax and macros rather than a separate markup language. This keeps it IDE-friendly, with Rust tooling support for features such as autocompletion, navigation, and diagnostics.

## Target platforms

Windows, macOS, Linux, Android, iOS, Web

## Web implementation

On Web, Snow UI currently renders to the browser's DOM rather than drawing its own UI. The `wasm32` renderer creates standard HTML elements and updates them as state changes. This is intentional: expected user interactions such as text input and editing, text selection, scrolling, and accessibility rely on the browser's DOM semantics and native controls. Recreating them in a custom drawing backend would mean rebuilding behavior users already expect from the browser. Desktop and mobile native targets continue to use Masonry.

## Application contexts

Use `AppContext::new()` to isolate event subscriptions, click handlers and
window refreshes. Cloning a context shares the same application. The free
functions use a shared default context outside an explicit scope.

```rust
use snow_ui::prelude::*;

let app = AppContext::new();
let button = Button::new("Save");
app.launch(move || {
    register_click_handler(button.id, || println!("Saved"));
    World { root: button.into(), ..World::default() }
});
```

Framework callbacks and timers inherit the context. For your own threads,
use `app.enter(|| ...)` around synchronous work such as switching branches.
For tasks on another executor, use `app.scope(future).await`. A handle from
`app.event_bus()` stays bound to its original application across threads
without keeping it alive. Keep an `AppContext` clone while the application
is in use. After the last owner drops, sends and registrations are ignored.
New subscriptions immediately return a closed receiver.
Use `.clone()` when sharing an `EventBusHandle` because it no longer implements
`Copy`.

The desktop launcher still opens one window per event loop. The Web launcher
mounts one document root and replaces it on the next launch.

## Building an application

`World` owns a single `Object` tree and shared application data. Use
`Board` for a vertical group and `Row` for a horizontal group. Set the
width and height of a board with `Size::Pixels` for fixed logical sizes.

```rust
use snow_ui::prelude::*;

snow_ui::launch(|| {
    let save = Button::new("Save");
    let id = save.id;
    register_click_handler(id, || println!("Saved"));
    let mut world = World::new(Board {
        children: vec!["Document".into(), save.into()],
        ..Default::default()
    });
    world.set_button_text(Some(id), "Save document");
    world
});
```

Use `snow_ui::launch(builder)` for the default application or
`app_context.launch(builder)` for an isolated one. The separate model
backend, adapter, numeric model IDs and launch aliases have been removed.
Native callers can build a snapshot with `world.into_masonry_widget()`.

## Widget identity and rendering

- Construct a new widget for an independent control. Cloning a widget preserves its
  `WidgetId`. A cloned `Switch` shares its selection, and a cloned `TextInput`
  shares its value. Use `..Switch::default()` in struct literals, set `active`
  for the initial branch, then use `switch_to` and `active_index` at runtime.
- On desktop and Web, `State::set`, `State::update` and `Switch::switch_to`
  schedule a refresh for affected bindings and branches. Writes to a state
  with no subscribers skip scheduling. Multiple pending writes share a refresh. A raw
  `borrow_mut()` guard does not schedule one. Each label and input tracks the states
  it reads. A write reevaluates dependent bindings and only changed values
  reach the platform. Conditional bindings update their subscriptions on
  each evaluation. Bindings without state reads run on every refresh. Clock ticks check only mounted clocks.
- Switching branches releases the outgoing platform widgets and DOM listeners.
  The world retains the branch models, including input values and nested switch
  selections. Returning to a branch creates fresh platform widgets. Focus and
  selection inside that branch are transient. Unaffected controls stay mounted.
  Form reset restores the initial values of visible fields only.
- Handlers and timers created in the `launch` builder live until the native
  window closes or a new Web launch replaces the world. Hiding a branch does
  not stop its application-level handlers. Use `IntervalTimer::stop` to stop
  a timer earlier.
- Use `world.set_text(Some(id), value)` or `world.set_button_text(Some(id), value)`
  to edit the tree before mounting. Pass `None` to update every control of
  that type, including inactive branches. For live labels use `Text::from_state`.
- `world.reconcile(next_root)` retains application data and matches siblings
  by unique `WidgetId`. Reuse existing IDs to retain input values, switch
  selection and edited captions. Duplicate IDs use incoming values.
  Reordering pages preserves the selected page by its unique ID, including
  across clones with different orders. A removed or ambiguous page falls
  back to its previous position, clamped to the new list. Empty switches
  report index zero.

## Form actions and input limits

Submit and reset buttons bind to the mounted form. Converting a form to an
object does not register global callbacks. To act on a form from code, call
`form.submit()` or `form.reset_values()` on the current instance. Submission
captures the current field values and branch selection before asynchronous
work begins.

`TextInput.input_type` defaults to `InputType::Text`. The other variants are
`Password`, `Email`, `Number`, `Search`, and `Url`. Web uses the corresponding
HTML input type. Desktop edits all non-password fields as plain text.
Validate values in your submit handler for consistent behavior across platforms.

Use `input_type: InputType::Password` to mask a field. The desktop editor draws dots,
accepts keyboard input, paste and committed IME text, and disables copying
and cutting. Its accessibility value and the field's debug representation
hide the password. `Form::values()` and `Form::to_json()` include the actual
input for submission. Keep these results out of logs.

`max_len` limits user edits in UTF-16 code units on both platforms. Zero
means unlimited. Programmatic writes to `State` bypass the input limit.

## Text ownership and async callbacks

`Text.text` and `Button.text` use `Arc<str>`. Clones share the current label
until a setter replaces it. The last owner releases the allocation.
The `obj!` and `list!` macros convert string literals and owned strings
automatically. In a plain Rust struct literal, use `text: "Save".into()`.

For manual message registration, wrap the handler in
`Arc::new(HandlerMutex::new(handler))` and access it with `.lock().await`.
The element macros do this automatically. Messages for one instance run
serially, so avoid waiting for a reply from the same instance. Other
instances can run while a handler awaits a future.

Native `#[element]` button clicks and form submissions run on a shared
background runtime. Web callbacks use the browser executor. Dispatch
returns before completion. Clicks on one button are serialized. Keep
callbacks asynchronous so other tasks can make progress. Form submissions
capture input values and branch selection at click time. Form reset and
callbacks registered directly with `register_click_handler` run synchronously.

## Callback capacity

Generated button clicks, form submissions and message handlers share a
bounded executor on each platform. Up to 32 callbacks run concurrently and
256 more can wait. Each application permits eight outstanding callbacks per
button, form or handler instance by default. This includes tasks waiting for
the same handler lock. Set the per-source limit to one to skip repeats while
a callback is busy.

```rust
use snow_ui::AppContext;
use std::num::NonZeroUsize;

let app = AppContext::new();
app.set_callback_limit(NonZeroUsize::MIN);
```

When a limit is reached, dispatch drops the newest callback without waiting.
Existing work continues. Check `app.rejected_callbacks()` for the cumulative
count. A message may reach some handlers while others are at capacity.
Each subscription independently buffers 256 notifications. A full receiver
drops new notifications and counts them in `receiver.missed()`. Avoid relying
on these notifications for guaranteed delivery. Long-running callbacks
should yield and avoid waiting for work queued behind them.

## Example: A lovely girl

A minimal example demonstrating a virtual world and a typical element with attributes and actions.

```rust
use snow_ui::prelude::*;

#[element]
struct LovelyGirl {
    girl: Girl,
}

impl LovelyGirl {
    pub fn obj() -> Object {
        obj!(LovelyGirl {
            girl: Girl {
                hair_color: HairColor::Black,
                skin_color: SkinColor::Yellow,
                body_type: BodyType::Slim,
                appearance: Appearance::Beautiful,
                every_morning: actions![GirlActions::SayHi, GirlActions::PrepareBreakfast,],
            },
        })
    }
}

pub fn world() -> World {
    World {
        root: LovelyGirl::obj(),
        ..default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    snow_ui::launch(world);
}
```

---

## Example: Text Clock

A simple example showing object tree and built-in `TextClock` element.

```rust
use snow_ui::prelude::*;

pub fn world() -> World {
    World {
        root: obj!(Board {
            width: VIEWPORT_WIDTH,
            height: VIEWPORT_HEIGHT,
            h_align: HAlign::Center,
            v_align: VAlign::Middle,
            children: list![Card {
                children: list![
                    Row {
                        children: list![Text {
                            text: "Clock Example ⏰",
                        },],
                    },
                    Row {
                        children: list![TextClock { format: "%H:%M:%S" },],
                    },
                ],
            },],
        }),
        ..default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    snow_ui::launch(world);
}
```

---

## Example: Timer (custom implementation)

A simple timer example that implements its own ticker.

The `State` and `IntervalTimer` fields drive behavior but are not rendered;
the visible `Text` field reads the current state when the element is rendered.

```rust
use snow_ui::prelude::*;

#[message]
#[derive(Default)]
struct SimpleTextTimerTickEvent {}

#[element]
struct SimpleTextTimer {
    seconds: State<u128>,
    timer: IntervalTimer<SimpleTextTimerTickEvent>,
    text: Text,
}

register_handler!(
    impl MessageHandler<SimpleTextTimerTickEvent> for SimpleTextTimer {
        async fn handle(&mut self, _: &SimpleTextTimerTickEvent, _: &mut MessageContext) {
            self.seconds.update(|s| *s += 1);
        }
    }
);

impl SimpleTextTimer {
    pub fn obj() -> Object {
        let seconds = State::new(0);
        obj!(SimpleTextTimer {
            seconds: seconds.clone(),
            timer: IntervalTimer::from_interval(Duration::from_secs(1)),
            text: Text::from_state(&seconds),
        })
    }
}

pub fn world() -> World {
    World {
        root: obj!(Board {
            children: list![Card {
                children: list![
                    Row {
                        children: list![Text {
                            text: "Timer Example ⏱️",
                        },],
                    },
                    Row {
                        children: list![SimpleTextTimer::obj()],
                    },
                ],
            },],
        }),
        ..default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    snow_ui::launch(world);
}
```

---

## Example: Button Click (event)

A minimal example demonstrating message transfer between components.

Only visible element fields are rendered. The `count` state is kept for the
message handler, while `text` displays its current value.

```rust
use snow_ui::prelude::*;

#[message]
struct IncreaseButtonClicked {}

#[element]
struct IncreaseButton {
    button: Button,
}

impl ClickHandler for IncreaseButton {
    async fn on_click(&mut self) {
        event_bus().send(IncreaseButtonClicked {});
    }
}

impl IncreaseButton {
    pub fn obj() -> Object {
        obj!(IncreaseButton {
            button: Button {
                text: "Increase Count",
            },
        })
    }
}

#[element]
struct SimpleText {
    count: State<u128>,
    text: Text,
}

register_handler!(
    impl MessageHandler<IncreaseButtonClicked> for SimpleText {
        async fn handle(&mut self, _: &IncreaseButtonClicked, _: &mut MessageContext) {
            self.count.update(|c| *c += 1);
        }
    }
);

impl SimpleText {
    pub fn obj() -> Object {
        let count = State::new(0);
        obj!(SimpleText {
            count: count.clone(),
            text: Text::from_state(&count),
        })
    }
}

pub fn world() -> World {
    World {
        root: obj!(Board {
            children: list![Card {
                children: list![
                    Row {
                        children: list![IncreaseButton::obj(),],
                    },
                    Row {
                        children: list![SimpleText::obj(),],
                    },
                ],
            },],
        }),
        ..default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    snow_ui::launch(world);
}
```

---

## Example: Local login form

This local demo switches pages when both fields are filled. It does not authenticate users or transmit credentials.

```rust
use snow_ui::prelude::*;

#[message]
struct LoginSuccess {}

#[element]
struct LoginBoard {
    board: Board,
}

async fn login(form: &Form) -> anyhow::Result<()> {
    let values = form.values();
    for name in ["username", "password"] {
        anyhow::ensure!(values.iter().any(|(key, value)| key == name && !value.is_empty()), "Missing {name}");
    }
    event_bus().send(LoginSuccess {});
    Ok(())
}

impl LoginBoard {
    pub fn obj() -> Object {
        obj!(LoginBoard {
            board: Board {
                children: list![Form {
                    submit_handler: login,
                    submit_button: Button { text: "Login" },
                    reset_button: Button { text: "Reset" },
                    children: list![
                        Row {
                            children: list![TextInput {
                                label: "User name: ",
                                name: "username",
                                max_len: 20,
                            },],
                        },
                        Row {
                            children: list![TextInput {
                                label: "Password: ",
                                name: "password",
                                input_type: InputType::Password,
                                max_len: 20,
                            },],
                        },
                    ],
                },],
            }
        })
    }
}

#[element]
struct MainBoard {
    board: Board,
}

impl MainBoard {
    pub fn obj() -> Object {
        obj!(MainBoard {
            board: Board {
                children: list![Card {
                    children: list![Text {
                        text: "Welcome to the main board!",
                    },],
                },],
            }
        })
    }
}

#[element]
struct MySwitch {
    switch: Switch,
}

register_handler!(
    impl MessageHandler<LoginSuccess> for MySwitch {
        async fn handle(&mut self, _: &LoginSuccess, _: &mut MessageContext) {
            self.switch.switch_to(1);
        }
    }
);

impl MySwitch {
    pub fn obj() -> Object {
        obj!(MySwitch {
            switch: Switch {
                children: list![LoginBoard::obj(), MainBoard::obj(),],
            }
        })
    }
}

pub fn world() -> World {
    World {
        root: MySwitch::obj(),
        ..default()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    snow_ui::launch(world);
}
```

## Diagnostics

Snow UI emits structured `tracing` events. Applications own the subscriber
and filtering policy. The libraries never install a global subscriber.
Filter on `snow_ui` and `snow_ui_flake`. Debug events cover launches,
cleanup and surface recovery. Trace events include message types, switch
IDs and frame counts. Form diagnostics omit field values, error payloads
and server responses.

For example, an application using `tracing-subscriber` with its
`env-filter` feature can initialize logging once before launch.

```rust
tracing_subscriber::fmt()
    .with_env_filter("warn,snow_ui=debug,snow_ui_flake=debug")
    .init();
```

## CPU benchmarks

Run the Criterion suites on a native host with the usual build dependencies.
These benchmarks do not need a display or GPU.

```sh
cargo bench -p snow-ui --bench updates
cargo bench -p snow-ui --features bench-internals --bench reactive
cargo bench -p snow-ui-flake --bench painting
```

The `reactive` suite uses the production binding tracker and a headless
renderer. It measures one changed label among 10,000, a state shared by
1,000 labels, 1,000 writes before a refresh, an unobserved write plus
an empty refresh, reversal of 10,000 keyed nodes, and four applications
updating concurrently. Each concurrent iteration covers one update and
refresh per application. The `bench-internals` feature exposes the fixture
only for native benchmarks.

At 64 and 1,024 nodes, `updates` measures a targeted button update,
a label broadcast, and selection shared between switch clones.
`painting` measures CPU frame preparation for a full repaint, one isolated
damaged node, and an idle frame. It excludes GPU submission and presentation.
Fixture setup and initial damage draining happen outside the timed loops.

For a local comparison, append `-- --save-baseline before` to each command
before a change, then run it with `-- --baseline before` on the same machine.
CI runs each fixture once for correctness without enforcing timing thresholds.

## Products using Snow UI

<div align="center">
<a href="https://clia.cc" target="_blank">
<img width="120" height="52" alt="image" src="https://github.com/user-attachments/assets/2a90f9b7-dedf-41e6-a6f8-5483ccaea440" />
<br/>
clia.cc
</a>
</div>

## Articles

[Snow UI’s First Release: Write Your UI Once in Rust, Run It on Desktop, Mobile, and Web](https://medium.com/@clia_68451/snow-uis-first-release-write-your-ui-once-in-rust-run-it-on-desktop-mobile-and-web-e9c02d2e685c)

[Snow UI 0.0.1 发布了：用 Rust 写一次 UI，桌面、移动、Web 全跑？](https://mp.weixin.qq.com/s/j_S86xwFvwdox5zjDS1wwA)

[SnowUI首发：Rust界面写一次，六端跑Windows、macOS、Android](https://www.toutiao.com/article/7693131471225192994/)

[Snow UI: un framework de interfaces en Rust que ve la UI como un mundo de objetos](https://programacion.net/articulo/snow-ui-un-framework-de-interfaces-en-rust-que-ve-la-ui-como-un-mundo-de-objetos_4446#google_vignette)

[Rustで真のクロスプラットフォームを実現するか？新着UIフレームワーク「Snow UI」を読み解く](https://note.com/h3adeu/n/n6202be4008ec)

[Achieving True Cross-Platform with Rust? Decoding the New UI Framework 'Snow UI'](https://note.com/h3adeu/n/n6202be4008ec?hl=en)
