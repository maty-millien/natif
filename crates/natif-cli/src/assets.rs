use std::fs;
use std::path::PathBuf;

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

pub fn fonts(app: &App) -> Result<Vec<Font>> {
    let mut files = app.files("fonts", "ttf")?;
    files.extend(app.files("fonts", "otf")?);
    files.into_iter().map(font).collect()
}

fn font(file: PathBuf) -> Result<Font> {
    let data = fs::read(&file)?;
    let wrong = |problem: &str| format!("a valid font: {} {problem}", file.display());
    let face = FontRef::from_index(&data, 0).map_err(|error| wrong(&error.to_string()))?;
    let names = face.name().map_err(|error| wrong(&error.to_string()))?;
    let name = |id| {
        names
            .name_record()
            .iter()
            .filter(|record| record.name_id() == id && record.is_unicode())
            .find_map(|record| Some(record.string(names.string_data()).ok()?.to_string()))
    };
    let family = name(NameId::TYPOGRAPHIC_FAMILY_NAME)
        .or_else(|| name(NameId::FAMILY_NAME))
        .ok_or_else(|| wrong("has no family name"))?;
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
    let files = app.files("icons", "svg")?;
    files.into_iter().map(icon).collect()
}

fn icon(file: PathBuf) -> Result<Icon> {
    let wrong = |problem: &str| format!("a valid icon: {} {problem}", file.display());
    let name = file.file_stem().unwrap_or_default().to_string_lossy();
    if !name
        .chars()
        .all(|letter| letter.is_ascii_alphanumeric() || "-_".contains(letter))
    {
        return Err(wrong("needs a name with only letters, digits and hyphens").into());
    }
    let tree = Tree::from_data(
        &fs::read(&file)?,
        &Options::default(),
        &Resolvers::default(),
    )
    .map_err(|error| wrong(&error.to_string()))?;
    if tree.size().width() != tree.size().height() {
        return Err(wrong("is not square").into());
    }
    if !has_path(tree.root()) {
        return Err(wrong("has no shape. Texts and photos are not supported").into());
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

#[test]
fn an_svg_becomes_an_android_drawable() {
    let file = std::env::temp_dir().join(format!("natif-{}.svg", std::process::id()));
    let shape = r#"<g transform="scale(2)"><path d="M1 1h4" fill="none" stroke="red"/></g>"#;
    let svg =
        |size: &str| format!(r#"<svg xmlns="http://www.w3.org/2000/svg" {size}>{shape}</svg>"#);
    fs::write(&file, svg(r#"viewBox="0 0 24 24""#)).unwrap();
    let drawable = icon(file.clone()).unwrap().android();
    assert!(drawable.contains("M2,2L10,2"), "{drawable}");
    assert!(drawable.contains(r#"strokeWidth="2""#), "{drawable}");
    fs::write(&file, svg(r#"viewBox="0 0 24 12""#)).unwrap();
    assert!(
        icon(file.clone())
            .err()
            .unwrap()
            .to_string()
            .contains("not square")
    );
    fs::remove_file(file).unwrap();
}
