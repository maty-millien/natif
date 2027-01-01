use std::rc::Rc;

use crate::node::{Action, act_on, bind};
use crate::protocol::{Icon, Id, Kind, MenuItem, Prop};
use crate::view::{Button, Element, Value};

#[derive(Clone)]
pub struct Item {
    title: String,
    icon: Option<Icon>,
    is_danger: bool,
    is_enabled: bool,
    is_checked: bool,
    action: Option<Action>,
    items: Vec<Item>,
}

pub fn item(title: impl Into<String>, action: impl Fn() + 'static) -> Item {
    Item {
        action: Some(Rc::new(action)),
        ..submenu(title, [])
    }
}

pub fn submenu(title: impl Into<String>, items: impl IntoIterator<Item = Item>) -> Item {
    Item {
        title: title.into(),
        icon: None,
        is_danger: false,
        is_enabled: true,
        is_checked: false,
        action: None,
        items: items.into_iter().collect(),
    }
}

impl Item {
    pub fn icon(self, icon: Icon) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    pub fn danger(self) -> Self {
        Self {
            is_danger: true,
            ..self
        }
    }

    pub fn enabled(self, is_enabled: bool) -> Self {
        Self { is_enabled, ..self }
    }

    pub fn checked(self, is_checked: bool) -> Self {
        Self { is_checked, ..self }
    }

    fn numbered(self, actions: &mut Vec<Option<Action>>) -> MenuItem {
        let index = actions.len();
        actions.push(self.action.filter(|_| self.is_enabled));
        let items = self.items.into_iter();
        MenuItem {
            index,
            title: self.title,
            icon: self.icon,
            danger: self.is_danger,
            enabled: self.is_enabled,
            checked: self.is_checked,
            items: items.map(|item| item.numbered(actions)).collect(),
        }
    }
}

pub fn menu(title: impl Value<String>, items: impl Value<Vec<Item>>) -> Element<Button> {
    Element::new(Kind::Menu)
        .set(title, Prop::Text)
        .with(|id| show_items(id, items))
}

pub fn show_items(id: Id, items: impl Value<Vec<Item>>) {
    let numbered = move || {
        let mut actions = vec![];
        let items = items.read().into_iter();
        let items: Vec<_> = items.map(|item| item.numbered(&mut actions)).collect();
        act_on(id, actions);
        items
    };
    bind(id, numbered, Prop::Items);
}
