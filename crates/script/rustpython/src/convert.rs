// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! [`ScriptValue`] to Python objects and back.
//!
//! `None` is [`ScriptValue::Unit`]. A list or tuple crosses as a list, a dict
//! whose keys are all strings as a map; anything else is refused. Python can
//! hold `None` in a list, so a `Unit` in a list crosses (unlike Lua), and a
//! `Unit` in a map stays a key whose value is `None`.

use std::collections::BTreeMap;

use rustpython_vm::builtins::{PyDict, PyFloat, PyInt, PyList, PyStr, PyTuple};
use rustpython_vm::{AsObject, PyObjectRef, PyResult, VirtualMachine};
use script_engine_api::{ScriptValue, ValueError};

/// Nesting deeper than this does not cross the boundary, either way.
pub(crate) const MAX_DEPTH: usize = 64;

/// Values read out of a script in one conversion, shared containers counted
/// each time they are met, so a list holding itself twice per level cannot
/// make the copy outrun the fuel.
pub(crate) const MAX_NODES: usize = 1 << 20;

fn too_deep() -> ValueError {
    ValueError::Value("nested too deeply".into())
}

/// Refuse at set time what would be refused when the value is built.
pub(crate) fn check(value: &ScriptValue, depth: usize) -> Result<(), ValueError> {
    if depth > MAX_DEPTH {
        return Err(too_deep());
    }
    match value {
        ScriptValue::List(items) => items.iter().try_for_each(|item| check(item, depth + 1)),
        ScriptValue::Map(entries) => entries.values().try_for_each(|item| check(item, depth + 1)),
        _ => Ok(()),
    }
}

pub(crate) fn to_py(
    vm: &VirtualMachine,
    value: &ScriptValue,
    depth: usize,
) -> Result<PyObjectRef, ValueError> {
    if depth > MAX_DEPTH {
        return Err(too_deep());
    }
    Ok(match value {
        ScriptValue::Unit => vm.ctx.none(),
        ScriptValue::Bool(value) => vm.ctx.new_bool(*value).into(),
        ScriptValue::Int(value) => vm.ctx.new_int(*value).into(),
        ScriptValue::Float(value) => vm.ctx.new_float(*value).into(),
        ScriptValue::Str(value) => vm.ctx.new_str(value.as_str()).into(),
        ScriptValue::List(items) => {
            let items = items
                .iter()
                .map(|item| to_py(vm, item, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            vm.ctx.new_list(items).into()
        },
        ScriptValue::Map(entries) => {
            let dict = vm.ctx.new_dict();
            for (key, item) in entries {
                dict.set_item(key.as_str(), to_py(vm, item, depth + 1)?, vm)
                    .map_err(|_| ValueError::Value(format!("map key `{key}`")))?;
            }
            dict.into()
        },
    })
}

fn spend(nodes: &mut usize, count: usize) -> Result<(), ValueError> {
    *nodes = nodes.saturating_add(count);
    if *nodes > MAX_NODES {
        Err(ValueError::Value("too many values to carry".into()))
    } else {
        Ok(())
    }
}

fn text(object: &PyStr) -> Result<String, ValueError> {
    object
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| ValueError::Value("a string that is not UTF-8".into()))
}

pub(crate) fn from_py(
    vm: &VirtualMachine,
    object: &PyObjectRef,
    depth: usize,
    nodes: &mut usize,
) -> Result<ScriptValue, ValueError> {
    if depth > MAX_DEPTH {
        return Err(too_deep());
    }
    spend(nodes, 1)?;
    if vm.is_none(object) {
        return Ok(ScriptValue::Unit);
    }
    // bool before int: Python's bool is an int subclass.
    if object.class().is(vm.ctx.types.bool_type) {
        return Ok(ScriptValue::Bool(object.is(&vm.ctx.true_value)));
    }
    if let Some(int) = object.downcast_ref::<PyInt>() {
        return int
            .try_to_primitive::<i64>(vm)
            .map(ScriptValue::Int)
            .map_err(|_| ValueError::Value("an integer outside 64 bits".into()));
    }
    if let Some(float) = object.downcast_ref::<PyFloat>() {
        return Ok(ScriptValue::Float(float.to_f64()));
    }
    if let Some(string) = object.downcast_ref::<PyStr>() {
        return text(string).map(ScriptValue::Str);
    }
    if let Some(list) = object.downcast_ref::<PyList>() {
        let items = list.borrow_vec().to_vec();
        return items_of(vm, &items, depth, nodes);
    }
    if let Some(tuple) = object.downcast_ref::<PyTuple>() {
        return items_of(vm, tuple.as_slice(), depth, nodes);
    }
    if let Some(dict) = object.downcast_ref::<PyDict>() {
        let pairs: Vec<(PyObjectRef, PyObjectRef)> = dict.items_vec();
        spend(nodes, pairs.len())?;
        let mut entries = BTreeMap::new();
        for (key, item) in pairs {
            let Some(key) = key.downcast_ref::<PyStr>() else {
                return Err(ValueError::Value(
                    "a dict whose keys are not all strings".into(),
                ));
            };
            entries.insert(text(key)?, from_py(vm, &item, depth + 1, nodes)?);
        }
        return Ok(ScriptValue::Map(entries));
    }
    Err(ValueError::Value(format!(
        "python value of type {}",
        object.class().name()
    )))
}

fn items_of(
    vm: &VirtualMachine,
    items: &[PyObjectRef],
    depth: usize,
    nodes: &mut usize,
) -> Result<ScriptValue, ValueError> {
    spend(nodes, items.len())?;
    items
        .iter()
        .map(|item| from_py(vm, item, depth + 1, nodes))
        .collect::<Result<Vec<_>, _>>()
        .map(ScriptValue::List)
}

/// A Python exception in the script's words: `TypeName: message`.
pub(crate) fn describe(
    vm: &VirtualMachine,
    error: &rustpython_vm::builtins::PyBaseExceptionRef,
) -> String {
    let name = error.class().name().to_string();
    let message: PyResult<String> = error.as_object().str(vm).map(|s| s.to_string());
    match message {
        Ok(message) if !message.is_empty() => format!("{name}: {message}"),
        _ => name,
    }
}
