//! Local form demo. No credentials are sent or authenticated.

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
        anyhow::ensure!(
            values
                .iter()
                .any(|(key, value)| key == name && !value.is_empty()),
            "Missing {name}"
        );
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
                    h_align: HAlign::Center,
                    children: list![
                        Row {
                            h_align: HAlign::Center,
                            children: list![TextInput {
                                label: "User name: ",
                                name: "username",
                                max_len: 20,
                            },],
                        },
                        Row {
                            h_align: HAlign::Center,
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
                    h_align: HAlign::Center,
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
