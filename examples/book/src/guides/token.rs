use natif::*;

const SERVER: &str = "https://example.com";

fn use_token() {
    let token = secret("token");
    before_request(move |request| {
        if let Some(token) = token.get().filter(|_| request.url.starts_with(SERVER)) {
            let header = ("Authorization".into(), format!("Bearer {token}"));
            request.headers.push(header);
        }
    });
    renew_login(move || async move {
        match fetch(post::<String>(format!("{SERVER}/renew"))).await {
            Ok(new) => {
                token.set(Some(new));
                true
            }
            Err(_) => false,
        }
    });
}
