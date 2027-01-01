use std::collections::{BTreeSet, HashMap};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::mem::take;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::slice;

use libsqlite3_sys::*;

use crate::database::{Action, Answer, Task};
use crate::sql::SqlValue;

const SHOWN: usize = 200;
const WAIT: c_int = 5000;

#[derive(Default)]
struct Seen {
    reads: BTreeSet<String>,
    writes: BTreeSet<String>,
    is_refused: bool,
}

struct Base {
    link: *mut sqlite3,
    transaction: u64,
    seen: Box<Seen>,
}

unsafe impl Send for Base {}

type Bases = HashMap<String, Base>;

#[cfg(any(target_os = "ios", target_os = "android"))]
fn with<R>(f: impl FnOnce(&mut Bases) -> R) -> R {
    use std::sync::{LazyLock, Mutex, PoisonError};
    static BASES: LazyLock<Mutex<Bases>> = LazyLock::new(Mutex::default);
    f(&mut BASES.lock().unwrap_or_else(PoisonError::into_inner))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
thread_local! {
    static BASES: std::cell::RefCell<Bases> = std::cell::RefCell::default();
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn with<R>(f: impl FnOnce(&mut Bases) -> R) -> R {
    BASES.with_borrow_mut(f)
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub fn forget_all() {
    BASES.take();
}

#[cfg(target_os = "ios")]
fn file(name: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let folder = home.join("Library/Application Support/natif");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder.join(format!("{name}.db")))
}

#[cfg(target_os = "android")]
fn file(name: &str) -> Option<PathBuf> {
    const USERS: u32 = 100_000;
    unsafe extern "C" {
        safe fn getuid() -> u32;
    }
    let package = std::fs::read_to_string("/proc/self/cmdline").ok()?;
    let package = package.split(['\0', ':']).next()?;
    let folder = format!("/data/user/{}/{package}/databases", getuid() / USERS);
    std::fs::create_dir_all(&folder).ok()?;
    Some(PathBuf::from(folder).join(format!("{name}.db")))
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
fn file(_: &str) -> Option<PathBuf> {
    Some(":memory:".into())
}

pub fn perform(action: Action) -> Result<Answer, String> {
    let Action {
        database,
        transaction,
        task,
    } = action;
    with(|bases| {
        if let Task::Open(migrations) = task {
            return open(bases, database, &migrations);
        }
        let base = bases.get_mut(&database).ok_or("the database is closed")?;
        if base.transaction != 0 && base.transaction != transaction {
            base.transaction = 0;
            base.execute("ROLLBACK")?;
        }
        match task {
            Task::Begin => {
                base.execute("BEGIN IMMEDIATE")?;
                base.transaction = transaction;
            }
            _ if transaction != base.transaction => {
                return Err("this transaction has ended".into());
            }
            Task::End { commit } => {
                base.transaction = 0;
                let is_over = unsafe { sqlite3_get_autocommit(base.link) } != 0;
                match (commit, is_over) {
                    (true, _) => base.execute("COMMIT").inspect_err(|_| {
                        let _ = base.execute("ROLLBACK");
                    })?,
                    (false, false) => base.execute("ROLLBACK")?,
                    (false, true) => {}
                }
            }
            Task::Run { sql, params } => return base.run(&sql, &params),
            Task::Open(_) => {}
        }
        Ok(Answer::default())
    })
}

fn open(bases: &mut Bases, name: String, migrations: &[String]) -> Result<Answer, String> {
    if let Some(base) = bases.get_mut(&name) {
        base.migrate(&name, migrations)?;
        return Ok(Answer::default());
    }
    let path = file(&name).ok_or_else(|| format!("the folder of {name} cannot be used"))?;
    let path =
        CString::new(path.to_string_lossy().as_bytes()).map_err(|error| error.to_string())?;
    let mut base = Base {
        link: null_mut(),
        transaction: 0,
        seen: Box::default(),
    };
    let result = unsafe { sqlite3_open(path.as_ptr(), &raw mut base.link) };
    if result != SQLITE_OK {
        return Err(format!("{name} cannot be opened: {}", base.message()));
    }
    unsafe { sqlite3_busy_timeout(base.link, WAIT) };
    base.execute("PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL")?;
    base.migrate(&name, migrations)?;
    bases.insert(name, base);
    Ok(Answer::default())
}

extern "C" fn notice(
    seen: *mut c_void,
    action: c_int,
    table: *const c_char,
    _: *const c_char,
    _: *const c_char,
    _: *const c_char,
) -> c_int {
    let seen = unsafe { &mut *seen.cast::<Seen>() };
    let names = match action {
        SQLITE_READ => &mut seen.reads,
        SQLITE_INSERT | SQLITE_UPDATE | SQLITE_DELETE => &mut seen.writes,
        SQLITE_TRANSACTION | SQLITE_ATTACH => {
            seen.is_refused = true;
            return SQLITE_DENY;
        }
        _ => return SQLITE_OK,
    };
    let table = unsafe { text(table) };
    if !table.starts_with("sqlite_") {
        names.insert(table);
    }
    SQLITE_OK
}

unsafe fn text(text: *const c_char) -> String {
    match text.is_null() {
        true => String::new(),
        false => unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned(),
    }
}

struct Statement(*mut sqlite3_stmt);

impl Drop for Statement {
    fn drop(&mut self) {
        unsafe { sqlite3_finalize(self.0) };
    }
}

impl Base {
    fn message(&self) -> String {
        unsafe { text(sqlite3_errmsg(self.link)) }
    }

    fn problem(&self, sql: &str) -> String {
        if self.seen.is_refused {
            return "BEGIN, COMMIT, ROLLBACK and ATTACH are not allowed: use transaction".into();
        }
        let sql: Vec<_> = sql.split_whitespace().collect();
        let sql: String = sql.join(" ").chars().take(SHOWN).collect();
        format!("{}, in: {sql}", self.message())
    }

    fn execute(&self, sql: &str) -> Result<(), String> {
        let code = CString::new(sql).map_err(|_| "the SQL contains a zero")?;
        let result =
            unsafe { sqlite3_exec(self.link, code.as_ptr(), None, null_mut(), null_mut()) };
        match result {
            SQLITE_OK => Ok(()),
            _ => Err(self.problem(sql)),
        }
    }

    fn watch<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        *self.seen = Seen::default();
        let seen = (&raw mut *self.seen).cast();
        unsafe { sqlite3_set_authorizer(self.link, Some(notice), seen) };
        let result = work(self);
        unsafe { sqlite3_set_authorizer(self.link, None, null_mut()) };
        result
    }

    fn migrate(&mut self, name: &str, migrations: &[String]) -> Result<(), String> {
        let version = self.run("PRAGMA user_version", &[])?;
        let version = match version.rows.first().and_then(|row| row.first()) {
            Some(SqlValue::Whole(version)) => usize::try_from(*version).unwrap_or_default(),
            _ => 0,
        };
        if version > migrations.len() {
            return Err(format!(
                "{name} is at version {version}, but this app only knows {}. A newer app made it",
                migrations.len()
            ));
        }
        self.execute("PRAGMA foreign_keys = OFF")?;
        for (index, migration) in migrations.iter().enumerate().skip(version) {
            let version = index + 1;
            self.execute("BEGIN IMMEDIATE")?;
            let result = self
                .watch(|base| base.execute(migration))
                .and_then(|()| self.execute(&format!("PRAGMA user_version = {version}; COMMIT")));
            if let Err(problem) = result {
                let _ = self.execute("ROLLBACK");
                return Err(format!("migration {version} of {name} failed: {problem}"));
            }
        }
        self.execute("PRAGMA foreign_keys = ON")
    }

    fn run(&mut self, sql: &str, params: &[SqlValue]) -> Result<Answer, String> {
        let before = unsafe { sqlite3_total_changes(self.link) };
        let statement = self.watch(|base| base.prepare(sql))?;
        self.bind(&statement, sql, params)?;
        let mut answer = Answer::default();
        let count = unsafe { sqlite3_column_count(statement.0) };
        for column in 0..count {
            let name = unsafe { text(sqlite3_column_name(statement.0, column)) };
            answer.columns.push(name);
        }
        loop {
            match unsafe { sqlite3_step(statement.0) } {
                SQLITE_ROW => {
                    let values = (0..count).map(|column| unsafe { value(&statement, column) });
                    answer.rows.push(values.collect());
                }
                SQLITE_DONE => break,
                _ => return Err(self.problem(sql)),
            }
        }
        let after = unsafe { sqlite3_total_changes(self.link) };
        answer.reads = take(&mut self.seen.reads);
        if after != before {
            answer.writes = take(&mut self.seen.writes);
            answer.changed = unsafe { sqlite3_changes(self.link) }.unsigned_abs().into();
        }
        answer.last_id = SqlValue::Whole(unsafe { sqlite3_last_insert_rowid(self.link) });
        Ok(answer)
    }

    fn prepare(&self, sql: &str) -> Result<Statement, String> {
        let code = CString::new(sql).map_err(|_| "the SQL contains a zero")?;
        let prepare = |code| {
            let (mut statement, mut rest) = (null_mut(), null());
            let result = unsafe {
                sqlite3_prepare_v2(self.link, code, -1, &raw mut statement, &raw mut rest)
            };
            (result == SQLITE_OK, Statement(statement), rest)
        };
        let (is_valid, statement, rest) = prepare(code.as_ptr());
        if !is_valid {
            return Err(self.problem(sql));
        }
        if statement.0.is_null() {
            return Err("the SQL is empty".into());
        }
        let (is_valid, next, _) = prepare(rest);
        match is_valid && next.0.is_null() {
            true => Ok(statement),
            false => Err("write one SQL statement at a time".into()),
        }
    }

    fn bind(&self, statement: &Statement, sql: &str, params: &[SqlValue]) -> Result<(), String> {
        let wanted = unsafe { sqlite3_bind_parameter_count(statement.0) } as usize;
        if wanted != params.len() {
            let given = params.len();
            return Err(format!(
                "the SQL needs {wanted} values, but {given} were given, in: {sql}"
            ));
        }
        for (place, value) in (1..).zip(params) {
            let statement = statement.0;
            let result = unsafe {
                match value {
                    SqlValue::Null => sqlite3_bind_null(statement, place),
                    SqlValue::Whole(number) => sqlite3_bind_int64(statement, place, *number),
                    SqlValue::Real(number) => sqlite3_bind_double(statement, place, *number),
                    SqlValue::Text(text) => sqlite3_bind_text(
                        statement,
                        place,
                        text.as_ptr().cast(),
                        text.len() as c_int,
                        SQLITE_TRANSIENT(),
                    ),
                    SqlValue::Bytes(bytes) => sqlite3_bind_blob(
                        statement,
                        place,
                        bytes.as_ptr().cast(),
                        bytes.len() as c_int,
                        SQLITE_TRANSIENT(),
                    ),
                }
            };
            if result != SQLITE_OK {
                return Err(self.problem(sql));
            }
        }
        Ok(())
    }
}

impl Drop for Base {
    fn drop(&mut self) {
        unsafe { sqlite3_close(self.link) };
    }
}

unsafe fn value(statement: &Statement, column: c_int) -> SqlValue {
    let statement = statement.0;
    let bytes = |start: *const u8| {
        let length = unsafe { sqlite3_column_bytes(statement, column) } as usize;
        match start.is_null() {
            true => vec![],
            false => unsafe { slice::from_raw_parts(start, length) }.to_vec(),
        }
    };
    unsafe {
        match sqlite3_column_type(statement, column) {
            SQLITE_INTEGER => SqlValue::Whole(sqlite3_column_int64(statement, column)),
            SQLITE_FLOAT => SqlValue::Real(sqlite3_column_double(statement, column)),
            SQLITE_TEXT => {
                let text = bytes(sqlite3_column_text(statement, column));
                SqlValue::Text(String::from_utf8_lossy(&text).into_owned())
            }
            SQLITE_BLOB => SqlValue::Bytes(bytes(sqlite3_column_blob(statement, column).cast())),
            _ => SqlValue::Null,
        }
    }
}
