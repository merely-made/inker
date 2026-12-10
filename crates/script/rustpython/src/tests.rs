// Copyright 2026 Mark Alan Boykin
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
// SPDX-License-Identifier: MPL-2.0

//! script-didge's value-engine tests, translated to Python, plus the cases
//! Python's containers, exceptions and shared interpreter add.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;

#[global_allocator]
static ALLOC: CountingAlloc<std::alloc::System> = CountingAlloc(std::alloc::System);

fn engine() -> PyValueEngine {
    PyValueEngine::new()
}

fn run(source: &str) -> Result<ScriptValue, ValueError> {
    engine().eval(source, Budget::Steps(100_000))
}

fn float(value: &ScriptValue) -> f64 {
    value.as_float().expect("a number")
}

fn text(value: &str) -> ScriptValue {
    ScriptValue::Str(value.into())
}

fn constant(value: ScriptValue) -> HostFunction {
    Arc::new(move |_: &[ScriptValue]| Ok(value.clone()))
}

#[test]
fn scalars_and_containers_cross_both_ways() {
    let mut e = engine();
    let value = ScriptValue::Map(BTreeMap::from([
        ("flag".to_string(), ScriptValue::Bool(true)),
        ("count".to_string(), ScriptValue::Int(3)),
        ("ratio".to_string(), ScriptValue::Float(0.5)),
        ("name".to_string(), text("node")),
        ("none".to_string(), ScriptValue::Unit),
        (
            "ids".to_string(),
            ScriptValue::List(vec![ScriptValue::Int(1), ScriptValue::Unit]),
        ),
    ]));
    e.set_global("input", value.clone()).unwrap();
    assert_eq!(e.eval("input", Budget::Steps(1000)), Ok(value));
    assert_eq!(
        e.eval("input['count'] + input['ids'][0]", Budget::Steps(1000)),
        Ok(ScriptValue::Int(4))
    );
}

#[test]
fn strings_compare_and_join() {
    assert_eq!(
        run("a = 'no' + 'de'\na == 'node'"),
        Ok(ScriptValue::Bool(true))
    );
    assert_eq!(run("f'n={3} {True}'"), Ok(text("n=3 True")));
}

#[test]
fn a_script_returns_a_map_in_key_order() {
    let ScriptValue::Map(entries) = run("{'b': 2, 'a': 1}").unwrap() else {
        panic!("a map")
    };
    assert_eq!(entries.keys().collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn the_sandbox_has_no_imports_and_no_way_out() {
    for source in [
        "import sys",
        "import builtins",
        "from sys import modules",
        "import math",
        "import os",
        "__import__('sys')",
        "open('x')",
        "print(1)",
        "input()",
        "eval('1')",
        "exec('x = 1')",
        "compile('1', 'x', 'eval')",
    ] {
        assert!(
            matches!(run(source), Err(ValueError::Script(_))),
            "{source}"
        );
    }
    // Operators and the plain builtins are there.
    assert_eq!(
        run("abs(-3) + max(1, 2) + round(2.6)"),
        Ok(ScriptValue::Int(8))
    );
    assert_eq!(
        run("sorted([3, 1, 2])"),
        Ok(ScriptValue::List([1, 2, 3].map(ScriptValue::Int).to_vec()))
    );
}

#[test]
fn a_host_function_sees_neutral_values_and_may_refuse() {
    let mut e = engine();
    e.register(
        "kind",
        1,
        Arc::new(|args: &[ScriptValue]| Ok(ScriptValue::Str(args[0].kind().into()))),
    )
    .unwrap();
    e.register(
        "refuse",
        0,
        Arc::new(|_: &[ScriptValue]| Err("not for you".to_string())),
    )
    .unwrap();
    assert_eq!(
        e.eval(
            "[kind(1), kind(1.5), kind('s'), kind([]), kind({'a': 1}), kind(None), kind((1,))]",
            Budget::Steps(1000)
        ),
        Ok(ScriptValue::List(
            ["int", "float", "string", "list", "map", "unit", "list"]
                .map(text)
                .to_vec()
        ))
    );
    assert_eq!(
        e.eval("refuse()", Budget::Steps(1000)),
        Err(ValueError::Host("not for you".into()))
    );
    // Still the host's after the script catches and raises it again.
    assert_eq!(
        e.eval(
            "try:\n    refuse()\nexcept Exception as err:\n    raise err",
            Budget::Steps(1000)
        ),
        Err(ValueError::Host("not for you".into()))
    );
    // Caught and dropped, it is the script's business.
    assert_eq!(
        e.eval(
            "ok = True\ntry:\n    refuse()\nexcept Exception:\n    ok = False\nok",
            Budget::Steps(1000)
        ),
        Ok(ScriptValue::Bool(false))
    );
    // A different error raised after catching one is the script's own.
    assert!(matches!(
        e.eval("try:\n    refuse()\nexcept Exception:\n    1 / 0", Budget::Steps(1000)),
        Err(ValueError::Script(m)) if m.contains("ZeroDivisionError")
    ));
}

#[test]
fn a_host_call_leaves_the_callers_list_alone() {
    let mut e = engine();
    e.register(
        "first",
        1,
        Arc::new(|args: &[ScriptValue]| match &args[0] {
            ScriptValue::List(items) => Ok(items[0].clone()),
            other => Err(other.kind().to_string()),
        }),
    )
    .unwrap();
    assert_eq!(
        e.eval("a = [7, 8]\nf = first(a)\n[f, len(a)]", Budget::Steps(1000)),
        Ok(ScriptValue::List(vec![
            ScriptValue::Int(7),
            ScriptValue::Int(2)
        ]))
    );
}

#[test]
fn a_call_with_the_wrong_number_of_arguments_is_a_script_error() {
    let mut e = engine();
    e.register("two", 2, constant(ScriptValue::Unit)).unwrap();
    for source in ["two()", "two(1)", "two(1, 2, 3)", "two(1, b=2)"] {
        assert!(
            matches!(
                e.eval(source, Budget::Steps(1000)),
                Err(ValueError::Script(_))
            ),
            "{source}"
        );
    }
    assert_eq!(
        e.eval("two(1, 2)", Budget::Steps(1000)),
        Ok(ScriptValue::Unit)
    );
}

#[test]
fn a_runaway_is_a_budget_error_and_the_engine_survives() {
    let mut e = engine();
    assert_eq!(
        e.eval("i = 0\nwhile True:\n    i += 1", Budget::Steps(10_000)),
        Err(ValueError::Budget)
    );
    assert_eq!(
        e.eval("1 + 1", Budget::Steps(1000)),
        Ok(ScriptValue::Int(2))
    );
}

#[test]
fn a_script_cannot_catch_its_way_past_the_budget() {
    let looping = "while True:\n    try:\n        while True:\n            pass\n    except BaseException:\n        pass";
    assert_eq!(
        engine().eval(looping, Budget::Steps(10_000)),
        Err(ValueError::Budget)
    );
    let finally = "try:\n    while True:\n        pass\nfinally:\n    while True:\n        pass";
    assert_eq!(
        engine().eval(finally, Budget::Steps(10_000)),
        Err(ValueError::Budget)
    );
}

#[test]
fn an_empty_budget_runs_nothing_and_unbounded_runs_to_the_end() {
    let mut e = engine();
    assert_eq!(e.eval("1", Budget::Steps(0)), Err(ValueError::Budget));
    assert_eq!(
        e.eval(
            "s = 0\nfor i in range(50000):\n    s += 1\ns",
            Budget::Unbounded
        ),
        Ok(ScriptValue::Int(50_000))
    );
}

#[test]
fn each_eval_gets_a_fresh_state_over_the_globals() {
    let mut e = engine();
    e.set_global("g", ScriptValue::Int(1)).unwrap();
    assert_eq!(
        e.eval("x = 5\ng = 9\nx + g", Budget::Steps(1000)),
        Ok(ScriptValue::Int(14))
    );
    // An unknown name is an error in Python (Lua reads it as nil).
    assert!(
        matches!(e.eval("x", Budget::Steps(1000)), Err(ValueError::Script(m)) if m.contains("NameError"))
    );
    assert_eq!(e.eval("g", Budget::Steps(1000)), Ok(ScriptValue::Int(1)));
    // A builtin the script replaced or deleted is back next time.
    assert_eq!(
        e.eval(
            "__builtins__['abs'] = None
del __builtins__['len']
1",
            Budget::Steps(1000)
        ),
        Ok(ScriptValue::Int(1))
    );
    assert_eq!(
        e.eval("abs(-1) + len([1])", Budget::Steps(1000)),
        Ok(ScriptValue::Int(2))
    );
    e.set_global("g", ScriptValue::Int(2)).unwrap();
    assert_eq!(e.eval("g", Budget::Steps(1000)), Ok(ScriptValue::Int(2)));
}

#[test]
fn a_name_registered_twice_is_refused() {
    let mut e = engine();
    let f = constant(ScriptValue::Unit);
    e.register("once", 0, f.clone()).unwrap();
    assert!(matches!(
        e.register("once", 0, f.clone()),
        Err(ValueError::Host(_))
    ));
    assert!(matches!(
        e.register("once", 2, f.clone()),
        Err(ValueError::Host(_))
    ));
    e.set_global("data", ScriptValue::Int(1)).unwrap();
    assert!(matches!(e.register("data", 0, f), Err(ValueError::Host(_))));
    assert!(matches!(
        e.set_global("once", ScriptValue::Int(1)),
        Err(ValueError::Host(_))
    ));
}

#[test]
fn names_must_be_identifiers() {
    let mut e = engine();
    for bad in ["", "1a", "a b", "a-b", "é", "def", "None", "lambda"] {
        assert!(e.set_global(bad, ScriptValue::Unit).is_err(), "{bad:?}");
        assert!(
            e.register(bad, 0, constant(ScriptValue::Unit)).is_err(),
            "{bad:?}"
        );
    }
    // Soft keywords are ordinary names.
    assert!(e.set_global("match", ScriptValue::Unit).is_ok());
}

#[test]
fn failures_are_told_apart() {
    assert!(matches!(
        run("this is not python @@@"),
        Err(ValueError::Script(_))
    ));
    assert!(
        matches!(run("raise ValueError('boom')"), Err(ValueError::Script(m)) if m.contains("boom"))
    );
    assert!(matches!(run("lambda: 1"), Err(ValueError::Value(_))));
    assert!(matches!(run("{1: 'a'}"), Err(ValueError::Value(_))));
    assert!(matches!(run("{1, 2}"), Err(ValueError::Value(_))));
    assert!(matches!(run("2 ** 64"), Err(ValueError::Value(_))));
    assert!(matches!(
        run("t = {}\nt['age'] > 2.0"),
        Err(ValueError::Script(_))
    ));
}

#[test]
fn nesting_past_the_cap_is_refused_in_both_directions() {
    let mut deep = ScriptValue::Int(0);
    for _ in 0..100 {
        deep = ScriptValue::List(vec![deep]);
    }
    let mut e = engine();
    assert!(matches!(
        e.set_global("deep", deep),
        Err(ValueError::Value(_))
    ));
    assert!(matches!(
        run("a = []\nfor i in range(100):\n    a = [a]\na"),
        Err(ValueError::Value(_))
    ));
}

#[test]
fn non_finite_floats_cross_unchanged() {
    let ScriptValue::List(items) = run("[float('inf'), float('-inf'), float('nan')]").unwrap()
    else {
        panic!("a list")
    };
    assert_eq!(float(&items[0]), f64::INFINITY);
    assert_eq!(float(&items[1]), f64::NEG_INFINITY);
    assert!(float(&items[2]).is_nan());
}

#[test]
fn recursion_is_capped() {
    assert!(run("def f(n):\n    return 1 + f(n + 1)\nf(0)").is_err());
    assert!(
        engine()
            .eval(
                "def f(n):\n    return 1 + f(n + 1)\nf(0)",
                Budget::Unbounded
            )
            .is_err()
    );
}

#[test]
fn it_is_usable_behind_a_trait_object() {
    let mut e: Box<dyn ValueEngine> = Box::new(engine());
    e.set_global("a", ScriptValue::Int(20)).unwrap();
    assert_eq!(
        e.eval("a + 22", Budget::Steps(1000)),
        Ok(ScriptValue::Int(42))
    );
}

#[test]
fn the_engine_is_send() {
    fn assert_send<T: Send>() {}
    assert_send::<PyValueEngine>();
}

#[test]
fn lists_tuples_and_dicts_by_their_shape() {
    assert_eq!(run("[]"), Ok(ScriptValue::List(vec![])));
    assert_eq!(
        run("(10, 20)"),
        Ok(ScriptValue::List([10, 20].map(ScriptValue::Int).to_vec()))
    );
    assert_eq!(run("{}"), Ok(ScriptValue::Map(BTreeMap::new())));
    assert_eq!(run("True"), Ok(ScriptValue::Bool(true)));
    assert_eq!(run("x = 1"), Ok(ScriptValue::Unit));
}

#[test]
fn a_list_holding_itself_is_refused_not_looped() {
    assert!(matches!(
        run("t = []\nt.append(t)\nt"),
        Err(ValueError::Value(_))
    ));
    assert!(matches!(
        run("t = [1]\nfor i in range(60):\n    t = [t, t]\nt"),
        Err(ValueError::Value(_))
    ));
}

#[test]
fn a_string_that_is_not_utf8_is_refused() {
    assert!(matches!(run("'\\udc80'"), Err(ValueError::Value(_))));
}

#[test]
fn a_host_function_returning_a_value_the_boundary_refuses_is_a_value_error() {
    let mut deep = ScriptValue::Int(0);
    for _ in 0..100 {
        deep = ScriptValue::List(vec![deep]);
    }
    let mut e = engine();
    e.register("bad", 0, constant(deep)).unwrap();
    assert!(matches!(
        e.eval("bad()", Budget::Steps(1000)),
        Err(ValueError::Value(_))
    ));
}

#[test]
fn integers_at_the_edges_cross() {
    assert_eq!(
        run("-9223372036854775807 - 1"),
        Ok(ScriptValue::Int(i64::MIN))
    );
    assert_eq!(run("9223372036854775807"), Ok(ScriptValue::Int(i64::MAX)));
    let mut e = engine();
    e.set_global("m", ScriptValue::Int(i64::MIN)).unwrap();
    assert_eq!(
        e.eval("m - 1 < m", Budget::Steps(1000)),
        Ok(ScriptValue::Bool(true))
    );
}

const GROWTH: &str = "t = []
while True:
    t.append([])";
const BIG_BUT_FINITE: &str = "t = [[] for i in range(400000)]
len(t)";

#[test]
fn a_growing_list_is_refused_for_heap_even_when_unbounded() {
    assert!(engine().heap_enforced());
    for budget in [Budget::Unbounded, Budget::Steps(100_000_000)] {
        assert_eq!(
            engine().eval(GROWTH, budget),
            Err(ValueError::Heap {
                max_bytes: DEFAULT_MAX_HEAP_BYTES
            })
        );
    }
}

#[test]
fn a_script_cannot_catch_its_way_past_the_heap_ceiling() {
    let catching = "t = []
while True:
    try:
        t.append([0] * 1000)
    except BaseException:
        pass";
    assert_eq!(
        engine().eval(catching, Budget::Unbounded),
        Err(ValueError::Heap {
            max_bytes: DEFAULT_MAX_HEAP_BYTES
        })
    );
}

#[test]
fn a_host_heap_ceiling_lets_a_big_script_finish() {
    assert_eq!(engine().max_heap_bytes(), DEFAULT_MAX_HEAP_BYTES);
    assert!(engine().eval(BIG_BUT_FINITE, Budget::Unbounded).is_err());
    let mut roomy = PyValueEngine::new().with_max_heap_bytes(DEFAULT_MAX_HEAP_BYTES * 16);
    assert_eq!(
        roomy.eval(BIG_BUT_FINITE, Budget::Unbounded),
        Ok(ScriptValue::Int(400_000))
    );
    // The engine is reusable after a trip.
    let mut e = engine();
    assert!(e.eval(GROWTH, Budget::Unbounded).is_err());
    assert_eq!(e.eval("1 + 1", Budget::Unbounded), Ok(ScriptValue::Int(2)));
}

#[test]
fn both_isolations_give_the_same_answers() {
    for isolation in [Isolation::PerThread, Isolation::Fresh] {
        let mut e = PyValueEngine::new().with_isolation(isolation);
        assert_eq!(e.isolation(), isolation);
        e.set_global("a", ScriptValue::Int(20)).unwrap();
        assert_eq!(
            e.eval("a + 22", Budget::Steps(1000)),
            Ok(ScriptValue::Int(42))
        );
        assert!(matches!(
            e.eval("import sys", Budget::Steps(1000)),
            Err(ValueError::Script(_))
        ));
        assert_eq!(
            e.eval(
                "while True:
    pass",
                Budget::Steps(1000)
            ),
            Err(ValueError::Budget)
        );
        assert_eq!(e.eval("b = 1", Budget::Steps(1000)), Ok(ScriptValue::Unit));
        assert!(e.eval("b", Budget::Steps(1000)).is_err(), "{isolation:?}");
    }
}

#[test]
fn a_host_function_may_eval_on_the_same_thread() {
    let mut e = engine();
    e.register(
        "inner",
        1,
        Arc::new(|args: &[ScriptValue]| {
            let ScriptValue::Str(source) = &args[0] else {
                return Err("a string".into());
            };
            engine()
                .eval(source, Budget::Steps(1000))
                .map_err(|e| e.to_string())
        }),
    )
    .unwrap();
    assert_eq!(
        e.eval("inner('2 * 21') + 0", Budget::Steps(1000)),
        Ok(ScriptValue::Int(42))
    );
}

#[test]
fn a_ceiling_without_the_allocator_would_be_refused() {
    // The allocator is installed here, so the explicit ceiling is enforced.
    let mut e = PyValueEngine::new().with_max_heap_bytes(1 << 20);
    assert!(e.heap_enforced());
    assert_eq!(
        e.eval("len([0] * 1000)", Budget::Unbounded),
        Ok(ScriptValue::Int(1000))
    );
}
