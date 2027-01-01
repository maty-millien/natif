use std::fs;
use std::path::Path;

use image::{DynamicImage, Rgba, RgbaImage, imageops, imageops::FilterType};
use serde_json::json;

use crate::Result;
use crate::app::Launch;

pub const LAUNCH: &str = "NatifLaunch";

const SIZE: u32 = 1024;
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

fn default() -> RgbaImage {
    image::load_from_memory(include_bytes!("../../../examples/blank/assets/icon.png"))
        .unwrap()
        .to_rgba8()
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

pub fn ios_launch(launch: &Launch, catalog: &Path) -> Result {
    let color = |code: &str| {
        let [red, green, blue] = [0, 2, 4].map(|start| format!("0x{}", &code[start..start + 2]));
        json!({
            "color-space": "srgb",
            "components": { "red": red, "green": green, "blue": blue, "alpha": "1.0" },
        })
    };
    let info = json!({ "author": "natif", "version": 1 });
    let set = catalog.join(format!("{LAUNCH}.colorset"));
    fs::create_dir_all(&set)?;
    let [light, dark] = launch.colors().map(color);
    let night = json!([{ "appearance": "luminosity", "value": "dark" }]);
    let colors = json!({
        "colors": [
            { "idiom": "universal", "color": light },
            { "idiom": "universal", "appearances": night, "color": dark },
        ],
        "info": info,
    });
    fs::write(set.join("Contents.json"), colors.to_string())?;
    if let Some(image) = &launch.image {
        let set = catalog.join(format!("{LAUNCH}.imageset"));
        fs::create_dir_all(&set)?;
        open(image)?.save(set.join("image.png"))?;
        let images = json!({
            "images": [{ "filename": "image.png", "idiom": "universal", "scale": "3x" }],
            "info": info,
        });
        fs::write(set.join("Contents.json"), images.to_string())?;
    }
    Ok(())
}

pub fn android_launch(launch: &Launch, resources: &Path) -> Result<String> {
    const CANVAS: u32 = 1152;
    const VISIBLE: f32 = 768.0;
    let [light, dark] = launch.colors();
    for (folder, color) in [("values", light), ("values-night", dark)] {
        let color = format!("<resources><color name=\"launch\">#{color}</color></resources>\n");
        fs::write(resources.join(folder).join("launch.xml"), color)?;
    }
    let mut items = String::from(
        r#"<item name="android:windowSplashScreenBackground">@color/launch</item><item name="android:windowBackground">@drawable/launch</item>"#,
    );
    let mut shown = String::new();
    let folder = resources.join("drawable-xxxhdpi");
    fs::create_dir_all(&folder)?;
    if let Some(image) = &launch.image {
        let image = open(image)?;
        let (width, height) = (image.width() as f32, image.height() as f32);
        let scale = (4.0 / 3.0_f32).min(VISIBLE / width.hypot(height));
        let [across, down] = [width, height].map(|side| (side * scale) as u32);
        let small = imageops::resize(&image, across, down, FilterType::Lanczos3);
        let mut canvas = RgbaImage::new(CANVAS, CANVAS);
        let [left, top] = [across, down].map(|side| i64::from((CANVAS - side) / 2));
        imageops::overlay(&mut canvas, &small, left, top);
        canvas.save(folder.join("launch_icon.png"))?;
        image.save(folder.join("launch_image.png"))?;
        items +=
            r#"<item name="android:windowSplashScreenAnimatedIcon">@drawable/launch_icon</item>"#;
        shown = format!(
            r#"<item android:width="{}dp" android:height="{}dp" android:gravity="center" android:drawable="@drawable/launch_image" />"#,
            width / 3.0,
            height / 3.0
        );
    }
    fs::write(
        resources.join("drawable/launch.xml"),
        format!(
            r#"<layer-list xmlns:android="http://schemas.android.com/apk/res/android"><item android:drawable="@color/launch" />{shown}</layer-list>
"#
        ),
    )?;
    Ok(items)
}

pub fn launch_width(image: &Path) -> Result<u32> {
    Ok(open(image)?.width() / 3)
}

fn open(path: &Path) -> Result<RgbaImage> {
    Ok(image::open(path)
        .map_err(|error| format!("could not read the image {}: {error}", path.display()))?
        .to_rgba8())
}

fn resize(icon: &RgbaImage, size: u32) -> RgbaImage {
    imageops::thumbnail(icon, size, size)
}
