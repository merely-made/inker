// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! An explicit command-producing script lane, separate from pure note fences.
//!
//! `command(id, arguments)` collects a request from the host's offered set.
//! Both are Lua strings, which are byte strings: `arguments` carries exact
//! bytes, and the host supplies their schema. Anything else is refused.
//! A complete successful evaluation returns data, never execution or
//! permission. Receivers must recheck current declarations, arguments and
//! authority before dispatch, and establish their own terminal
//! [`hest::Outcome`]. It replaced `script-rhai`'s command lane (Lua plan,
//! L6). The limits and the batch are hest's (`hest::batch`).

use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use hest::batch::Batch;
pub use hest::batch::CommandLimits;
use hest::{Invocation, menu::CommandSet};
use inker::{BlockEvaluator, EvalOutput};
use didgeridoo::{Callback, CallbackReturn, Closure, Error, Executor, Value};
pub use script_engine_api::Budget;
use script_engine_api::ScriptValue;

use crate::{
    DEFAULT_MAX_HEAP_BYTES, DEFAULT_MAX_OPS, DEFAULT_MAX_STRING_BYTES, DriveLimits, drive, sandbox,
    value::to_value,
};

/// The name compiled chunks carry in error messages.
const CHUNK_NAME: &str = "lua command";

/// Arguments `command` takes: an id and its argument bytes.
const COMMAND_ARITY: usize = 2;

/// The error `command` raises into the script.
#[derive(Debug)]
struct CommandRefused(String);

impl fmt::Display for CommandRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CommandRefused {}

/// Collect requests from one fully successful script, in call order, with the
/// default string limit ([`DEFAULT_MAX_STRING_BYTES`]).
///
/// `command("view:fit", "")` supplies the bytes of a Lua string, which may hold
/// any byte. The script cannot choose an effect class or an unoffered id. No
/// batch escapes a parse, runtime, fuel or collection error, including a
/// collection error caught inside the script. Each call has a fresh Lua state
/// and batch. Successful collection has no terminal outcome.
///
/// # Errors
///
/// A script that does not parse, fails, runs past its budget, or has any
/// request refused (unoffered, disabled, over a limit, or ill-typed).
pub fn collect_invocations(
    source: &str,
    offered: &CommandSet,
    schema: &str,
    budget: Budget,
    limits: CommandLimits,
) -> Result<Vec<Invocation>, String> {
    collect_with(
        source,
        offered,
        schema,
        budget,
        limits,
        DEFAULT_MAX_STRING_BYTES,
        DEFAULT_MAX_HEAP_BYTES,
        None,
    )
}

/// [`collect_invocations`] with one global, `context`, built from the host's
/// value. The script reads it as plain Lua tables.
///
/// The context is read-only by copy: each call converts `context` into a
/// fresh table inside that call's own Lua state, so a script that assigns
/// into it changes only its own copy, never the host's value. Everything else
/// is as [`collect_invocations`].
///
/// # Errors
///
/// As [`collect_invocations`], and a `context` that has no Lua form (a unit
/// in a list, or nesting past the depth limit).
pub fn collect_invocations_with_context(
    source: &str,
    offered: &CommandSet,
    schema: &str,
    budget: Budget,
    limits: CommandLimits,
    context: &ScriptValue,
) -> Result<Vec<Invocation>, String> {
    collect_with(
        source,
        offered,
        schema,
        budget,
        limits,
        DEFAULT_MAX_STRING_BYTES,
        DEFAULT_MAX_HEAP_BYTES,
        Some(context),
    )
}

#[allow(clippy::too_many_arguments)]
fn collect_with(
    source: &str,
    offered: &CommandSet,
    schema: &str,
    budget: Budget,
    limits: CommandLimits,
    max_string_bytes: usize,
    max_heap_bytes: usize,
    context: Option<&ScriptValue>,
) -> Result<Vec<Invocation>, String> {
    let max_ops = match budget {
        Budget::Unbounded => None,
        Budget::Steps(0) => return Err("command script has no operation budget".into()),
        Budget::Steps(steps) => Some(steps),
    };
    let batch = Rc::new(RefCell::new(Batch::new(offered.clone(), schema, limits)));
    let mut lua = sandbox(max_string_bytes);
    let executor = lua
        .try_enter(|ctx| {
            let batch = Rc::clone(&batch);
            let command = Callback::from_fn(&ctx, move |_, _, mut stack| {
                let result = match (stack.len(), stack.get(0), stack.get(1)) {
                    (COMMAND_ARITY, Value::String(id), Value::String(arguments)) => {
                        let id = String::from_utf8_lossy(id.as_bytes());
                        batch.borrow_mut().collect(&id, arguments.as_bytes())
                    },
                    _ => {
                        let reason = "command takes an id string and an arguments string".into();
                        Err(batch.borrow_mut().refuse(reason))
                    },
                };
                result.map_err(|reason| Error::from(CommandRefused(reason)))?;
                stack.clear();
                Ok(CallbackReturn::Return)
            });
            ctx.globals().set(ctx, "command", command)?;
            if let Some(context) = context {
                let value = to_value(ctx, context, 0)
                    .map_err(|e| Error::from(CommandRefused(e.to_string())))?;
                ctx.globals().set(ctx, "context", value)?;
            }
            // The source as written: a command script is statements.
            let closure = Closure::load(ctx, Some(CHUNK_NAME), source.as_bytes())?;
            Ok(ctx.stash(Executor::start(ctx, closure.into(), ())))
        })
        .map_err(|e| e.to_string())?;
    let limits = DriveLimits {
        max_ops,
        max_heap_bytes,
    };
    drive(&mut lua, &executor, limits).map_err(|e| e.to_string())?;
    lua.try_enter(|ctx| {
        // A main chunk that yields leaves the executor suspended, not
        // finished; that is a script error, not a result.
        ctx.fetch(&executor)
            .take_result::<Value>(ctx)
            .map_err(didgeridoo::RuntimeError::new)??;
        Ok(())
    })
    .map_err(|e| e.to_string())?;
    // The state, and with it the `command` function's hold on the batch, is gone.
    drop(lua);
    Rc::try_unwrap(batch)
        .map_err(|_| "command batch is still held".to_string())?
        .into_inner()
        .finish()
}

/// Opt-in block evaluator that renders invocation data as plain JSON.
///
/// Its distinct `lua-command` language tag requires separate registration and
/// host allowlisting. Output is data, never automatically dispatched. Ordinary
/// [`crate::LuaEvaluator`] note fences remain pure and have no `command` binding.
pub struct LuaCommandEvaluator {
    offered: CommandSet,
    schema: String,
    limits: CommandLimits,
    max_string_bytes: usize,
    max_heap_bytes: usize,
}

impl LuaCommandEvaluator {
    pub fn new(offered: CommandSet, schema: impl Into<String>, limits: CommandLimits) -> Self {
        Self {
            offered,
            schema: schema.into(),
            limits,
            max_string_bytes: DEFAULT_MAX_STRING_BYTES,
            max_heap_bytes: DEFAULT_MAX_HEAP_BYTES,
        }
    }

    /// The longest string, in bytes, a script may build.
    pub fn max_string_bytes(&self) -> usize {
        self.max_string_bytes
    }

    /// Replace the string limit with the host's own.
    pub fn with_max_string_bytes(mut self, bytes: usize) -> Self {
        self.max_string_bytes = bytes;
        self
    }

    /// The most memory, in bytes, a script's state may hold.
    pub fn max_heap_bytes(&self) -> usize {
        self.max_heap_bytes
    }

    /// Replace the heap ceiling with the host's own.
    pub fn with_max_heap_bytes(mut self, bytes: usize) -> Self {
        self.max_heap_bytes = bytes;
        self
    }
}

impl BlockEvaluator for LuaCommandEvaluator {
    fn language(&self) -> &str {
        "lua-command"
    }

    fn eval_block(&mut self, source: &str, max_ops: u64) -> Result<EvalOutput, String> {
        // A zero budget lets the backend choose: the note lane's default.
        let budget = Budget::Steps(if max_ops == 0 {
            DEFAULT_MAX_OPS
        } else {
            max_ops
        });
        let invocations = collect_with(
            source,
            &self.offered,
            &self.schema,
            budget,
            self.limits,
            self.max_string_bytes,
            self.max_heap_bytes,
            None,
        )?;
        serde_json::to_string(&invocations)
            .map(EvalOutput::plain)
            .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
mod tests;
