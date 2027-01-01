use std::rc::Rc;

use crate::node::{edit, path, read, wrap_input};
use crate::runtime::{State, batch, later, on_cleanup, send, state};
use crate::view::{Element, Field, Written};
use crate::{Id, Kind, Op};

#[derive(Clone, Copy)]
pub struct Focus(State<Option<Id>>);

pub fn focus() -> Focus {
    Focus(state(None))
}

impl Focus {
    pub fn open(self) {
        later(move || {
            if self.0.is_alive() && self.0.peek().is_some() {
                send(Op::Focus(self.0.peek()));
            }
        });
    }
}

pub fn close_keyboard() {
    later(|| send(Op::Focus(None)));
}

#[derive(Clone)]
pub struct Rule {
    accepts: Rc<dyn Fn(&str) -> bool>,
    message: String,
}

fn check(accepts: impl Fn(&str) -> bool + 'static, message: impl Into<String>) -> Rule {
    Rule {
        accepts: Rc::new(accepts),
        message: message.into(),
    }
}

pub fn required(message: impl Into<String>) -> Rule {
    check(|text| !text.trim().is_empty(), message)
}

pub fn rule(accepts: impl Fn(&str) -> bool + 'static, message: impl Into<String>) -> Rule {
    check(move |text| text.is_empty() || accepts(text), message)
}

pub fn min_length(count: usize, message: impl Into<String>) -> Rule {
    rule(move |text| text.chars().count() >= count, message)
}

pub fn is_email(message: impl Into<String>) -> Rule {
    let accepts = |text: &str| {
        text.split_once('@').is_some_and(|(name, domain)| {
            let parts: Vec<_> = domain.split('.').collect();
            !name.is_empty()
                && parts.len() > 1
                && parts.iter().all(|part| !part.is_empty())
                && !domain.contains('@')
                && !text.contains(char::is_whitespace)
        })
    };
    rule(accepts, message)
}

#[derive(Clone)]
struct Entry {
    id: Id,
    shown: State<bool>,
    visited: State<bool>,
    problem: Rc<dyn Fn() -> Option<String>>,
}

#[derive(Clone, Copy)]
pub struct Form(State<Vec<Entry>>);

pub fn form() -> Form {
    Form(state(vec![]))
}

impl Form {
    pub fn is_valid(self) -> bool {
        let entries = self.0.get();
        entries.iter().all(|entry| (entry.problem)().is_none())
    }

    pub fn submit(self, action: impl FnOnce()) {
        batch(|| {
            let entries = self.0.peek();
            let wrong = entries.iter().filter(|entry| (entry.problem)().is_some());
            let Some(first) = wrong.min_by_key(|entry| path(entry.id)) else {
                return action();
            };
            entries.iter().for_each(|entry| entry.shown.set(true));
            let id = first.id;
            let field = read(id, |node| (node.kind == Some(Kind::Field)).then_some(id));
            later(move || send(Op::Focus(field)));
        });
    }

    pub fn reset(self) {
        batch(|| {
            let entries = self.0.peek();
            for entry in entries {
                entry.shown.set(false);
                entry.visited.set(false);
            }
        });
    }

    fn message(self, id: Id) -> Option<String> {
        let entry = self.0.get().into_iter().find(|entry| entry.id == id)?;
        entry.shown.get().then(|| (entry.problem)())?
    }
}

impl Element<Field> {
    pub fn focus(self, focus: Focus) -> Self {
        self.with(move |id| {
            focus.0.set(Some(id));
            on_cleanup(move || {
                if focus.0.is_alive() && focus.0.peek() == Some(id) {
                    focus.0.set(None);
                }
            });
        })
    }

    pub fn on_focus(self, action: impl Fn() + 'static) -> Self {
        self.follows_focus(move |focused| {
            if focused {
                action();
            }
        })
    }

    pub fn on_blur(self, action: impl Fn() + 'static) -> Self {
        self.follows_focus(move |focused| {
            if !focused {
                action();
            }
        })
    }

    fn follows_focus(self, action: impl Fn(bool) + 'static) -> Self {
        self.with(|id| edit(id, |node| node.focus.push(Rc::new(action))))
    }
}

impl<K: 'static> Element<K> {
    pub fn rules(mut self, form: Form, rules: impl IntoIterator<Item = Rule>) -> Self
    where
        K: Written,
    {
        let rules: Vec<Rule> = rules.into_iter().collect();
        self.errors.push(Rc::new(move |id| form.message(id)));
        self.with(move |id| {
            let (shown, visited) = (state(false), state(false));
            if read(id, |node| node.kind) == Some(Kind::Date) {
                wrap_input(id, |change| {
                    Rc::new(move |day| {
                        change(day);
                        shown.set(true);
                    })
                });
            }
            let follow = move |focused: bool| {
                if focused {
                    visited.set(true);
                } else if visited.peek() {
                    shown.set(true);
                }
            };
            edit(id, |node| node.focus.push(Rc::new(follow)));
            let problem = move || {
                let text = read(id, |node| node.value.clone())?();
                let broken = rules.iter().find(|rule| !(rule.accepts)(&text))?;
                Some(broken.message.clone())
            };
            let problem = Rc::new(problem);
            form.0.update(|entries| {
                entries.push(Entry {
                    id,
                    shown,
                    visited,
                    problem,
                })
            });
            on_cleanup(move || {
                form.0
                    .update(|entries| entries.retain(|entry| entry.id != id));
            });
        })
    }
}
