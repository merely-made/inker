mod convert;
mod run;

use std::collections::BTreeMap;

pub use rustpython_vm::heap_cap::CountingAlloc;
use script_engine_api::{Budget, HostFunction, ScriptValue, ValueEngine, ValueError};

use convert::check;

pub const DEFAULT_MAX_HEAP_BYTES: usize = 16 << 20;

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Isolation {
    #[default]
    PerThread,
    Fresh,
}

pub(crate) struct Registered {
    pub(crate) name: &'static str,
    pub(crate) arity: usize,
    pub(crate) function: HostFunction,
}

pub struct PyValueEngine {
    pub(crate) globals: BTreeMap<String, ScriptValue>,
    pub(crate) functions: BTreeMap<String, Registered>,
    pub(crate) max_heap_bytes: usize,
    pub(crate) heap_set_by_host: bool,
    isolation: Isolation,
}

impl PyValueEngine {
    pub fn new() -> Self {
        Self {
            globals: BTreeMap::new(),
            functions: BTreeMap::new(),
            max_heap_bytes: DEFAULT_MAX_HEAP_BYTES,
            heap_set_by_host: false,
            isolation: Isolation::default(),
        }
    }

    pub fn max_heap_bytes(&self) -> usize {
        self.max_heap_bytes
    }

    #[must_use]
    pub fn with_max_heap_bytes(mut self, bytes: usize) -> Self {
        self.max_heap_bytes = bytes;
        self.heap_set_by_host = true;
        self
    }

    pub fn heap_enforced(&self) -> bool {
        rustpython_vm::heap_cap::installed()
    }

    pub fn isolation(&self) -> Isolation {
        self.isolation
    }

    #[must_use]
    pub fn with_isolation(mut self, isolation: Isolation) -> Self {
        self.isolation = isolation;
        self
    }
}

impl Default for PyValueEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn identifier(name: &str) -> Result<(), ValueError> {
    let mut chars = name.chars();
    let head = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    if head && chars.all(|c| c.is_ascii_alphanumeric() || c == '_') && !KEYWORDS.contains(&name) {
        Ok(())
    } else {
        Err(ValueError::Script(format!("`{name}` is not an identifier")))
    }
}

impl ValueEngine for PyValueEngine {
    fn set_global(&mut self, name: &str, value: ScriptValue) -> Result<(), ValueError> {
        identifier(name)?;
        if self.functions.contains_key(name) {
            return Err(ValueError::Host(format!("`{name}` is already registered")));
        }
        check(&value, 0)?;
        self.globals.insert(name.to_string(), value);
        Ok(())
    }

    fn register(
        &mut self,
        name: &str,
        arity: usize,
        function: HostFunction,
    ) -> Result<(), ValueError> {
        identifier(name)?;
        if self.functions.contains_key(name) || self.globals.contains_key(name) {
            return Err(ValueError::Host(format!("`{name}` is already registered")));
        }
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        self.functions.insert(
            name.to_string(),
            Registered {
                name: leaked,
                arity,
                function,
            },
        );
        Ok(())
    }

    fn eval(&mut self, source: &str, budget: Budget) -> Result<ScriptValue, ValueError> {
        let limit = match budget {
            Budget::Unbounded => None,
            Budget::Steps(0) => return Err(ValueError::Budget),
            Budget::Steps(steps) => Some(steps),
        };
        match self.isolation {
            Isolation::PerThread => run::on_this_thread(self, source, limit),
            Isolation::Fresh => run::fresh(self, source, limit),
        }
    }
}

#[cfg(test)]
mod tests;
