use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};

use read_fonts::tables::os2::SelectionFlags;
use read_fonts::types::NameId;
use read_fonts::{FontRef, TableProvider};
use usvg::tiny_skia_path::PathSegment;
use usvg::{FillRule, Group, LineCap, LineJoin, Node, Options, Resolvers, Tree, WriteOptions};

use crate::{Result, app::App};

pub struct Font {
    pub file: PathBuf,
    pub family: String,
    pub weight: u16,
    pub italic: bool,
}

pub struct Icon {
    pub name: String,
    tree: Tree,
}

#[derive(PartialEq)]
pub struct Picture {
    pub name: String,
    pub density: u8,
    pub is_dark: bool,
}

pub fn images(app: &App) -> Result<Vec<(Picture, PathBuf)>> {
    let mut images: Vec<(Picture, PathBuf)> = vec![];
    for extension in ["png", "jpg", "jpeg", "webp"] {
        for file in app.files("assets/images", extension)? {
            let picture = picture(&file)?;
            if let Some((_, other)) = images.iter().find(|(other, _)| *other == picture) {
                let (other, file) = (other.display(), file.display());
                return Err(format!("{other} and {file} are the same image").into());
            }
            images.push((picture, file));
        }
    }
    let has_light = |name: &str| {
        let mut pictures = images.iter().map(|(picture, _)| picture);
        pictures.any(|picture| picture.name == name && !picture.is_dark)
    };
    match images.iter().find(|(picture, _)| !has_light(&picture.name)) {
        Some((picture, file)) => Err(format!(
            "{} has no light version, named {}",
            file.display(),
            picture.name
        )
        .into()),
        None => Ok(images),
    }
}

pub struct Drawing {
    pub picture: Picture,
    pub width: f32,
    pub height: f32,
    pub svg: String,
}

pub fn drawings(app: &App) -> Result<Vec<Drawing>> {
    let images = images(app)?;
    let mut drawings: Vec<Drawing> = vec![];
    for file in app.files("assets/images", "svg")? {
        let wrong = |problem: &dyn Display| format!("a valid image: {} {problem}", file.display());
        let picture = picture(&file)?;
        if picture.density != 1 {
            return Err(wrong(&"is sharp at any size: remove @2x or @3x from its name").into());
        }
        if let Some((_, other)) = images.iter().find(|(other, _)| other.name == picture.name) {
            let (other, file) = (other.display(), file.display());
            return Err(format!("{other} and {file} are the same image").into());
        }
        let code = fs::read_to_string(&file)?;
        if code.contains("<text") {
            return Err(wrong(&"contains a text. Turn it into shapes").into());
        }
        let tree = Tree::from_str(&code, &Options::default(), &Resolvers::default());
        let tree = tree.map_err(|error| wrong(&error))?;
        let (width, height) = (tree.size().width(), tree.size().height());
        let svg = tree.to_string(&WriteOptions::default());
        let svg = svg.replacen("<svg", &format!("<svg viewBox=\"0 0 {width} {height}\""), 1);
        drawings.push(Drawing {
            picture,
            width,
            height,
            svg,
        });
    }
    let has_light = |name: &str| {
        let mut pictures = drawings.iter().map(|drawing| &drawing.picture);
        pictures.any(|picture| picture.name == name && !picture.is_dark)
    };
    let mut names = drawings.iter().map(|drawing| &drawing.picture.name);
    match names.find(|name| !has_light(name)) {
        Some(name) => Err(format!("{name}-dark.svg has no light version, named {name}.svg").into()),
        None => Ok(drawings),
    }
}

fn picture(file: &Path) -> Result<Picture> {
    let stem = file.file_stem().unwrap_or_default().to_string_lossy();
    let (name, density) = match stem.rsplit_once('@') {
        Some((name, "2x")) => (name, 2),
        Some((name, "3x")) => (name, 3),
        _ => (&*stem, 1),
    };
    if !is_simple(name) {
        return Err(format!("a valid image: {} {SIMPLE}", file.display()).into());
    }
    let light = name.strip_suffix("-dark");
    Ok(Picture {
        name: light.unwrap_or(name).into(),
        density,
        is_dark: light.is_some(),
    })
}

const SIMPLE: &str = "needs a name with only letters, digits and hyphens";

fn is_simple(name: &str) -> bool {
    name.chars()
        .all(|letter| letter.is_ascii_alphanumeric() || "-_".contains(letter))
}

pub fn fonts(app: &App) -> Result<Vec<Font>> {
    let mut files = app.files("assets/fonts", "ttf")?;
    files.extend(app.files("assets/fonts", "otf")?);
    files.into_iter().map(font).collect()
}

fn font(file: PathBuf) -> Result<Font> {
    let data = fs::read(&file)?;
    let wrong = |problem: &dyn Display| format!("a valid font: {} {problem}", file.display());
    let face = FontRef::from_index(&data, 0).map_err(|error| wrong(&error))?;
    let names = face.name().map_err(|error| wrong(&error))?;
    let name = |id| {
        names
            .name_record()
            .iter()
            .filter(|record| record.name_id() == id && record.is_unicode())
            .find_map(|record| Some(record.string(names.string_data()).ok()?.to_string()))
    };
    let family = name(NameId::TYPOGRAPHIC_FAMILY_NAME)
        .or_else(|| name(NameId::FAMILY_NAME))
        .ok_or_else(|| wrong(&"has no family name"))?;
    let os2 = face.os2().ok();
    let weight = os2.as_ref().map_or(400, |os2| os2.us_weight_class());
    let italic = os2.is_some_and(|os2| os2.fs_selection().contains(SelectionFlags::ITALIC))
        || face
            .post()
            .is_ok_and(|post| post.italic_angle().to_f64() != 0.0);
    Ok(Font {
        family,
        weight,
        italic,
        file,
    })
}

pub fn icons(app: &App) -> Result<Vec<Icon>> {
    let files = app.files("assets/icons", "svg")?;
    files.into_iter().map(icon).collect()
}

fn icon(file: PathBuf) -> Result<Icon> {
    let wrong = |problem: &dyn Display| format!("a valid icon: {} {problem}", file.display());
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    if !is_simple(&name) {
        return Err(wrong(&SIMPLE).into());
    }
    let tree = Tree::from_data(
        &fs::read(&file)?,
        &Options::default(),
        &Resolvers::default(),
    )
    .map_err(|error| wrong(&error))?;
    if tree.size().width() != tree.size().height() {
        return Err(wrong(&"is not square").into());
    }
    if !has_path(tree.root()) {
        return Err(wrong(&"has no shape. Texts and photos are not supported").into());
    }
    Ok(Icon {
        name: name.into(),
        tree,
    })
}

fn has_path(group: &Group) -> bool {
    group.children().iter().any(|node| match node {
        Node::Group(group) => has_path(group),
        node => matches!(node, Node::Path(_)),
    })
}

impl Icon {
    pub fn svg(&self) -> String {
        self.tree.to_string(&WriteOptions::default())
    }

    pub fn android(&self) -> String {
        let mut paths = String::new();
        write_paths(self.tree.root(), &mut paths);
        let size = self.tree.size().width();
        format!(
            r#"<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="24dp" android:height="24dp" android:viewportWidth="{size}" android:viewportHeight="{size}">
{paths}</vector>
"#
        )
    }
}

fn write_paths(group: &Group, output: &mut String) {
    for node in group.children() {
        let path = match node {
            Node::Group(group) => {
                write_paths(group, output);
                continue;
            }
            Node::Path(path) => path,
            _ => continue,
        };
        let transform = path.abs_transform();
        let Some(data) = path.data().clone().transform(transform) else {
            continue;
        };
        *output += "    <path android:pathData=\"";
        for segment in data.segments() {
            *output += &match segment {
                PathSegment::MoveTo(a) => format!("M{},{}", a.x, a.y),
                PathSegment::LineTo(a) => format!("L{},{}", a.x, a.y),
                PathSegment::QuadTo(a, b) => format!("Q{},{} {},{}", a.x, a.y, b.x, b.y),
                PathSegment::CubicTo(a, b, c) => {
                    format!("C{},{} {},{} {},{}", a.x, a.y, b.x, b.y, c.x, c.y)
                }
                PathSegment::Close => "Z".into(),
            };
        }
        *output += "\"";
        if let Some(fill) = path.fill() {
            let rule = match fill.rule() {
                FillRule::NonZero => "nonZero",
                FillRule::EvenOdd => "evenOdd",
            };
            *output += &format!(
                r##" android:fillColor="#000" android:fillAlpha="{}" android:fillType="{rule}""##,
                fill.opacity().get()
            );
        }
        if let Some(stroke) = path.stroke() {
            let cap = match stroke.linecap() {
                LineCap::Butt => "butt",
                LineCap::Round => "round",
                LineCap::Square => "square",
            };
            let join = match stroke.linejoin() {
                LineJoin::Round => "round",
                LineJoin::Bevel => "bevel",
                _ => "miter",
            };
            let (across, down) = transform.get_scale();
            *output += &format!(
                r##" android:strokeColor="#000" android:strokeAlpha="{}" android:strokeWidth="{}" android:strokeLineCap="{cap}" android:strokeLineJoin="{join}""##,
                stroke.opacity().get(),
                stroke.width().get() * (across * down).sqrt()
            );
        }
        *output += " />\n";
    }
}
