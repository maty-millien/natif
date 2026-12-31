use std::fs;
use std::path::Path;

use image::{DynamicImage, Rgba, RgbaImage, imageops};

use crate::Result;

const SIZE: u32 = 1024;
const BLUE: Rgba<u8> = Rgba([0x25, 0x63, 0xEB, 0xFF]);
const WHITE: Rgba<u8> = Rgba([0xFF; 4]);

pub fn problem(path: &Path) -> Option<String> {
    let icon = match image::open(path) {
        Ok(icon) => icon,
        Err(error) => return Some(format!("the icon {}: {error}", path.display())),
    };
    if (icon.width(), icon.height()) != (SIZE, SIZE) {
        return Some(format!(
            "an icon of 1024 by 1024 pixels: {} is {} by {}",
            path.display(),
            icon.width(),
            icon.height()
        ));
    }
    (icon.to_rgba8() == default())
        .then(|| "your own icon: icon.png is still the default one".into())
}

pub fn default() -> RgbaImage {
    RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let distance = (x as f32 - 511.5).hypot(y as f32 - 511.5);
        let part = (260.0 - distance).clamp(0.0, 1.0);
        let mix = |blue: u8, white: u8| (blue as f32 + (white as f32 - blue as f32) * part) as u8;
        Rgba(std::array::from_fn(|i| mix(BLUE[i], WHITE[i])))
    })
}

pub fn ios(icon: &Path, catalog: &Path) -> Result {
    let set = catalog.join("AppIcon.appiconset");
    crate::empty_folder(&set)?;
    let mut opaque = RgbaImage::from_pixel(SIZE, SIZE, WHITE);
    imageops::overlay(&mut opaque, &open(icon)?, 0, 0);
    DynamicImage::ImageRgba8(opaque)
        .to_rgb8()
        .save(set.join("icon.png"))?;
    fs::write(
        set.join("Contents.json"),
        r#"{"images":[{"filename":"icon.png","idiom":"universal","platform":"ios","size":"1024x1024"}],"info":{"author":"natif","version":1}}"#,
    )?;
    fs::write(
        catalog.join("Contents.json"),
        r#"{"info":{"author":"natif","version":1}}"#,
    )?;
    Ok(())
}

pub fn android(icon: &Path, resources: &Path) -> Result {
    const CANVAS: u32 = 432;
    const VISIBLE: u32 = 288;
    let icon = open(icon)?;
    let corner = *icon.get_pixel(0, 0);
    let background = if corner[3] == 0xFF { corner } else { WHITE };
    let mut canvas = RgbaImage::new(CANVAS, CANVAS);
    let margin = i64::from((CANVAS - VISIBLE) / 2);
    imageops::overlay(&mut canvas, &resize(&icon, VISIBLE), margin, margin);

    for folder in ["mipmap-xxxhdpi", "mipmap-anydpi", "values"] {
        fs::create_dir_all(resources.join(folder))?;
    }
    canvas.save(resources.join("mipmap-xxxhdpi/icon_front.png"))?;
    fs::write(
        resources.join("mipmap-anydpi/icon.xml"),
        r#"<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/icon_back" />
    <foreground android:drawable="@mipmap/icon_front" />
</adaptive-icon>
"#,
    )?;
    let [red, green, blue, _] = background.0;
    fs::write(
        resources.join("values/icon.xml"),
        format!(
            "<resources><color name=\"icon_back\">#{red:02X}{green:02X}{blue:02X}</color></resources>\n"
        ),
    )?;
    Ok(())
}

pub fn web(icon: &Path, site: &Path) -> Result {
    let icon = open(icon)?;
    for size in [32, 180, 192, 512] {
        resize(&icon, size).save(site.join(format!("icon-{size}.png")))?;
    }
    Ok(())
}

fn open(path: &Path) -> Result<RgbaImage> {
    Ok(image::open(path)
        .map_err(|error| format!("could not read the icon {}: {error}", path.display()))?
        .to_rgba8())
}

fn resize(icon: &RgbaImage, size: u32) -> RgbaImage {
    imageops::thumbnail(icon, size, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_every_size() {
        let folder = std::env::temp_dir().join(format!("natif-icons-{}", std::process::id()));
        crate::empty_folder(&folder).unwrap();
        let icon = folder.join("icon.png");
        default().save(&icon).unwrap();
        assert!(problem(&icon).unwrap().contains("default"));

        web(&icon, &folder).unwrap();
        ios(&icon, &folder.join("Assets.xcassets")).unwrap();
        android(&icon, &folder.join("res")).unwrap();
        let small = image::open(folder.join("icon-32.png")).unwrap();
        assert_eq!(small.width(), 32);
        assert!(problem(&folder.join("icon-32.png")).unwrap().contains("32"));
        let flat = folder.join("Assets.xcassets/AppIcon.appiconset/icon.png");
        assert!(!image::open(flat).unwrap().color().has_alpha());
        let color = fs::read_to_string(folder.join("res/values/icon.xml")).unwrap();
        assert!(color.contains("#2563EB"));
        fs::remove_dir_all(folder).unwrap();
    }
}
