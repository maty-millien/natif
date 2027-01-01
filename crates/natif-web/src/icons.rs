use natif_core::Icon;

pub fn svg(icon: Icon) -> String {
    let shape = match icon {
        Icon::Add => "M12 5v14M5 12h14",
        Icon::Back => "M15 5l-7 7 7 7",
        Icon::Bell => "M6 16v-5a6 6 0 0 1 12 0v5l2 2H4zM10 21h4",
        Icon::Book => "M12 6c-2-2-5-2-9-2v14c4 0 7 0 9 2 2-2 5-2 9-2V4c-4 0-7 0-9 2zM12 6v14",
        Icon::Calendar => "M4 6h16v14H4zM4 10h16M8 3v5M16 3v5",
        Icon::Camera => "M3 8h4l2-3h6l2 3h4v11H3zM12 10a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
        Icon::Cart => "M3 4h3l2 11h10l2-8H7M9 19v1M17 19v1",
        Icon::Check => "M5 12l5 5 9-10",
        Icon::Close => "M6 6l12 12M18 6L6 18",
        Icon::Delete => "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
        Icon::Down => "M5 9l7 7 7-7",
        Icon::Edit => "M4 20l1-5L16 4l4 4L9 19zM14 6l4 4",
        Icon::Heart | Icon::HeartFilled => {
            "M12 20C6 16 3 12.5 3 9a4.5 4.5 0 0 1 9-1.5A4.5 4.5 0 0 1 21 9c0 3.5-3 7-9 11z"
        }
        Icon::Home => "M4 11l8-7 8 7v9h-6v-6h-4v6H4z",
        Icon::Info => "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5M12 7.5v.5",
        Icon::List => "M9 6h11M9 12h11M9 18h11M4 6h1M4 12h1M4 18h1",
        Icon::Lock => "M5 11h14v9H5zM8 11V8a4 4 0 0 1 8 0v3",
        Icon::Mail => "M3 6h18v13H3zM3 7l9 7 9-7",
        Icon::More => "M5 12h.01M12 12h.01M19 12h.01",
        Icon::Next => "M9 5l7 7-7 7",
        Icon::Person => "M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21c0-4 3-6 8-6s8 2 8 6",
        Icon::Phone => {
            "M5 4h4l2 5-2.5 1.5a11 11 0 0 0 5 5L15 13l5 2v4a1 1 0 0 1-1 1A15 15 0 0 1 4 5z"
        }
        Icon::Pin => {
            "M12 21c-4-5-7-8-7-11a7 7 0 0 1 14 0c0 3-3 6-7 11zM12 8a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"
        }
        Icon::Refresh => "M19 12a7 7 0 1 1-2-5l3 3M20 5v5h-5",
        Icon::Search => "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l5 5",
        Icon::Send => "M4 12L21 4l-7 17-3-7zM11 14L21 4",
        Icon::Settings => {
            "M4 7h9M17 7h3M4 17h3M11 17h9M15 5a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM9 15a2 2 0 1 0 0 4 2 2 0 0 0 0-4z"
        }
        Icon::Share => "M12 15V3M8 7l4-4 4 4M7 11H5v10h14V11h-2",
        Icon::Star | Icon::StarFilled => {
            "M12 3l2.7 5.8 6.3.8-4.6 4.3 1.2 6.3L12 17.1l-5.6 3.1 1.2-6.3L3 9.6l6.3-.8z"
        }
        Icon::Up => "M5 15l7-7 7 7",
        Icon::Warning => "M12 4L2.5 20h19zM12 10v5M12 17.5v.01",
        Icon::Custom(name) => {
            return format!(
                r#"<b style="mask-image:var(--icon-{name},linear-gradient(#0000))"></b>"#
            );
        }
    };
    let fill = match icon {
        Icon::HeartFilled | Icon::StarFilled => "currentColor",
        _ => "none",
    };
    let way = match icon {
        Icon::Back | Icon::Next | Icon::Send | Icon::List => r#" class="way""#,
        _ => "",
    };
    format!(
        r#"<svg{way} viewBox="0 0 24 24" fill="{fill}" aria-hidden="true"><path d="{shape}"/></svg>"#
    )
}
