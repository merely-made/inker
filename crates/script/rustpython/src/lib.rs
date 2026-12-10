// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! Python on RustPython behind genet's value-level script contract.
//!
//! [`PyValueEngine`] implements [`ValueEngine`] beside script-didge's
//! `LuaValueEngine`: neutral [`ScriptValue`]s in and out, host functions over
//! them, and evaluation under a [`Budget`]. It runs on mark-ik/RustPython, a
//! patch fork that adds the instruction fuel and heap ceiling this needs.
//!
//! ## Interpreters
//!
//! By default each thread keeps one interpreter ([`Isolation::PerThread`]),
//! and every eval gets fresh globals and its own copy of the builtins: about
//! 25 µs an eval against about 10 ms for a new interpreter. Interned strings,
//! type caches and collector state persist between evals; bindings do not.
//! The thread's interpreter is never dropped (see `run`), so each thread
//! that has run an eval keeps one after it ends.
//! [`Isolation::Fresh`] builds a new interpreter for every eval, as
//! script-didge builds a new Lua state.
//!
//! ## Sandbox
//!
//! No standard library is loaded. The builtins lose every way out or in:
//! `__import__` (so no `import`), `open`, `print`, `input`, `eval`, `exec`,
//! `compile`, `breakpoint`, `help`, `exit` and `quit`. Maths is Python's own
//! operators; a host that needs the same bits on every target registers its
//! maths as host functions.
//!
//! This is a sandbox by omission, not a reviewed security boundary:
//! attribute walks over builtin types are still Python's. Untrusted scripts
//! belong in a process or wasm guest of their own until that is reviewed.
//!
//! ## Budget and heap
//!
//! [`Budget::Steps`] is the fork's instruction fuel: one step per bytecode
//! instruction. Running out raises in the script and keeps raising, so
//! `except` and `finally` cannot outlast it. Work inside one builtin call (a
//! `sum` over a huge `range`) is one instruction.
//!
//! The heap ceiling is the fork's per-thread budget, counted by
//! [`CountingAlloc`], which the host binary installs as its global allocator
//! around its own. Installed, every eval runs under
//! [`PyValueEngine::max_heap_bytes`] (16 MiB unless the host says otherwise),
//! and going over is [`ValueError::Heap`]; one oversized allocation is still
//! made before the trip is seen. Not installed, the default ceiling is not
//! enforced ([`PyValueEngine::heap_enforced`]) and a ceiling the host set is
//! refused at eval rather than ignored.
//!
//! ## Values
//!
//! The source's last statement is its value, as at Python's prompt; one that
//! ends in an assignment returns `None`, read as [`ScriptValue::Unit`].
//! Conversions are in [`convert`].

mod convert;
mod run;

use std::collections::BTreeMap;

pub use rustpython_vm::heap_cap::CountingAlloc;
use script_engine_api::{Budget, HostFunction, ScriptValue, ValueEngine, ValueError};

use convert::check;

/// The heap ceiling when the host sets none, as script-didge's.
pub const DEFAULT_MAX_HEAP_BYTES: usize = 16 << 20;

/// Hard keywords; soft ones (`match`, `case`, `type`, `_`) are fine names.
const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

/// Where an eval's interpreter comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Isolation {
    /// One interpreter per thread, fresh globals and builtins per eval.
    #[default]
    PerThread,
    /// A new interpreter for every eval.
    Fresh,
}

pub(crate) struct Registered {
    /// Leaked once per registration: RustPython names native functions with
    /// `&'static str`.
    pub(crate) name: &'static str,
    pub(crate) arity: usize,
    pub(crate) function: HostFunction,
}

/// A Python-backed [`ValueEngine`].
pub struct PyValueEngine {
    pub(crate) globals: BTreeMap<String, ScriptValue>,
    pub(crate) functions: BTreeMap<String, Registered>,
    pub(crate) max_heap_bytes: usize,
    /// Whether the host chose the ceiling, so it must be enforced.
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

    /// The most heap, in bytes, one eval may grow by.
    pub fn max_heap_bytes(&self) -> usize {
        self.max_heap_bytes
    }

    /// Replace the heap ceiling with the host's own.
    #[must_use]
    pub fn with_max_heap_bytes(mut self, bytes: usize) -> Self {
        self.max_heap_bytes = bytes;
        self.heap_set_by_host = true;
        self
    }

    /// Whether the ceiling is enforced: [`CountingAlloc`] is the global
    /// allocator and has served an allocation.
    pub fn heap_enforced(&self) -> bool {
        rustpython_vm::heap_cap::installed()
    }

    pub fn isolation(&self) -> Isolation {
        self.isolation
    }

    /// Choose where each eval's interpreter comes from.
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
        // A global and a function share Python's one namespace.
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
            // An empty budget runs nothing.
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
