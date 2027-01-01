use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{env, fs};

use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD};
use serde_json::{Value, json};

use crate::app::App;
use crate::package::text;
use crate::{Platform, Result, agrees, build, run, stop_if_any};

const APPLE: [(&str, &str); 3] = [
    (
        "NATIF_APPLE_KEY",
        "the path of the .p8 file of App Store Connect",
    ),
    ("NATIF_APPLE_KEY_ID", "the ID of this key"),
    ("NATIF_APPLE_ISSUER", "the issuer ID, shown above the keys"),
];
const ACCOUNT: (&str, &str) = (
    "NATIF_ANDROID_SERVICE_ACCOUNT",
    "the path of the .json file of the Google service account",
);
const GOOGLE: &str = "https://androidpublisher.googleapis.com";

pub fn send(app: &App, platform: Platform, track: &str, is_agreed: bool) -> Result {
    stop_if_any(problems(app, platform, track))?;
    let file = build(app, platform, true, false)?;
    let command = app.publish_web.as_deref().unwrap_or_default();
    let target = match platform {
        Platform::Ios => "App Store Connect, for TestFlight and the App Store".into(),
        Platform::Android => format!("Google Play, track {track}"),
        Platform::Web => format!("the command: {command}"),
    };
    println!("App:  {} ({})", app.name, app.id);
    println!("      version {}, build {}", app.version, app.build);
    println!("File: {}", file.display());
    println!("To:   {target}");
    if !is_agreed && !agrees("Send it?") {
        return Err("Nothing was sent".into());
    }
    match platform {
        Platform::Ios => apple(&file)?,
        Platform::Android => google(app, &file, track)?,
        Platform::Web => run(Command::new("sh")
            .current_dir(&app.folder)
            .env("NATIF_SITE", &file)
            .args(["-c", command]))?,
    }
    println!("Sent");
    Ok(())
}

fn problems(app: &App, platform: Platform, track: &str) -> Vec<String> {
    let variables = match platform {
        Platform::Ios => &APPLE[..],
        Platform::Android => &[ACCOUNT],
        Platform::Web if app.publish_web.is_none() => {
            return vec![
                "the command that sends the site: set publish_web in [package.metadata.natif]"
                    .into(),
            ];
        }
        Platform::Web => &[],
    };
    let missing = variables
        .iter()
        .filter(|(name, _)| env::var(name).unwrap_or_default().is_empty());
    let mut problems: Vec<_> = missing
        .map(|(name, meaning)| format!("{meaning}: set {name}"))
        .collect();
    let is_valid = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    if !track.chars().all(is_valid) {
        problems.push(format!("a valid track: {track} is not one"));
    }
    problems
}

fn apple(file: &Path) -> Result {
    let [key, id, issuer] = APPLE.map(|(name, _)| env::var(name).unwrap_or_default());
    for (action, message) in [
        ("--validate-app", "Apple checks the app"),
        ("--upload-package", "Sending, this can take a few minutes"),
    ] {
        println!("{message}");
        let output = Command::new("xcrun")
            .args(["altool", action])
            .arg(file)
            .args(["--api-key", &id, "--api-issuer", &issuer])
            .args(["--p8-file-path", &key])
            .output()?;
        let secrets = [&key, &id, &issuer];
        for text in [&output.stdout, &output.stderr] {
            let text = String::from_utf8_lossy(text).into_owned();
            let text = secrets
                .iter()
                .fold(text, |text, secret| text.replace(*secret, "***"));
            print!("{text}");
        }
        if !output.status.success() {
            return Err(format!("Apple refused the app, see the message above ({action})").into());
        }
    }
    Ok(())
}

fn google(app: &App, file: &Path, track: &str) -> Result {
    let account = fs::read_to_string(env::var(ACCOUNT.0)?)
        .map_err(|error| format!("could not read {}: {error}", ACCOUNT.0))?;
    let account: Value = serde_json::from_str(&account)
        .map_err(|_| format!("the file of {} is not a service account", ACCOUNT.0))?;
    let token = token(app, &account)?;
    let edits = format!("androidpublisher/v3/applications/{}/edits", app.id);
    let call = |method: &str, path: &str, body: Value| {
        request(&[
            ("request", method),
            ("url", &format!("{GOOGLE}/{path}")),
            ("header", &format!("Authorization: Bearer {token}")),
            ("header", "Content-Type: application/json"),
            ("data-raw", &body.to_string()),
        ])
    };
    let edit = text(&call("POST", &edits, json!({}))?["id"]);
    println!("Sending, this can take a few minutes");
    let sent = request(&[
        ("request", "POST"),
        (
            "url",
            &format!("{GOOGLE}/upload/{edits}/{edit}/bundles?uploadType=media"),
        ),
        ("header", &format!("Authorization: Bearer {token}")),
        ("header", "Content-Type: application/octet-stream"),
        ("upload-file", &file.to_string_lossy()),
    ])?;
    let release = json!({
        "track": track,
        "releases": [{
            "versionCodes": [sent["versionCode"].to_string()],
            "status": "completed",
        }],
    });
    call("PUT", &format!("{edits}/{edit}/tracks/{track}"), release)?;
    call("POST", &format!("{edits}/{edit}:commit"), json!({}))?;
    Ok(())
}

fn token(app: &App, account: &Value) -> Result<String> {
    let address = text(&account["token_uri"]);
    let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let claims = json!({
        "iss": account["client_email"],
        "scope": "https://www.googleapis.com/auth/androidpublisher",
        "aud": address,
        "iat": now,
        "exp": now + 3600,
    });
    let encode = |bytes: &[u8]| BASE64_URL_SAFE_NO_PAD.encode(bytes);
    let header = json!({ "alg": "RS256", "typ": "JWT" });
    let parts = [header, claims].map(|part| encode(part.to_string().as_bytes()));
    let unsigned = parts.join(".");
    let file = app.dist().join("google-request.txt");
    fs::write(&file, &unsigned)?;
    let mut openssl = Command::new("openssl");
    openssl.args(["dgst", "-sha256", "-sign", "/dev/stdin"]);
    let (signature, is_signed) = feed(openssl.arg(&file), &text(&account["private_key"]))?;
    if !is_signed {
        return Err(format!("the key in the file of {} could not be used", ACCOUNT.0).into());
    }
    let assertion = format!("{unsigned}.{}", encode(&signature));
    let answer = request(&[
        ("url", &address),
        (
            "data",
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer",
        ),
        ("data", &format!("assertion={assertion}")),
    ])?;
    Ok(text(&answer["access_token"]))
}

fn request(options: &[(&str, &str)]) -> Result<Value> {
    let options = options.iter().map(|(name, value)| {
        let value = value.replace('\\', "\\\\").replace('"', "\\\"");
        format!("{name} = \"{value}\"\n")
    });
    let mut curl = Command::new("curl");
    curl.args([
        "--silent",
        "--show-error",
        "--fail-with-body",
        "--config",
        "-",
    ]);
    let (answer, is_accepted) = feed(&mut curl, &options.collect::<String>())?;
    let answer: Value = serde_json::from_slice(&answer).unwrap_or_default();
    if is_accepted {
        return Ok(answer);
    }
    let messages = [&answer["error"]["message"], &answer["error_description"]];
    let message = messages.into_iter().find_map(Value::as_str);
    Err(format!(
        "Google refused the request: {}",
        message.unwrap_or("no reason was given")
    )
    .into())
}

fn feed(command: &mut Command, input: &str) -> Result<(Vec<u8>, bool)> {
    let mut process = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| {
            format!(
                "could not start {}: {error}",
                command.get_program().display()
            )
        })?;
    if let Some(mut stdin) = process.stdin.take() {
        stdin.write_all(input.as_bytes())?;
    }
    let output = process.wait_with_output()?;
    Ok((output.stdout, output.status.success()))
}
