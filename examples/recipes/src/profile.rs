use natif::*;

use crate::api::{self, User, token};

#[page("/profile")]
pub fn profile() -> impl View {
    move || match token().get() {
        Some(_) => account().any(),
        None => login().any(),
    }
}

fn login() -> impl View {
    let username = state(String::new());
    let password = state(String::new());
    let problem = state(String::new());
    let login = send(move || api::login(username.get(), password.get()))
        .then(|session| token().set(Some(session.access_token)))
        .failed(move |error| {
            problem.set(match error {
                Error::Status(400, _) => "Wrong username or password.".into(),
                error => error.to_string(),
            })
        });
    let is_ready =
        move || !login.sending() && !username.get().is_empty() && !password.get().is_empty();
    let start = move || {
        if is_ready() {
            problem.set(String::new());
            login.start();
        }
    };

    screen("Log in").content((
        text("Try it with emilys and emilyspass.").color(Muted),
        field(username).placeholder("Username"),
        field(password)
            .kind(Input::Password)
            .placeholder("Password")
            .on_submit(start),
        move || (!problem.get().is_empty()).then(|| text(problem).color(Danger)),
        button(
            move || {
                if login.sending() {
                    "Logging in"
                } else {
                    "Log in"
                }
            },
            start,
        )
        .enabled(is_ready),
    ))
}

fn account() -> impl View {
    let logout = || {
        confirm("Log out?", "", "Log out", Role::Danger, || {
            delete_offline_copies();
            token().set(None);
        });
    };
    let user = query(api::me()).error(|error, retry| {
        let expired = matches!(error, Error::Status(401, _));
        let message = if expired {
            "Your session has ended.".into()
        } else {
            error.to_string()
        };
        col((
            text(message),
            button(
                if expired { "Log in again" } else { "Try again" },
                move || match expired {
                    true => token().set(None),
                    false => retry.run(),
                },
            ),
        ))
        .gap(4)
    });
    screen("Profile").content((user.show(user_card), button("Log out", logout).danger()))
}

fn user_card(user: User) -> impl View {
    row((
        image(user.image).size(16).rounded_full().bg(Border),
        col((
            text(format!("{} {}", user.first_name, user.last_name))
                .large()
                .semibold(),
            text(user.email).small().color(Muted),
        ))
        .gap(1)
        .grow(),
    ))
    .gap(4)
    .p(4)
    .rounded(Lg)
    .bg(Surface)
}
