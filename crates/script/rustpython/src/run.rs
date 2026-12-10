// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! One eval: an interpreter, a scope over the engine's globals and host
//! functions, and the run under fuel and heap limits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use rustpython_vm::builtins::{PyBaseExceptionRef, PyDict};
use rustpython_vm::compiler::Mode;
use rustpython_vm::function::FuncArgs;
use rustpython_vm::scope::Scope;
use rustpython_vm::{AsObject, Interpreter, PyRef, PyResult, Settings, VirtualMachine};
use script_engine_api::{HostFunction, ScriptValue, ValueError};

use crate::PyValueEngine;
use crate::convert::{describe, from_py, to_py};

/// The name compiled sources carry in tracebacks.
const SOURCE_NAME: &str = "<python rule>";

/// Builtins a rule does not get.
const WITHHELD: [&str; 11] = [
    "__import__",
    "open",
    "print",
    "input",
    "eval",
    "exec",
    "compile",
    "breakpoint",
    "help",
    "exit",
    "quit",
];

thread_local! {
    /// Leaked, never dropped: an interpreter dropped while the thread's
    /// locals are torn down reaches RustPython's own thread-locals after
    /// they are gone, and panics. One interpreter per thread that has run an
    /// eval stays allocated after that thread ends.
    static INTERPRETER: Cell<Option<&'static Interpreter>> = const { Cell::new(None) };
    /// Set while this thread's interpreter runs an eval, so an eval started
    /// from inside a host function gets an interpreter of its own.
    static BUSY: Cell<bool> = const { Cell::new(false) };
}

/// An interpreter with the withheld builtins taken out once.
fn sandboxed() -> Interpreter {
    let interpreter = Interpreter::without_stdlib(Settings::default());
    interpreter.enter(|vm| {
        let builtins = vm.builtins.dict();
        for name in WITHHELD {
            let _ = builtins.del_item(name, vm);
        }
    });
    interpreter
}

pub(crate) fn fresh(
    engine: &PyValueEngine,
    source: &str,
    limit: Option<u64>,
) -> Result<ScriptValue, ValueError> {
    sandboxed().enter(|vm| run(engine, vm, source, limit))
}

pub(crate) fn on_this_thread(
    engine: &PyValueEngine,
    source: &str,
    limit: Option<u64>,
) -> Result<ScriptValue, ValueError> {
    if BUSY.with(Cell::get) {
        return fresh(engine, source, limit);
    }
    let interpreter = INTERPRETER.with(|slot| {
        slot.get().unwrap_or_else(|| {
            let leaked: &'static Interpreter = Box::leak(Box::new(sandboxed()));
            slot.set(Some(leaked));
            leaked
        })
    });
    BUSY.with(|busy| busy.set(true));
    let result = interpreter.enter(|vm| run(engine, vm, source, limit));
    BUSY.with(|busy| busy.set(false));
    result
}

/// Host-side errors raised through Python, matched back by identity so a
/// script that catches one and raises it again still reports the host's.
type Carried = Rc<RefCell<Vec<(PyBaseExceptionRef, ValueError)>>>;

fn carry(vm: &VirtualMachine, carried: &Carried, error: ValueError) -> PyBaseExceptionRef {
    let exception = vm.new_runtime_error(error.to_string());
    carried.borrow_mut().push((exception.clone(), error));
    exception
}

fn host_call(
    vm: &VirtualMachine,
    args: &FuncArgs,
    registered: (&str, usize, &HostFunction),
    carried: &Carried,
) -> PyResult {
    let (name, arity, function) = registered;
    if args.args.len() != arity || !args.kwargs.is_empty() {
        let given = args.args.len() + args.kwargs.len();
        return Err(vm.new_type_error(format!("`{name}` takes {arity} arguments, got {given}")));
    }
    let mut nodes = 0;
    let values = args
        .args
        .iter()
        .map(|arg| from_py(vm, arg, 0, &mut nodes))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| carry(vm, carried, e))?;
    let returned = function(&values).map_err(|m| carry(vm, carried, ValueError::Host(m)))?;
    to_py(vm, &returned, 0).map_err(|e| carry(vm, carried, e))
}

/// Fresh globals over a copy of the sandboxed builtins. The copy matters
/// twice: a script that edits its builtins edits only its own, and a scope
/// whose builtins are not the VM's own dict never takes the import cache's
/// shortcut past the missing `__import__`.
fn scope(
    engine: &PyValueEngine,
    vm: &VirtualMachine,
    carried: &Carried,
) -> Result<Scope, ValueError> {
    let script_error = |e| ValueError::Script(describe(vm, &e));
    let builtins = PyRef::new_ref(
        vm.builtins.dict().copy(),
        vm.ctx.types.dict_type.to_owned(),
        None,
    );
    let globals: PyRef<PyDict> = vm.ctx.new_dict();
    globals
        .set_item("__builtins__", builtins.into(), vm)
        .map_err(script_error)?;
    for (name, value) in &engine.globals {
        globals
            .set_item(name.as_str(), to_py(vm, value, 0)?, vm)
            .map_err(script_error)?;
    }
    for registered in engine.functions.values() {
        let (name, arity, function) = (
            registered.name,
            registered.arity,
            registered.function.clone(),
        );
        let carried = carried.clone();
        let native = vm.new_function(name, move |args: FuncArgs, vm: &VirtualMachine| {
            host_call(vm, &args, (name, arity, &function), &carried)
        });
        globals
            .set_item(name, native.into(), vm)
            .map_err(script_error)?;
    }
    Ok(Scope::with_builtins(None, globals, vm))
}

fn heap_limit(engine: &PyValueEngine) -> Result<Option<usize>, ValueError> {
    if engine.heap_enforced() {
        Ok(Some(engine.max_heap_bytes))
    } else if engine.heap_set_by_host {
        Err(ValueError::Host(
            "a heap ceiling needs script_rustpython::CountingAlloc as the global allocator".into(),
        ))
    } else {
        Ok(None)
    }
}

fn run(
    engine: &PyValueEngine,
    vm: &VirtualMachine,
    source: &str,
    limit: Option<u64>,
) -> Result<ScriptValue, ValueError> {
    let carried: Carried = Rc::default();
    let scope = scope(engine, vm, &carried)?;
    let code = vm
        .compile(source, Mode::BlockExpr, SOURCE_NAME)
        .map_err(|e| ValueError::Script(e.to_string()))?;
    vm.set_heap_limit(heap_limit(engine)?)
        .map_err(|m| ValueError::Host(m.into()))?;
    vm.set_fuel(limit);
    let result = vm.run_code_obj(code, scope);
    let out_of_fuel = vm.fuel_exhausted();
    let over_heap = vm.heap_exhausted();
    vm.set_fuel(None);
    let _ = vm.set_heap_limit(None);
    if over_heap {
        return Err(ValueError::Heap {
            max_bytes: engine.max_heap_bytes,
        });
    }
    if out_of_fuel {
        return Err(ValueError::Budget);
    }
    match result {
        Ok(object) => from_py(vm, &object, 0, &mut 0),
        Err(error) => {
            let carried = carried.borrow();
            let host = carried
                .iter()
                .find(|(raised, _)| raised.is(&error))
                .map(|(_, value)| value.clone());
            Err(host.unwrap_or_else(|| ValueError::Script(describe(vm, &error))))
        },
    }
}
