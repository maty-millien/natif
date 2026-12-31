use crate::Result;

pub fn fill(template: &str, values: &[(&str, String)]) -> Result<String> {
    let mut result = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after)) = rest.split_once("{{") {
        let (key, after) = after
            .split_once("}}")
            .ok_or("a template has an unclosed {{")?;
        let (_, value) = values
            .iter()
            .find(|(name, _)| *name == key)
            .ok_or_else(|| format!("a template uses the unknown value {key}"))?;
        result.push_str(before);
        result.push_str(value);
        rest = after;
    }
    result.push_str(rest);
    Ok(result)
}

pub fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

pub fn android_text(text: &str) -> String {
    let text = text.replace('\\', "\\\\");
    let text = match text.starts_with(['@', '?']) {
        true => format!("\\{text}"),
        false => text,
    };
    xml(&text)
}

pub fn quoted(text: &str) -> String {
    let text = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$");
    format!("\"{text}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_escaped_and_never_filled_twice() {
        let values = [("a", xml("<{{b}}&\"'")), ("b", "no".into())];
        assert_eq!(
            fill("{{a}} {{b}}", &values).unwrap(),
            "&lt;{{b}}&amp;&quot;&#39; no"
        );
        assert!(fill("{{c}}", &values).is_err());
        assert_eq!(android_text("@a\\n"), "\\@a\\\\n");
        assert_eq!(quoted("a\"$b"), "\"a\\\"\\$b\"");
    }
}
