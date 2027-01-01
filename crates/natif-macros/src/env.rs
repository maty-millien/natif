use std::path::PathBuf;
use std::{env, fs};

use proc_macro2::TokenStream;
use quote::quote;
use syn::{Error, LitStr, Result};

pub fn value(name: &LitStr) -> Result<TokenStream> {
    let folder = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let variant = env::var("NATIF_VARIANT").map(|variant| format!(".env.{variant}"));
    let names: Vec<String> = [".env".into()].into_iter().chain(variant).collect();
    let (mut value, mut files) = (None, vec![]);
    for file in &names {
        let path = folder.join(file);
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, written) = line.split_once('=').ok_or_else(|| {
                let place = format!("{file}, line {}", index + 1);
                Error::new(name.span(), format!("{place} is not written NAME=value"))
            })?;
            if key.trim() == name.value() {
                value = Some(unquoted(written.trim()).to_string());
            }
        }
        files.push(path.to_string_lossy().into_owned());
    }
    let value = value.map_or_else(
        || {
            let (name, files) = (name.value(), names.join(" or "));
            let message = format!("{name} is missing: add {name}=... to {files}");
            quote! {
                #[cfg(any(target_os = "ios", target_os = "android", target_arch = "wasm32"))]
                ::core::compile_error!(#message);
                ::core::panic!(#message)
            }
        },
        |value| quote!(#value),
    );
    Ok(quote! {{
        const _: ::core::option::Option<&str> = ::core::option_env!("NATIF_ENV");
        #(const _: &[u8] = ::core::include_bytes!(#files);)*
        #value
    }})
}

fn unquoted(text: &str) -> &str {
    let inside = |quote| text.strip_prefix(quote)?.strip_suffix(quote);
    inside('"').or_else(|| inside('\'')).unwrap_or(text)
}
