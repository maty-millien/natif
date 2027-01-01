use natif::*;

#[page("/sign-up")]
fn sign_up() -> impl View {
    let (name, email) = (state(String::new()), state(String::new()));
    let next = focus();
    let form = form();
    screen("Sign up").content((
        field(name)
            .placeholder("Name")
            .capitals(Capitals::Words)
            .return_key(ReturnKey::Next)
            .on_submit(move || next.open())
            .rules(form, [required("Enter your name")]),
        field(email)
            .kind(Input::Email)
            .placeholder("Email")
            .focus(next)
            .rules(
                form,
                [
                    required("Enter your email"),
                    is_email("This email is not valid"),
                ],
            ),
        button("Create", move || {
            form.submit(move || log_info("Ready to send"))
        }),
    ))
}
