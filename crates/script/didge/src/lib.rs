use inker::{BlockEvaluator, EvalOutput};
use didgeridoo::{Closure, Context, Executor, Lua, Value};
pub use didgeridoo::{DriveError, DriveLimits, drive};

mod command;
mod value;

pub use command::{
    Budget, CommandLimits, LuaCommandEvaluator, collect_invocations,
    collect_invocations_with_context,
};
pub use value::LuaValueEngine;

pub const DEFAULT_MAX_OPS: u64 = 1_000_000;

pub const DEFAULT_MAX_STRING_BYTES: usize = 64 * 1024;

pub const DEFAULT_MAX_HEAP_BYTES: usize = 16 * 1024 * 1024;

const CHUNK_NAME: &str = "lua eval";

const RETURN_PREFIX: &str = "return ";

#[derive(Debug, Clone, Copy)]
pub struct LuaEvaluator {
    max_string_bytes: usize,
    max_heap_bytes: usize,
}

impl Default for LuaEvaluator {
    fn default() -> Self {
        Self {
            max_string_bytes: DEFAULT_MAX_STRING_BYTES,
            max_heap_bytes: DEFAULT_MAX_HEAP_BYTES,
        }
    }
}

impl LuaEvaluator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn max_string_bytes(&self) -> usize {
        self.max_string_bytes
    }

    pub fn with_max_string_bytes(mut self, bytes: usize) -> Self {
        self.max_string_bytes = bytes;
        self
    }

    pub fn max_heap_bytes(&self) -> usize {
        self.max_heap_bytes
    }

    pub fn with_max_heap_bytes(mut self, bytes: usize) -> Self {
        self.max_heap_bytes = bytes;
        self
    }
}

pub fn sandbox(max_string_bytes: usize) -> Lua {
    let mut lua = Lua::empty();
    lua.enter(|ctx| {
        ctx.set_max_string_bytes(max_string_bytes);
        didgeridoo::stdlib::load_base(ctx);
        didgeridoo::stdlib::load_coroutine(ctx);
        didgeridoo::stdlib::load_math(ctx);
        didgeridoo::stdlib::load_string(ctx);
        didgeridoo::stdlib::load_table(ctx);
        didgeridoo::stdlib::load_utf8(ctx);
    });
    lua
}

impl BlockEvaluator for LuaEvaluator {
    fn language(&self) -> &str {
        "lua"
    }

    fn eval_block(&mut self, source: &str, max_ops: u64) -> Result<EvalOutput, String> {
        let budget = if max_ops == 0 {
            DEFAULT_MAX_OPS
        } else {
            max_ops
        };
        let mut lua = sandbox(self.max_string_bytes);
        let executor = lua
            .try_enter(|ctx| {
                let as_value = format!("{RETURN_PREFIX}{source}");
                let closure = match Closure::load(ctx, Some(CHUNK_NAME), as_value.as_bytes()) {
                    Ok(closure) => closure,
                    Err(_) => Closure::load(ctx, Some(CHUNK_NAME), source.as_bytes())?,
                };
                Ok(ctx.stash(Executor::start(ctx, closure.into(), ())))
            })
            .map_err(|e| e.to_string())?;
        let limits = DriveLimits {
            max_ops: Some(budget),
            max_heap_bytes: self.max_heap_bytes,
        };
        drive(&mut lua, &executor, limits).map_err(|e| e.to_string())?;
        lua.try_enter(|ctx| {
            let value = ctx.fetch(&executor).take_result::<Value>(ctx);
            let value = value.map_err(didgeridoo::RuntimeError::new)??;
            Ok(to_output(ctx, value))
        })
        .map_err(|e| e.to_string())
    }
}

pub fn default_limits(max_ops: Option<u64>) -> DriveLimits {
    DriveLimits {
        max_ops,
        max_heap_bytes: DEFAULT_MAX_HEAP_BYTES,
    }
}

fn to_output<'gc>(ctx: Context<'gc>, value: Value<'gc>) -> EvalOutput {
    match value {
        Value::Nil => EvalOutput::plain(String::new()),
        Value::Table(table) => {
            let text = match table.get_value(ctx, "text") {
                Value::Nil => String::new(),
                text => text.display().to_string(),
            };
            match table.get_value(ctx, "format") {
                Value::Nil => EvalOutput::detect(text),
                format => EvalOutput {
                    format: format.display().to_string(),
                    text,
                },
            }
        },
        other => EvalOutput::detect(other.display().to_string()),
    }
}

#[cfg(test)]
mod tests;
