use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::fmt;
use std::future::poll_fn;
use std::mem::take;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Poll, Waker};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::Id;
use crate::data::{Error, Loaded, Query, Retry, follow, shared};
use crate::list::hash;
use crate::message::log_error;
use crate::native::encode;
use crate::runtime::{State, batch, current_scope, detached, new_id, on_cleanup, spawn, state};
use crate::sql::{Params, Row, SqlValue};
use crate::task::answer;

#[derive(Serialize, Deserialize)]
pub struct Action {
    pub database: String,
    pub transaction: u64,
    pub task: Task,
}

#[derive(Serialize, Deserialize)]
pub enum Task {
    Open(Vec<String>),
    Begin,
    End { commit: bool },
    Run { sql: String, params: Vec<SqlValue> },
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Answer {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<SqlValue>>,
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
    pub changed: u64,
    pub last_id: SqlValue,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DatabaseError(String);

impl fmt::Display for DatabaseError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DatabaseError {}

impl From<DatabaseError> for Error {
    fn from(error: DatabaseError) -> Self {
        Self::Database(error.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Changes {
    pub rows: u64,
    pub last_id: i64,
}

struct Base {
    name: String,
    migrations: Vec<String>,
    is_open: Cell<bool>,
    problem: RefCell<Option<DatabaseError>>,
    is_in_transaction: Cell<bool>,
    unfinished: Cell<Id>,
    turns: RefCell<VecDeque<(Id, Option<Waker>)>>,
    watched: RefCell<HashMap<Id, (BTreeSet<String>, Retry)>>,
}

struct Turn(Rc<Base>, Id);

impl Drop for Turn {
    fn drop(&mut self) {
        let Self(base, turn) = self;
        let unfinished = base.unfinished.take() as u64;
        if unfinished != 0 {
            let base = base.clone();
            detached(|| {
                spawn(async move {
                    let _ = base.ask(unfinished, Task::End { commit: false }).await;
                })
            });
        }
        let next = {
            let mut turns = base.turns.borrow_mut();
            turns.retain(|(id, _)| id != turn);
            turns.front_mut().and_then(|(_, waker)| waker.take())
        };
        next.into_iter().for_each(Waker::wake);
    }
}

async fn perform(action: Action) -> Result<Answer, String> {
    #[cfg(not(target_arch = "wasm32"))]
    return crate::task::background(crate::sqlite::perform, action).await;
    #[cfg(target_arch = "wasm32")]
    crate::native::call_native("natif-database", action).await
}

impl Base {
    async fn turn(self: &Rc<Self>) -> Turn {
        let turn = Turn(self.clone(), new_id());
        self.turns.borrow_mut().push_back((turn.1, None));
        poll_fn(|context| {
            let mut turns = self.turns.borrow_mut();
            if turns.front().is_some_and(|(id, _)| *id == turn.1) {
                return Poll::Ready(());
            }
            let own = turns.iter_mut().find(|(id, _)| *id == turn.1);
            own.into_iter()
                .for_each(|(_, waker)| *waker = Some(context.waker().clone()));
            Poll::Pending
        })
        .await;
        turn
    }

    async fn ask(&self, transaction: u64, task: Task) -> Result<Answer, DatabaseError> {
        let database = self.name.clone();
        let action = Action {
            database,
            transaction,
            task,
        };
        perform(action).await.map_err(DatabaseError)
    }

    async fn open(&self) -> Result<(), DatabaseError> {
        if !self.is_open.get() {
            let opened = self.ask(0, Task::Open(self.migrations.clone())).await;
            opened.inspect_err(|error| {
                let known = self.problem.replace(Some(error.clone()));
                if known.as_ref() != Some(error) {
                    log_error(error);
                }
            })?;
            self.is_open.set(true);
        }
        Ok(())
    }

    async fn run(self: Rc<Self>, task: Task) -> Result<Answer, DatabaseError> {
        if self.is_in_transaction.get() {
            let message = "inside a transaction, use the run and query of the transaction";
            return Err(DatabaseError(message.into()));
        }
        answer(|done| {
            detached(|| {
                spawn(async move {
                    let turn = self.turn().await;
                    let result = match self.open().await {
                        Ok(()) => self.ask(0, task).await,
                        Err(error) => Err(error),
                    };
                    drop(turn);
                    if let Ok(answer) = &result {
                        self.tell(&answer.writes);
                    }
                    done(result);
                })
            })
        })
        .await
    }

    fn watch(self: Rc<Self>, reads: BTreeSet<String>, retry: Retry) {
        let scope = current_scope();
        let known = self.watched.borrow_mut().insert(scope, (reads, retry));
        if known.is_none() {
            on_cleanup(move || drop(self.watched.borrow_mut().remove(&scope)));
        }
    }

    fn tell(&self, writes: &BTreeSet<String>) {
        let watched = self.watched.borrow();
        let touched = watched
            .values()
            .filter(|(reads, _)| !reads.is_disjoint(writes));
        let touched: Vec<_> = touched.map(|(_, retry)| *retry).collect();
        drop(watched);
        batch(|| touched.into_iter().for_each(Retry::run));
    }
}

#[derive(Clone, Copy)]
pub struct Database(State<Rc<Base>>);

pub fn database<S: Into<String>>(name: &str, migrations: impl IntoIterator<Item = S>) -> Database {
    let is_simple = |letter: char| letter.is_ascii_alphanumeric() || "-_".contains(letter);
    assert!(
        !name.is_empty() && name.chars().all(is_simple),
        "the name of a database only has letters, digits, hyphens and underscores"
    );
    let migrations = migrations.into_iter().map(Into::into);
    Database(shared(&format!("natif-database {name}"), || {
        state(Rc::new(Base {
            name: name.into(),
            migrations: migrations.collect(),
            is_open: Cell::default(),
            problem: RefCell::default(),
            is_in_transaction: Cell::default(),
            unfinished: Cell::default(),
            turns: RefCell::default(),
            watched: RefCell::default(),
        }))
    }))
}

fn statement(sql: impl Into<String>, params: impl Params) -> Task {
    Task::Run {
        sql: sql.into(),
        params: params.values(),
    }
}

fn changes(answer: &Answer) -> Changes {
    Changes {
        rows: answer.changed,
        last_id: match answer.last_id {
            SqlValue::Whole(id) => id,
            _ => 0,
        },
    }
}

fn rows<T: DeserializeOwned>(answer: Answer) -> Result<Vec<T>, DatabaseError> {
    let Answer { columns, rows, .. } = answer;
    let rows = rows.into_iter().map(|values| {
        let columns = &columns;
        T::deserialize(Row { columns, values })
    });
    rows.collect::<Result<_, _>>().map_err(|error| {
        let columns = columns.join(", ");
        DatabaseError(format!(
            "a row could not be read: {error}. Its columns are {columns}"
        ))
    })
}

impl Database {
    pub async fn run(
        self,
        sql: impl Into<String>,
        params: impl Params,
    ) -> Result<Changes, DatabaseError> {
        let answer = self.0.peek().run(statement(sql, params)).await?;
        Ok(changes(&answer))
    }

    pub async fn query<T: DeserializeOwned>(
        self,
        sql: impl Into<String>,
        params: impl Params,
    ) -> Result<Vec<T>, DatabaseError> {
        rows(self.0.peek().run(statement(sql, params)).await?)
    }

    pub async fn transaction<R, E: From<DatabaseError>>(
        self,
        action: impl AsyncFnOnce(Transaction) -> Result<R, E>,
    ) -> Result<R, E> {
        let base = self.0.peek();
        if base.is_in_transaction.get() {
            let message = "a transaction cannot start inside another one";
            return Err(DatabaseError(message.into()).into());
        }
        let turn = base.turn().await;
        base.open().await?;
        base.unfinished.set(new_id());
        let id = base.unfinished.get() as u64;
        base.ask(id, Task::Begin).await?;
        let writes = Rc::default();
        let transaction = Transaction {
            base: base.clone(),
            id,
            writes: Rc::clone(&writes),
        };
        let mut work = pin!(action(transaction));
        let result = poll_fn(|context| {
            base.is_in_transaction.set(true);
            let step = work.as_mut().poll(context);
            base.is_in_transaction.set(false);
            step
        })
        .await;
        let commit = result.is_ok();
        base.unfinished.take();
        let ended = base.ask(id, Task::End { commit }).await;
        drop(turn);
        let value = result?;
        ended?;
        base.tell(&writes.take());
        Ok(value)
    }

    pub fn live<T: Loaded + DeserializeOwned>(
        self,
        sql: impl Into<String>,
        params: impl Params,
    ) -> Query<Vec<T>> {
        let (base, sql, params) = (self.0.peek(), sql.into(), params.values());
        let name = format!("{} {sql} {}", base.name, encode(&params));
        let file = format!("natif-live-{:x}", hash(&name));
        #[cfg(feature = "live")]
        let known = {
            let known = crate::live::answer(&file);
            known.and_then(|known| rows(serde_json::from_slice(&known.body).ok()?).ok())
        };
        #[cfg(not(feature = "live"))]
        let known = None;
        let saved = file.clone();
        follow(file, known, move |retry, done| {
            let (base, saved) = (base.clone(), saved.clone());
            let (sql, params) = (sql.clone(), params.clone());
            spawn(async move {
                let task = Task::Run { sql, params };
                let result = base.clone().run(task).await;
                if let Ok(answer) = &result {
                    base.watch(answer.reads.clone(), retry);
                    keep(&saved, answer);
                }
                done(result.and_then(rows).map_err(Error::from));
            });
        })
    }
}

#[cfg(feature = "live")]
fn keep(file: &str, answer: &Answer) {
    let response = crate::Response {
        status: 200,
        headers: vec![],
        body: encode(answer).into(),
    };
    crate::live::answered(file, &response);
}

#[cfg(not(feature = "live"))]
fn keep(_: &str, _: &Answer) {}

#[derive(Clone)]
pub struct Transaction {
    base: Rc<Base>,
    id: u64,
    writes: Rc<RefCell<BTreeSet<String>>>,
}

impl Transaction {
    async fn ask(
        &self,
        sql: impl Into<String>,
        params: impl Params,
    ) -> Result<Answer, DatabaseError> {
        let mut answer = self.base.ask(self.id, statement(sql, params)).await?;
        self.writes
            .borrow_mut()
            .append(&mut take(&mut answer.writes));
        Ok(answer)
    }

    pub async fn run(
        &self,
        sql: impl Into<String>,
        params: impl Params,
    ) -> Result<Changes, DatabaseError> {
        Ok(changes(&self.ask(sql, params).await?))
    }

    pub async fn query<T: DeserializeOwned>(
        &self,
        sql: impl Into<String>,
        params: impl Params,
    ) -> Result<Vec<T>, DatabaseError> {
        rows(self.ask(sql, params).await?)
    }
}
