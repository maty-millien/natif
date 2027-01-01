use std::hash::Hash;
use std::rc::Rc;

use crate::data::{
    Call, Error, Load, Loaded, Query, Refreshable, Retry, fetch, query, retry_button,
};
use crate::list::{List, hash, list};
use crate::runtime::{State, current_scope, effect, spawn, state, within};
use crate::view::{AnyView, View, row, spinner, text};
use crate::{Id, Justify};

type Next<T, C> = Box<dyn Fn(&T) -> Option<C>>;

struct Plan<T, C> {
    call: Box<dyn Fn(Option<C>) -> Call<T>>,
    next: Next<T, C>,
    scope: Id,
}

#[derive(Clone)]
struct Rest<T> {
    pages: Vec<T>,
    error: Option<Error>,
    is_loading: bool,
    turn: u32,
}

pub struct PagedQuery<T, C> {
    first: Query<T>,
    rest: State<Rest<T>>,
    plan: State<Rc<Plan<T, C>>>,
}

impl<T, C> Copy for PagedQuery<T, C> {}
impl<T, C> Clone for PagedQuery<T, C> {
    fn clone(&self) -> Self {
        *self
    }
}

pub fn pages<T: Loaded, C: 'static>(
    call: impl Fn(Option<C>) -> Call<T> + 'static,
    next: impl Fn(&T) -> Option<C> + 'static,
) -> PagedQuery<T, C> {
    let first = query(call(None));
    let rest = Rest {
        pages: vec![],
        error: None,
        is_loading: false,
        turn: 0,
    };
    let plan = Plan {
        call: Box::new(call),
        next: Box::new(next),
        scope: current_scope(),
    };
    let paged = PagedQuery {
        first,
        rest: state(rest),
        plan: state(Rc::new(plan)),
    };
    effect(move || {
        first.loaded_at();
        paged.load_again();
    });
    paged
}

macro_rules! passed_to_first {
    ($($name:ident($($argument:ident: $type:ty),*);)+) => {
        $(pub fn $name(self, $($argument: $type),*) -> Self {
            self.first.$name($($argument),*);
            self
        })+
    };
}

impl<T: Loaded, C: 'static> PagedQuery<T, C> {
    passed_to_first! {
        keep_offline();
        fresh_for(milliseconds: u32);
        reload_on_return();
        reload_on_network();
        reload_every(milliseconds: u32);
    }

    pub fn loading<V: View>(self, view: impl Fn() -> V + 'static) -> Self {
        self.first.loading(view);
        self
    }

    pub fn error<V: View>(self, view: impl Fn(Error, Retry) -> V + 'static) -> Self {
        self.first.error(view);
        self
    }

    pub fn reload(self) {
        self.first.reload();
    }

    pub fn state(self) -> Load<Vec<T>> {
        match self.first.state() {
            Load::Loading => Load::Loading,
            Load::Failed(error) => Load::Failed(error),
            Load::Ready(first) => {
                let rest = self.rest.get().pages;
                Load::Ready([first].into_iter().chain(rest).collect())
            }
        }
    }

    fn pages(self) -> Vec<T> {
        match self.state() {
            Load::Ready(pages) => pages,
            _ => vec![],
        }
    }

    fn cursor(self, pages: &[T]) -> Option<C> {
        (self.plan.peek().next)(pages.last()?)
    }

    pub fn is_done(self) -> bool {
        let pages = self.pages();
        !pages.is_empty() && self.cursor(&pages).is_none()
    }

    async fn page(self, cursor: C) -> Result<T, Error> {
        let call = (self.plan.peek().call)(Some(cursor));
        fetch(call).await
    }

    fn load_again(self) {
        let count = self.rest.peek().pages.len();
        self.rest.update(|rest| {
            rest.turn += 1;
            rest.error = None;
            rest.is_loading = count > 0;
        });
        if count == 0 {
            return;
        }
        spawn(async move {
            let Load::Ready(first) = self.first.peek() else {
                return;
            };
            let mut pages = vec![first];
            while pages.len() <= count
                && let Some(cursor) = self.cursor(&pages)
            {
                match self.page(cursor).await {
                    Ok(page) => pages.push(page),
                    Err(_) => return self.rest.update(|rest| rest.is_loading = false),
                }
            }
            self.rest.update(|rest| {
                rest.pages = pages.split_off(1);
                rest.is_loading = false;
            });
        });
    }

    fn load_more(self) {
        let plan = self.plan.peek();
        within(plan.scope, || {
            let (pages, rest) = (self.pages(), self.rest.peek());
            let cursor = self.cursor(&pages).filter(|_| !rest.is_loading);
            let Some(cursor) = cursor else {
                return;
            };
            self.rest.update(|rest| {
                rest.is_loading = true;
                rest.error = None;
            });
            spawn(async move {
                let page = self.page(cursor).await;
                self.rest.update(|now| {
                    if now.turn != rest.turn {
                        return;
                    }
                    now.is_loading = false;
                    match page {
                        Ok(page) => now.pages.push(page),
                        Err(error) => now.error = Some(error),
                    }
                });
            });
        });
    }

    fn more_row(self) -> AnyView {
        match self.rest.get().error {
            Some(error) => row((
                text(move || error.to_string()).small().grow(),
                retry_button(move || self.load_more()).plain(),
            ))
            .gap(2)
            .any(),
            None => row(spinner()).justify(Justify::Center).any(),
        }
    }

    pub fn list<I, K, V>(
        self,
        items: impl Fn(T) -> Vec<I> + 'static,
        key: impl Fn(&I) -> K + 'static,
        row: impl Fn(I) -> V + 'static,
    ) -> List<I>
    where
        I: Clone + PartialEq + 'static,
        K: Hash,
        V: View,
    {
        let items = move || {
            self.pages()
                .into_iter()
                .flat_map(&items)
                .collect::<Vec<_>>()
        };
        let more_key = move || {
            let pages = self.pages();
            let has_more = self.cursor(&pages).is_some();
            has_more.then(|| hash(("natif-more", pages.len())))
        };
        list(items, key, row)
            .waits_for(move || self.first.pending())
            .with_more(more_key, move || self.more_row())
            .on_end(move || self.load_more())
    }
}

impl<T: Loaded, C: 'static> Refreshable for PagedQuery<T, C> {
    fn refresh(self, done: Box<dyn FnOnce()>) {
        self.first.refresh(done);
    }
}
