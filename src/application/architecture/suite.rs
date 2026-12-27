use super::audit::Audit;
use std::{fs, path::Path};

fn scan(root: &Path, directory: &Path, audit: &mut Audit) {
    let mut count = 0;
    for item in fs::read_dir(directory).unwrap() {
        let path = item.unwrap().path();
        if path.is_dir() {
            scan(root, &path, audit);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            count += 1;
            let relative = path.strip_prefix(root).unwrap().to_str().unwrap();
            audit.inspect(relative, &fs::read_to_string(&path).unwrap());
        }
    }
    if count > 12 {
        audit
            .failures
            .push(format!("{} has {count} Rust files", directory.display()));
    }
}

#[test]
fn rust_architecture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut audit = Audit::default();
    for tree in ["src", "tests", "assets"] {
        scan(root, &root.join(tree), &mut audit)
    }
    audit.failures.extend(audit.dependencies.failures());
    audit.failures.sort();
    assert!(audit.failures.is_empty(), "{}", audit.failures.join("\n"));
}

#[test]
fn forbidden_edges_and_cycles_are_detected() {
    for (file, input) in [
        (
            "src/libs/sample/src/rule.rs",
            "use std::{fs as disk, path::Path};",
        ),
        (
            "src/libs/sample/src/rule.rs",
            "fn read(){std::process::exit(0)}",
        ),
        (
            "src/application/cases/order.rs",
            "use crate::{handlers::Input, cases::process};",
        ),
    ] {
        let mut audit = Audit::default();
        audit.inspect(file, input);
        assert!(!audit.dependencies.failures().is_empty(), "{input}");
    }
    let mut audit = Audit::default();
    audit.inspect(
        "src/application/kernel/router.rs",
        "use crate::handlers::run;",
    );
    audit.inspect(
        "src/application/handlers/request.rs",
        "use crate::kernel::App;",
    );
    assert_eq!(audit.dependencies.failures().len(), 2);
}

#[test]
fn syntax_rules_reject_violations() {
    for (file, input) in [
        ("mod.rs", "pub const LIMIT:usize=10;"),
        ("types.rs", "struct First; enum Second{}"),
        ("types.rs", "struct First; fn unrelated(){}"),
        ("input.rs", "struct Input(u8,u8,u8,u8,u8,u8,u8,u8);"),
        ("case.rs", "async fn run(a:A,b:B,c:C,d:D){}"),
        (
            "case.rs",
            "impl Service{fn run(&self,a:A,b:B,c:C,d:D,e:E){}}",
        ),
    ] {
        let mut audit = Audit::default();
        audit.inspect(&format!("sample/{file}"), input);
        assert!(!audit.failures.is_empty(), "{input}");
    }
    let mut audit = Audit::default();
    audit.inspect("sample/long.rs", &"fn task(){}\n".repeat(301));
    assert!(!audit.failures.is_empty());
}

#[test]
fn function_length_is_checked_independently_of_file_size() {
    let mut audit = Audit::default();
    let body = format!("fn process(){{{} }}", "\n".repeat(300));
    audit.inspect("sample/process.rs", &body);
    assert!(
        audit
            .failures
            .iter()
            .any(|reason| reason.contains("process exceeds"))
    );
}

#[test]
fn history_cannot_depend_on_its_operation_producer() {
    let mut audit = Audit::default();
    audit.inspect(
        "src/application/portal/operations/runner.rs",
        "use crate::portal::history;",
    );
    audit.inspect(
        "src/application/portal/records/history.rs",
        "use super::super::operations;",
    );
    assert_eq!(audit.dependencies.failures().len(), 2);
}

#[test]
fn tuple_parameters_cannot_hide_independent_inputs() {
    for example in [
        "fn run((x,y):(u8,u8)){}",
        "fn run(pair:(u8,u8)){}",
        "impl Service{fn run(&self,pair:&(A,B)) {}}",
        "trait Api{fn send(pair:Option<(A,B)>);}",
        "type Input=Pair;type Pair=(A,B);fn send(input:Input){}",
        "fn run((x,y):ExternalPair){}",
    ] {
        let mut audit = Audit::default();
        audit.inspect("sample/input.rs", example);
        assert!(
            audit
                .failures
                .iter()
                .any(|reason| reason.contains("tuple parameter")),
            "{example}"
        );
    }
    let mut audit = Audit::default();
    audit.inspect(
        "sample/records.rs",
        "fn records(rows:&[(String,u64)]) -> (usize,usize){(rows.len(),0)}",
    );
    assert!(audit.failures.is_empty());
}
