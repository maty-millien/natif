use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::{self, Visit};
use syn::{ImplItem, ImplItemFn, Item, ItemFn, Macro};

use crate::Result;
use crate::watch::Files;

pub fn prepare(cargo: &mut Command, target: &str) {
    let linked = format!("target.{target}.rustflags=[\"-Cprefer-dynamic\"]");
    cargo
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
        .args(["--lib", "--crate-type", "cdylib", "--target", target])
        .args(["--features", "natif/live", "--config", &linked]);
}

#[derive(Default)]
pub struct Swaps {
    number: usize,
    engine: Option<SystemTime>,
}

impl Swaps {
    pub fn restart(&mut self, engine: &Path) {
        self.number = 0;
        self.engine = modified(engine);
    }

    pub fn next(&mut self, engine: &Path) -> Result<usize> {
        if self.engine != modified(engine) {
            return Err("natif itself changed".into());
        }
        self.number += 1;
        Ok(self.number)
    }
}

fn modified(file: &Path) -> Option<SystemTime> {
    fs::metadata(file).ok()?.modified().ok()
}

pub fn order(number: usize, same_types: bool) -> String {
    let types = if same_types { "same" } else { "changed" };
    format!("{number} {types}\n")
}

pub fn check(answer: &str, number: usize) -> Result {
    match answer.trim().split_once(' ') {
        Some((known, "done")) if known == number.to_string() => Ok(()),
        Some((known, problem)) if known == number.to_string() => Err(problem.into()),
        _ => Err("it did not answer".into()),
    }
}

type Sources = BTreeMap<PathBuf, String>;

pub struct Running {
    files: Files,
    sources: Sources,
}

impl Running {
    pub fn new(files: Files, before: Sources) -> Self {
        let sources = match sources(&files) == before {
            true => before,
            false => Sources::new(),
        };
        Self { files, sources }
    }

    pub fn needs_restart(&self, files: &Files) -> Option<String> {
        let changed = self.files.iter().chain(files);
        let mut changed = changed.filter(|(file, time)| {
            self.files.get(*file).zip(files.get(*file)) != Some((time, time))
        });
        let (file, _) = changed.find(|(file, _)| !is_code(file))?;
        Some(file.file_name()?.to_string_lossy().into_owned())
    }

    pub fn has_same_types(&self, files: &Files, before: &Sources) -> bool {
        let names = self.sources.keys().chain(before.keys());
        sources(files) == *before
            && names
                .map(|file| (self.sources.get(file), before.get(file)))
                .filter(|(old, new)| old != new)
                .all(|(old, new)| {
                    let types = |code: Option<&String>| definitions(code?);
                    types(old).is_some_and(|old| Some(old) == types(new))
                })
    }
}

fn is_code(file: &Path) -> bool {
    file.extension().is_some_and(|end| end == "rs") && !file.ends_with("build.rs")
}

pub fn sources(files: &Files) -> Sources {
    let code = files.keys().filter(|file| is_code(file));
    code.filter_map(|file| Some((file.clone(), fs::read_to_string(file).ok()?)))
        .collect()
}

#[derive(Default)]
struct Definitions(Vec<String>);

impl Definitions {
    fn add(&mut self, code: &impl ToTokens) {
        self.0.push(code.to_token_stream().to_string());
    }
}

fn definitions(code: &str) -> Option<Vec<String>> {
    let mut definitions = Definitions::default();
    definitions.visit_file(&syn::parse_file(code).ok()?);
    Some(definitions.0)
}

impl<'a> Visit<'a> for Definitions {
    fn visit_item(&mut self, item: &'a Item) {
        match item {
            Item::Fn(_) | Item::Impl(_) => {}
            Item::Mod(module) if module.content.is_some() => {
                module
                    .attrs
                    .iter()
                    .for_each(|attribute| self.add(attribute));
            }
            item => return self.add(item),
        }
        visit::visit_item(self, item);
    }

    fn visit_item_fn(&mut self, function: &'a ItemFn) {
        if function.sig.constness.is_some() {
            self.add(function);
        }
        visit::visit_item_fn(self, function);
    }

    fn visit_impl_item_fn(&mut self, function: &'a ImplItemFn) {
        if function.sig.constness.is_some() {
            self.add(function);
        }
        visit::visit_impl_item_fn(self, function);
    }

    fn visit_impl_item(&mut self, item: &'a ImplItem) {
        if !matches!(item, ImplItem::Fn(_)) {
            self.add(item);
        }
        visit::visit_impl_item(self, item);
    }

    fn visit_macro(&mut self, call: &'a Macro) {
        if defines(call.tokens.clone()) {
            self.add(call);
        }
    }
}

fn defines(code: TokenStream) -> bool {
    code.into_iter().any(|token| match token {
        TokenTree::Group(group) => defines(group.stream()),
        TokenTree::Ident(name) => ["struct", "enum", "union", "type", "trait"]
            .iter()
            .any(|word| name == word),
        _ => false,
    })
}
