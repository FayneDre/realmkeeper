//! `render-config` replaces files inside `configs/` without moving the
//! directory, so a file held open by another program does not stop it, and
//! undo brings the previous files back.

use std::fs;
use std::path::Path;

use rk_engine::install::{ConfigFilePlan, RenderConfigs};
use rk_engine::{
    CancelToken, Engine, EngineError, Operation, Outcome, Step, StepContext, StepFuture,
};

struct Broken;
impl Step<()> for Broken {
    fn id(&self) -> &str {
        "broken"
    }
    fn kind(&self) -> &str {
        "run-tool"
    }
    fn run<'a>(&'a self, _cx: &'a StepContext<'a, ()>) -> StepFuture<'a> {
        Box::pin(async { Err("tool failed".into()) })
    }
}

fn plan(files: &[&str]) -> Vec<ConfigFilePlan> {
    files
        .iter()
        .map(|file| ConfigFilePlan {
            file: (*file).to_owned(),
            dist: format!("{file}.dist"),
            layers: Vec::new(),
        })
        .collect()
}

fn render(dist: &Path, target: &Path, files: &[&str], broken: bool) -> Operation<()> {
    let mut op = Operation::new("modules-test").step(RenderConfigs {
        dist_dir: dist.to_path_buf(),
        target: target.to_path_buf(),
        files: plan(files),
        bindings: None,
        keep_missing: false,
    });
    if broken {
        op.push(Box::new(Broken));
    }
    op
}

fn siblings(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn renders_in_place_and_undoes() {
    let dir = tempfile::tempdir().unwrap();
    let (dist, target) = (
        dir.path().join("bin"),
        dir.path().join("inst").join("configs"),
    );
    fs::create_dir_all(dist.join("modules")).unwrap();
    fs::write(dist.join("world.conf.dist"), "Bots = 500\n").unwrap();
    fs::write(dist.join("modules/keep.conf.dist"), "Keep = 1\n").unwrap();
    fs::write(dist.join("old.conf.dist"), "Old = 1\n").unwrap();
    let engine = Engine::new(dir.path().join("state"));
    let run = |op: Operation<()>| {
        let engine = &engine;
        async move { engine.run(&op, &(), &(), &CancelToken::new()).await }
    };

    let first = ["world.conf", "modules/keep.conf", "old.conf"];
    assert_eq!(
        run(render(&dist, &target, &first, false)).await.unwrap(),
        Outcome::Completed
    );
    assert_eq!(
        fs::read_to_string(target.join("world.conf")).unwrap(),
        "Bots = 500\n"
    );
    assert!(target.join(".rk-rendered/old.conf").is_file());

    // A player reads a config in an editor that keeps it open.
    let held = fs::File::open(target.join("modules/keep.conf")).unwrap();
    fs::write(dist.join("world.conf.dist"), "Bots = 3000\n").unwrap();
    let second = ["world.conf", "modules/keep.conf"];

    let err = run(render(&dist, &target, &second, true))
        .await
        .unwrap_err();
    assert!(
        matches!(&err, EngineError::StepFailed { step, rollback: None, .. } if step == "broken"),
        "{err:?}"
    );
    assert_eq!(
        fs::read_to_string(target.join("world.conf")).unwrap(),
        "Bots = 500\n"
    );
    assert!(
        target.join("old.conf").is_file(),
        "undo puts removed files back"
    );
    assert_eq!(siblings(&dir.path().join("inst")), ["configs"]);

    assert_eq!(
        run(render(&dist, &target, &second, false)).await.unwrap(),
        Outcome::Completed
    );
    assert_eq!(
        fs::read_to_string(target.join("world.conf")).unwrap(),
        "Bots = 3000\n"
    );
    assert!(
        !target.join("old.conf").exists(),
        "files no longer rendered go"
    );
    assert!(!target.join(".rk-rendered/old.conf").exists());
    assert_eq!(siblings(&dir.path().join("inst")), ["configs"]);
    drop(held);
}

/// What 0.3.8 left when renaming `configs/` failed and so did its undo:
/// the sealed new folder and the owner marker of that execution.
#[tokio::test]
async fn leftovers_of_the_folder_swap_are_cleaned() {
    let dir = tempfile::tempdir().unwrap();
    let (dist, inst) = (dir.path().join("bin"), dir.path().join("inst"));
    let target = inst.join("configs");
    fs::create_dir_all(&dist).unwrap();
    fs::create_dir_all(inst.join("configs.rk-ready")).unwrap();
    fs::create_dir_all(&target).unwrap();
    fs::write(dist.join("world.conf.dist"), "Bots = 3000\n").unwrap();
    fs::write(target.join("world.conf"), "Bots = 500\n").unwrap();
    fs::write(inst.join("configs.rk-ready/world.conf"), "Bots = 3000\n").unwrap();
    fs::write(inst.join("configs.rk-owner"), "an-older-run").unwrap();

    let engine = Engine::new(dir.path().join("state"));
    let op = render(&dist, &target, &["world.conf"], false);
    let outcome = engine.run(&op, &(), &(), &CancelToken::new()).await;
    assert_eq!(outcome.unwrap(), Outcome::Completed);
    assert_eq!(
        fs::read_to_string(target.join("world.conf")).unwrap(),
        "Bots = 3000\n"
    );
    assert_eq!(siblings(&inst), ["configs"]);
}
