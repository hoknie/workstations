use super::target::allowed;
use crate::portal::Actor;
use authorization::{Action, AuthorizationRule, AuthorizationTarget, decide};
use serde_json::{Value, json};
use std::{
    hint::black_box,
    time::{Duration, Instant},
};
use workspaces::{RunMode, Workspace};

const SERVICES: usize = 100;
const RULES: usize = 64;

// Calibrate the batch size once. Time only the operation and dropping its
// result. Mutable status documents are prepared outside each timed batch.
fn measure<T>(name: &str, prepare: impl Fn() -> T, mut run: impl FnMut(T)) {
    let batch = |count: usize, run: &mut dyn FnMut(T)| {
        let inputs = (0..count).map(|_| prepare()).collect::<Vec<_>>();
        let start = Instant::now();
        for input in inputs {
            run(black_box(input));
        }
        start.elapsed()
    };
    let mut count = 1;
    while batch(count, &mut run) < Duration::from_millis(8) && count < 65536 {
        count *= 2;
    }
    let mut samples = (0..11)
        .map(|_| batch(count, &mut run).as_nanos() as f64 / count as f64)
        .collect::<Vec<_>>();
    samples.sort_by(f64::total_cmp);
    println!(
        "BENCH {name} {:.2} {:.2} {:.2}",
        samples[5], samples[2], samples[8]
    );
}

fn rules() -> Vec<AuthorizationRule> {
    let mut rules = vec![
        AuthorizationRule::decode(
            &json!({"workspace":"lab","allow":["view","start","stop","logs"]}),
        )
        .unwrap(),
    ];
    for i in 1..RULES {
        let denied = if i.is_multiple_of(4) {
            Action::View
        } else {
            Action::Stop
        };
        rules.push(
            AuthorizationRule::decode(&json!({
                "workspace": "lab", "resource": format!("svc{i}"), "deny": [denied]
            }))
            .unwrap(),
        );
    }
    rules
}

fn fixture() -> Value {
    let mut doc = json!({
        "version": 1,
        "scopes": {
            "default": "local",
            "registry": {"local": {"type": "local", "read_only": false}}
        },
        "services": {}
    });
    for i in 0..SERVICES {
        let name = format!("svc{i}");
        doc["services"][&name] = json!({"control":{"local":{"run":"true","read_only":false}}});
        if i > 0 {
            doc["services"][&name]["dependencies"] = json!([format!("svc{}", i - 1)]);
        }
    }
    doc
}

fn status() -> Value {
    let rows = (0..SERVICES)
        .map(|i| {
            json!({
                "name": format!("svc{i}"),
                "allowed": ["start", "stop", "logs"],
                "control": "local",
                "dependencies": ["svc4"],
                "state": "running"
            })
        })
        .collect::<Vec<_>>();
    json!({"profile":"dev","services":rows})
}

pub(crate) fn run() {
    let rules = rules();
    let actor = Actor::with_rules(rules.clone());
    let target = AuthorizationTarget {
        workspace: "lab",
        profile: "dev",
        resource: "svc7",
    };
    let view = Action::View.as_ref();
    assert!(allowed(&actor, target, view));
    assert!(!allowed(&actor, target, Action::Stop.as_ref()));
    measure(
        "decision",
        || (),
        |()| {
            black_box(decide(
                black_box(&rules),
                black_box(target),
                black_box(view),
            ));
        },
    );
    measure(
        "view",
        || (),
        |()| {
            black_box(allowed(
                black_box(&actor),
                black_box(target),
                black_box(view),
            ));
        },
    );
    for legacy in [false, true] {
        let mut data = status();
        if legacy {
            data["profile"] = Value::Null;
        }
        let mut projected = data.clone();
        actor
            .project_workspace("lab", &mut projected, legacy)
            .unwrap();
        assert_eq!(projected["services"].as_array().unwrap().len(), 85);
        measure(
            if legacy { "legacy" } else { "projection" },
            || data.clone(),
            |mut input| {
                actor.project_workspace("lab", &mut input, legacy).unwrap();
                black_box(input);
            },
        );
    }
    let doc = fixture();
    let resolve = || Workspace::resolve(black_box(&doc), "", RunMode::Development).unwrap();
    assert_eq!(resolve().resources.len(), SERVICES);
    measure(
        "workspace",
        || (),
        |()| {
            black_box(resolve());
        },
    );
}
