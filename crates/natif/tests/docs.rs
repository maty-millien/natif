mod support;

use std::fs;
use std::path::{Path, PathBuf};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../");

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(Path::new(ROOT).join(path)).unwrap()
}

fn pages(folder: PathBuf) -> Vec<PathBuf> {
    let entries = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path());
    let pages = entries.flat_map(|path| {
        if path.is_dir() {
            pages(path)
        } else {
            vec![path]
        }
    });
    pages
        .filter(|path| path.extension().is_some_and(|kind| kind == "md"))
        .collect()
}

fn documentation() -> Vec<String> {
    let pages = pages(Path::new(ROOT).join("docs/guide"));
    let names = pages
        .iter()
        .map(|page| page.strip_prefix(ROOT).unwrap().to_str().unwrap().into());
    names.collect()
}

fn blocks<'a>(page: &'a str, language: &str) -> Vec<&'a str> {
    let start = format!("```{language}\n");
    page.split(&start)
        .skip(1)
        .map(|block| block.split("```").next().unwrap())
        .collect()
}

#[test]
fn the_examples_work() {
    let (folder, mut cargo) = support::package("docs");
    let mut modules = String::from("#![allow(unused)]\n");
    for path in documentation()
        .into_iter()
        .chain(["docs/README.md", "examples/blank/AGENTS.md"].map(String::from))
    {
        let mut programs = Vec::<String>::new();
        let page = read(&path);
        for block in blocks(&page, "rust") {
            match programs.last_mut() {
                Some(program) if !block.contains("use natif::*;") => *program += block,
                _ => programs.push(block.into()),
            }
        }
        for (index, program) in programs.iter().enumerate() {
            let name = path
                .replace(".md", "")
                .replace(['/', '-'], "_")
                .to_lowercase();
            modules += &format!("mod {name}_{index};\n");
            fs::write(folder.join(format!("src/{name}_{index}.rs")), program).unwrap();
        }
    }
    fs::write(folder.join("src/lib.rs"), modules).unwrap();
    fs::create_dir_all(folder.join("texts")).unwrap();
    let texts = read("docs/guide/languages.md");
    fs::write(folder.join("texts/en.toml"), blocks(&texts, "toml")[0]).unwrap();

    let output = cargo.args(["test", "--lib"]).output().unwrap();
    let [results, errors] =
        [output.stdout, output.stderr].map(|text| String::from_utf8(text).unwrap());
    assert!(output.status.success(), "{results}\n{errors}");
}

#[test]
fn every_page_is_linked() {
    let links = read("docs/README.md") + &read("docs/guide/components.md");
    for page in documentation() {
        let name = page.trim_start_matches("docs/guide/");
        assert!(links.contains(&format!("{name})")), "no link to {page}");
    }
}
