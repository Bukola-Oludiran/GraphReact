//! The plans of the second slice's real runs, as they stand in
//! `experiments/slice-2`: what each states is held to what was ruled.
//!
//! No model is called, no container is run and no store is opened. A
//! plan here is read as the runner reads it, and no more is done with
//! it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use graphreact_lab::{
    Answers, ArmSpec, CallerSpec, ComparePlan, Experiment, HandedInAs, MoreRoom, Plan, PromptSpec,
    Prompts, ReadsChoice, ReadsVerdict, RecordedOf, RejudgePlan, ReviewerPromptSpec, Room,
    SolverSpec, StructureSpec, TaskSet,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

fn experiments() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../experiments")
}

fn json_of(path: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

fn plan(name: &str) -> Plan {
    Plan::load(&experiments().join("slice-2").join(name).join("plan.json")).unwrap()
}

/// Every role's prompt as it was proposed.
#[derive(serde::Deserialize)]
struct Proposed {
    prompt: PromptSpec,
    prompts: Prompts,
    reviewer_b: ReviewerPromptSpec,
}

fn proposed() -> Proposed {
    serde_json::from_slice(&std::fs::read(experiments().join("slice-2/prompts.json")).unwrap())
        .unwrap()
}

/// The three models of the runs, each with the store stage 2 recorded
/// it alone in.
const MODELS: [(&str, &str); 3] = [
    ("qwen3.5:2b-q4_K_M", "model-1-qwen3.5-2b-q4-K-M"),
    (
        "hf.co/ggml-org/SmolLM3-3B-GGUF:Q4_K_M",
        "model-3-hf.co-ggml-org-SmolLM3-3B-GGUF-Q4-K-M",
    ),
    ("phi4-mini:3.8b-q4_K_M", "model-4-phi4-mini-3.8b-q4-K-M"),
];

/// The store each of the two solo runs of 3 December keeps the first
/// model alone in, and the name of the first of them: the one nodes are
/// added to.
const SOLO_STORE: &str = "model-0-qwen3.5-2b-q4-K-M";
const SOLO_BASELINE: &str = "slice-2-solo-1";

/// The solo run of 3 December of the other two models, each alone, and
/// the store it keeps each in: what nodes are added to for them.
const SOLO_OF_THE_OTHER_TWO: &str = "slice-2-solo-smol-phi";
const SOLO_STORES_OF_THE_OTHER_TWO: [&str; 2] = [
    "model-0-hf.co-ggml-org-SmolLM3-3B-GGUF-Q4-K-M",
    "model-1-phi4-mini-3.8b-q4-K-M",
];

/// The version of Ollama every run from the ruling of 3 December on is
/// made under, and no other.
const SERVER: &str = "0.40.19";

/// Run A's two plans, which were run before a plan had to name the
/// server's version, and stand as they were run.
const RUN_BEFORE_THE_VERSION_WAS_NAMED: [&str; 2] = ["a-replay", "a-scratch"];

const EVERY_PLAN: [&str; 24] = [
    "a-replay",
    "a-scratch",
    "solo-1",
    "solo-2",
    "solo-smol-phi",
    "solo-smol-phi-2",
    "b-reviewer-a-qwen",
    "b-reviewer-b-qwen",
    "b-gate-qwen",
    "b-reviewer-a",
    "b-reviewer-b",
    "b-gate",
    "b-plan-qwen",
    "b-plan-smol",
    "b-plan-phi",
    "think-qwen",
    "think-smol",
    "c-three-gate",
    "c-three-select-qwen",
    "c-three-select-smol",
    "c-three-select-phi",
    "c-phi-reviews-qwen",
    "c-phi-reviews-smol",
    "c-three-gate-stripped",
];

/// Run B's arms, by the plan each was run under: the three models
/// alone, and each of them under plan-then-code, reviewer A, reviewer B
/// and the gate.
const ARMS_OF_RUN_B: [&str; 11] = [
    "solo-1",
    "solo-smol-phi",
    "b-plan-qwen",
    "b-plan-smol",
    "b-plan-phi",
    "b-reviewer-a-qwen",
    "b-reviewer-a",
    "b-reviewer-b-qwen",
    "b-reviewer-b",
    "b-gate-qwen",
    "b-gate",
];

fn judging(name: &str) -> RejudgePlan {
    RejudgePlan::load(&experiments().join("slice-2").join(name).join("plan.json")).unwrap()
}

fn comparison(name: &str) -> ComparePlan {
    ComparePlan::load(&experiments().join("slice-2").join(name).join("plan.json")).unwrap()
}

/// The plan whose `out` a results file is in, by its directory's name.
fn plan_of(results: &Path) -> String {
    assert!(
        results.ends_with("out/results.json"),
        "{}",
        results.display()
    );
    let dir = results.parent().unwrap().parent().unwrap();
    dir.file_name().unwrap().to_str().unwrap().to_owned()
}

/// The three recorded solo stores, one of each family, in stage 2's
/// order.
fn the_three_recorded() -> Vec<RecordedOf> {
    [
        (SOLO_BASELINE, SOLO_STORE),
        (SOLO_OF_THE_OTHER_TWO, SOLO_STORES_OF_THE_OTHER_TWO[0]),
        (SOLO_OF_THE_OTHER_TWO, SOLO_STORES_OF_THE_OTHER_TWO[1]),
    ]
    .into_iter()
    .map(|(experiment, store)| RecordedOf {
        experiment: experiment.to_owned(),
        store: store.to_owned(),
        left_out: false,
    })
    .collect()
}

/// The names of every task of a plan's sets, before any is left out.
fn tasks_of(plan: &Plan) -> Vec<String> {
    let mut names: Vec<String> = plan
        .task_sets
        .iter()
        .flat_map(|dir| TaskSet::load(dir).unwrap().tasks)
        .map(|task| task.name)
        .collect();
    names.sort();
    names
}

#[test]
fn every_plan_asks_as_stage_2_did_over_the_331_tasks_under_the_stricter_tests() {
    let stage_2 = Plan::load(&experiments().join("stage-2-screening/plan.json")).unwrap();
    let proposed = proposed();
    // The solver's prompt as proposed is stage 2's, word for word.
    assert_eq!(proposed.prompt, stage_2.prompt);
    for name in EVERY_PLAN {
        let plan = plan(name);
        // What stage 2's solver was asked, and how: the prompt, every
        // setting, temperature nought among them, one call in flight
        // and the same offset. So what was recorded can be reused, and
        // what is run from scratch is run as the recording was.
        assert_eq!(plan.prompt, stage_2.prompt, "{name}");
        assert_eq!(plan.settings, stage_2.settings, "{name}");
        assert!(plan.settings.temperature == 0.0, "{name}");
        assert_eq!(plan.settings.reasoning_effort, "none", "{name}");
        assert_eq!(
            (
                plan.attempts,
                plan.in_flight,
                plan.offset,
                plan.call_limit_ms
            ),
            (
                stage_2.attempts,
                stage_2.in_flight,
                stage_2.offset,
                stage_2.call_limit_ms
            ),
            "{name}"
        );
        assert_eq!(plan.first_tasks, None, "{name}");
        // The two stricter sets: 163 tasks and 168.
        let tasks = tasks_of(&plan);
        let of = |set: &str| tasks.iter().filter(|task| task.starts_with(set)).count();
        assert_eq!(
            (tasks.len(), of("humaneval-plus/"), of("mbpp-plus/")),
            (331, 163, 168),
            "{name}"
        );
        // Each model is one of the three, as stage 2 named it, digest
        // and all.
        for model in &plan.models {
            let recorded = stage_2
                .models
                .iter()
                .find(|recorded| recorded.name == model.name)
                .unwrap_or_else(|| panic!("{name}: {}", model.name));
            assert!(MODELS.iter().any(|(known, _)| *known == model.name));
            assert_eq!(model.digest, recorded.digest, "{name}");
            assert_eq!(model.base_url, recorded.base_url, "{name}");
            // And each is asked of an Ollama server of the one version
            // named, so the runner makes no call under another. The two
            // plans run before that was ruled name none, and so can
            // have no call made for them again.
            assert_eq!(model.runtime, "ollama", "{name}");
            let named = if RUN_BEFORE_THE_VERSION_WAS_NAMED.contains(&name) {
                None
            } else {
                Some(SERVER)
            };
            assert_eq!(model.runtime_version.as_deref(), named, "{name}");
        }
    }
}

#[test]
fn solo_is_run_from_scratch_twice_and_the_two_plans_differ_in_their_names_alone() {
    let stage_2 = Plan::load(&experiments().join("stage-2-screening/plan.json")).unwrap();
    let (first, second) = (plan("solo-1"), plan("solo-2"));
    assert_eq!(first.name, SOLO_BASELINE);
    assert_eq!(second.name, "slice-2-solo-2");
    // A plan's sets are read from beside its own file, so the two name
    // them by two paths: the tasks are the same.
    assert_eq!(tasks_of(&first), tasks_of(&second));
    let mut renamed = second.clone();
    renamed.name.clone_from(&first.name);
    renamed.task_sets.clone_from(&first.task_sets);
    assert_eq!(renamed, first);
    // The one model alone, as stage 2 ran each of its six: no structure
    // stated, no role beside the solver, nothing recorded reused, and
    // every call made once.
    assert_eq!(first.experiment, stage_2.experiment);
    assert_eq!(
        first.experiment,
        Experiment::EachModelAlone {
            same_offset_again: false
        }
    );
    assert_eq!(first.models.len(), 1);
    assert_eq!(first.models[0].name, MODELS[0].0);
    assert_eq!(first.structure, None);
    assert_eq!(first.prompts, Prompts::default());
    assert_eq!(first.more_room, None);
    assert_eq!(first.only_tasks, None);
    assert!(first.recorded_as.is_empty());
    // The store such a plan keeps its first model in is the one the
    // plans that add nodes to it name.
    assert!(SOLO_STORE.starts_with("model-0-"));
    assert_eq!(
        SOLO_STORE.trim_start_matches("model-0-"),
        MODELS[0].1.trim_start_matches("model-1-")
    );
    // And it is the one store each of the two runs made, by its own
    // manifest, under the version of the server the plans name.
    for run in ["solo-1", "solo-2"] {
        let manifest = json_of(&experiments().join(format!("slice-2/{run}/out/manifest.json")));
        let stores: Vec<&str> = manifest["stores"]
            .as_array()
            .unwrap()
            .iter()
            .map(|store| store["store"].as_str().unwrap())
            .collect();
        assert_eq!(stores, [SOLO_STORE], "{run}");
        assert_eq!(manifest["models"][0]["runtime"]["version"], SERVER, "{run}");
    }
}

#[test]
fn the_other_two_models_are_run_solo_from_scratch_as_the_first_was() {
    let (first, others) = (plan("solo-1"), plan("solo-smol-phi"));
    assert_eq!(others.name, SOLO_OF_THE_OTHER_TWO);
    // The two of them, in stage 2's order, and no third.
    let models: Vec<&str> = others
        .models
        .iter()
        .map(|model| model.name.as_str())
        .collect();
    assert_eq!(models, [MODELS[1].0, MODELS[2].0]);
    // All that differs from the first model's solo run is the name and
    // the models: each model alone, every call made once, nothing
    // recorded reused, no structure and no role beside the solver.
    assert_eq!(tasks_of(&others), tasks_of(&first));
    let mut as_the_first = others.clone();
    as_the_first.name.clone_from(&first.name);
    as_the_first.models.clone_from(&first.models);
    as_the_first.task_sets.clone_from(&first.task_sets);
    assert_eq!(as_the_first, first);
    // The store such a plan keeps a model in is named by the model's
    // place in the plan, and then as stage 2's store of it was.
    for (at, ((_, recorded), store)) in MODELS[1..]
        .iter()
        .zip(SOLO_STORES_OF_THE_OTHER_TWO)
        .enumerate()
    {
        let (_, named) = recorded
            .trim_start_matches("model-")
            .split_once('-')
            .unwrap();
        assert_eq!(store, format!("model-{at}-{named}"));
    }
    // And they are the two stores the run made, by its own manifest,
    // each model under the version of the server the plan names.
    let manifest = json_of(&experiments().join("slice-2/solo-smol-phi/out/manifest.json"));
    let stores: Vec<&str> = manifest["stores"]
        .as_array()
        .unwrap()
        .iter()
        .map(|store| store["store"].as_str().unwrap())
        .collect();
    assert_eq!(stores, SOLO_STORES_OF_THE_OTHER_TWO);
    let made_under: Vec<&Value> = manifest["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|model| &model["runtime"]["version"])
        .collect();
    assert_eq!(made_under, [SERVER, SERVER]);
}

#[test]
fn the_other_two_models_are_run_solo_a_second_time_and_the_two_plans_differ_in_their_names_alone() {
    // Ruled on 4 December: one more solo run of each, to see whether
    // each repeats itself. So the second plan is the first with another
    // name, as the first model's second solo run was: the same two
    // models in the same order, each alone, every call made once and
    // nothing recorded reused.
    let (first, second) = (plan("solo-smol-phi"), plan("solo-smol-phi-2"));
    assert_eq!(first.name, SOLO_OF_THE_OTHER_TWO);
    assert_eq!(second.name, "slice-2-solo-smol-phi-2");
    assert_eq!(tasks_of(&first), tasks_of(&second));
    let mut renamed = second.clone();
    renamed.name.clone_from(&first.name);
    renamed.task_sets.clone_from(&first.task_sets);
    assert_eq!(renamed, first);
    // A store is named by its model's place in the plan, so the second
    // run keeps each model in a store of the first run's name, under an
    // experiment of its own.
    assert_eq!(second.models, first.models);
    // And those are the two stores the second run made, by its own
    // manifest, each model under the version of the server the plan
    // names.
    let manifest = json_of(&experiments().join("slice-2/solo-smol-phi-2/out/manifest.json"));
    assert_eq!(manifest["experiment"], second.name.as_str());
    let stores: Vec<&str> = manifest["stores"]
        .as_array()
        .unwrap()
        .iter()
        .map(|store| store["store"].as_str().unwrap())
        .collect();
    assert_eq!(stores, SOLO_STORES_OF_THE_OTHER_TWO);
    let made_under: Vec<&Value> = manifest["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|model| &model["runtime"]["version"])
        .collect();
    assert_eq!(made_under, [SERVER, SERVER]);
}

#[test]
fn the_plans_that_add_nodes_add_them_to_the_solo_baseline_under_the_names_it_knows_its_tasks_by() {
    let proposed = proposed();
    let recorded = json_of(&experiments().join("stage-2-screening/out/manifest.json"));
    let recorded: BTreeSet<&str> = recorded["stores"]
        .as_array()
        .unwrap()
        .iter()
        .map(|store| store["store"].as_str().unwrap())
        .collect();
    let store_of = |model: &str| MODELS.iter().find(|(name, _)| *name == model).unwrap().1;
    // The first model's baseline is the first of its two solo runs of
    // 3 December, and the other two models' is their one solo run of
    // that day. Both know their tasks by the stricter sets' own names.
    let remade = [(MODELS[0].0, SOLO_STORE)];
    let others = [
        (MODELS[1].0, SOLO_STORES_OF_THE_OTHER_TWO[0]),
        (MODELS[2].0, SOLO_STORES_OF_THE_OTHER_TWO[1]),
    ];
    for (name, baseline, stores) in [
        // Run A, which was made on stage 2's record.
        ("a-replay", "stage-2-screening", &MODELS[..1]),
        ("b-reviewer-a-qwen", SOLO_BASELINE, &remade[..]),
        ("b-reviewer-b-qwen", SOLO_BASELINE, &remade[..]),
        ("b-gate-qwen", SOLO_BASELINE, &remade[..]),
        ("b-reviewer-a", SOLO_OF_THE_OTHER_TWO, &others[..]),
        ("b-reviewer-b", SOLO_OF_THE_OTHER_TWO, &others[..]),
        ("b-gate", SOLO_OF_THE_OTHER_TWO, &others[..]),
    ] {
        let plan = plan(name);
        let Experiment::AddNodes { to, stores: named } = &plan.experiment else {
            panic!("{name} adds no nodes");
        };
        assert_eq!(to, baseline, "{name}");
        let wanted: Vec<&str> = stores.iter().map(|(_, store)| *store).collect();
        assert_eq!(named, &wanted, "{name}");
        let on_stage_2 = baseline == "stage-2-screening";
        // The solo run a baseline of 3 December is, by its own plan.
        let solo = match baseline {
            SOLO_BASELINE => Some(self::plan("solo-1")),
            SOLO_OF_THE_OTHER_TWO => Some(self::plan("solo-smol-phi")),
            _ => None,
        };
        assert_eq!(solo.is_none(), on_stage_2, "{name}");
        // Each store is one the baseline made, and its model is in the
        // plan.
        for (model, store) in stores {
            if on_stage_2 {
                assert!(recorded.contains(store), "{name}: {store}");
                assert_eq!(store_of(model), *store);
            }
            if let Some(solo) = &solo {
                // The store that solo run keeps this very model in:
                // named by the model's place in its plan.
                assert_eq!(solo.name, baseline, "{name}");
                let at = solo
                    .models
                    .iter()
                    .position(|known| known.name == *model)
                    .unwrap_or_else(|| panic!("{name}: {model} is not in {baseline}"));
                assert!(
                    store.starts_with(&format!("model-{at}-")),
                    "{name}: {store}"
                );
                // And the model as that run names it, digest and all.
                assert!(plan.models.contains(&solo.models[at]), "{name}: {model}");
            }
            assert!(plan.models.iter().any(|known| known.name == *model));
        }
        assert_eq!(plan.models.len(), stores.len(), "{name}");
        // Stage 2 knows its tasks by the first sets' names. The solo
        // runs were made on the stricter sets themselves.
        let known_as: &[(&str, &str)] = if on_stage_2 {
            &[("humaneval-plus", "humaneval"), ("mbpp-plus", "mbpp")]
        } else {
            &[]
        };
        assert_eq!(
            plan.recorded_as,
            known_as
                .iter()
                .map(|(set, known_as)| ((*set).to_owned(), (*known_as).to_owned()))
                .collect(),
            "{name}"
        );
        // No solver has more room: the recorded answers are the
        // solver's own, and are what the added node is shown.
        let structure = plan.structure.as_ref().unwrap();
        assert!(structure
            .solvers()
            .iter()
            .all(|(_, solver)| solver.room.is_none()));
        assert_eq!(plan.more_room, None, "{name}");
        assert_eq!(plan.only_tasks, None, "{name}");
        // The role's prompt is the proposed one, word for word, and no
        // other role's is stated.
        let wanted = match name {
            "b-gate" | "b-gate-qwen" => {
                assert!(matches!(structure, StructureSpec::SolverGate { .. }));
                Prompts {
                    second_try: proposed.prompts.second_try.clone(),
                    ..Prompts::default()
                }
            }
            _ => {
                // A reviewer of the solver's own model.
                let StructureSpec::SolverReviewer { reviewer, .. } = structure else {
                    panic!("{name} has no reviewer");
                };
                assert_eq!(reviewer.model, None, "{name}");
                let reviewer = if name.starts_with("b-reviewer-b") {
                    proposed.reviewer_b.clone()
                } else {
                    proposed.prompts.reviewer.clone().unwrap()
                };
                Prompts {
                    reviewer: Some(reviewer),
                    ..Prompts::default()
                }
            }
        };
        assert_eq!(plan.prompts, wanted, "{name}");
    }
    // Reviewer A gives its verdict first and reviewer B last, and each
    // is read as it is asked to answer.
    assert_eq!(
        plan("a-replay").prompts.reviewer.unwrap().verdict,
        ReadsVerdict::FirstWord
    );
    for name in ["b-reviewer-b", "b-reviewer-b-qwen"] {
        let reviewer = plan(name).prompts.reviewer.unwrap();
        assert_eq!(reviewer.verdict, ReadsVerdict::LastLine, "{name}");
        // Its first instruction is the one ruled on 3 December, word
        // for word, and the one it replaced is gone.
        assert!(
            reviewer.user.contains(
                "\n\nFirst write a few sentences on what you checked. If you found something wrong, say what. If you found nothing wrong, say so. Write no code in them.\n\n"
            ),
            "{name}"
        );
        assert!(
            !reviewer.user.contains("anything you found wrong"),
            "{name}"
        );
    }
    // The three arms added to the first model's baseline are, each, the
    // arm added to the other two's: the same structure and the same
    // prompts.
    for (of_the_first, of_the_others) in [
        ("b-reviewer-a-qwen", "b-reviewer-a"),
        ("b-reviewer-b-qwen", "b-reviewer-b"),
        ("b-gate-qwen", "b-gate"),
    ] {
        let (of_the_first, of_the_others) = (plan(of_the_first), plan(of_the_others));
        assert_eq!(of_the_first.prompts, of_the_others.prompts);
        assert_eq!(
            std::mem::discriminant(of_the_first.structure.as_ref().unwrap()),
            std::mem::discriminant(of_the_others.structure.as_ref().unwrap())
        );
    }
}

#[test]
fn the_replay_check_runs_from_scratch_what_it_adds_by_replay() {
    let (replay, scratch) = (plan("a-replay"), plan("a-scratch"));
    assert_eq!(
        scratch.experiment,
        Experiment::Structure {
            offsets: 1,
            same_offset_again: false
        }
    );
    // The same structure, the same models, the same prompts, the same
    // tasks: all that differs is where the solver's answers come from.
    assert_eq!(replay.structure, scratch.structure);
    assert_eq!(replay.models, scratch.models);
    assert_eq!(replay.prompts, scratch.prompts);
    assert_eq!(tasks_of(&replay), tasks_of(&scratch));
    assert_eq!(scratch.models[0].name, MODELS[0].0);
    assert!(scratch.recorded_as.is_empty());
}

#[test]
fn plan_then_code_is_an_arm_for_each_of_the_three_models_under_1536_tokens() {
    let proposed = proposed();
    for (name, (model, _)) in ["b-plan-qwen", "b-plan-smol", "b-plan-phi"]
        .into_iter()
        .zip(MODELS)
    {
        let plan = plan(name);
        assert_eq!(
            plan.experiment,
            Experiment::Structure {
                offsets: 1,
                same_offset_again: false
            },
            "{name}"
        );
        let Some(StructureSpec::Solo { solver }) = &plan.structure else {
            panic!("{name} is not a solver alone");
        };
        assert_eq!(
            (solver.model.as_str(), solver.room),
            (model, Some(Room::Plan))
        );
        assert_eq!(
            plan.more_room,
            Some(MoreRoom {
                plan: Some(1536),
                think: None
            }),
            "{name}"
        );
        assert_eq!(
            plan.prompts,
            Prompts {
                plan_first: proposed.prompts.plan_first.clone(),
                ..Prompts::default()
            },
            "{name}"
        );
        // Told to plan, and not let think: no model is given a word to
        // think by.
        assert!(plan.models.iter().all(|model| model.thinking.is_none()));
        assert_eq!(plan.only_tasks, None, "{name}");
    }
}

#[test]
fn thinking_is_an_arm_of_its_own_on_a_fixed_hundred_tasks_at_3072_tokens_and_medium() {
    // The hundred: of the 331 tasks, those whose names have the
    // smallest SHA-256, in the order of their names.
    let subset = json_of(&experiments().join("slice-2/subset-100.json"));
    let listed: Vec<String> = subset["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|task| task.as_str().unwrap().to_owned())
        .collect();
    let all = tasks_of(&plan("think-qwen"));
    let mut by_digest: Vec<(String, &String)> = all
        .iter()
        .map(|task| (format!("{:x}", Sha256::digest(task.as_bytes())), task))
        .collect();
    by_digest.sort();
    let mut smallest: Vec<String> = by_digest
        .iter()
        .take(100)
        .map(|(_, task)| (*task).clone())
        .collect();
    smallest.sort();
    assert_eq!(listed, smallest);
    assert_eq!(listed.len(), 100);
    let of = |set: &str| listed.iter().filter(|task| task.starts_with(set)).count();
    assert_eq!(
        (
            subset["of_each_set"]["humaneval-plus"].as_u64(),
            subset["of_each_set"]["mbpp-plus"].as_u64()
        ),
        (
            Some(of("humaneval-plus/") as u64),
            Some(of("mbpp-plus/") as u64)
        )
    );

    // An arm for each of the three models that the runtime lists as
    // able to think, as stage 2's record of the runtime has it, and for
    // no other.
    let setup = json_of(&experiments().join("stage-2-screening/out/setup.json"));
    let can_think = |model: &str| {
        setup["runtimes"][model]["definition"]["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|can| can == "thinking")
    };
    let thinkers: Vec<&str> = MODELS
        .iter()
        .map(|(model, _)| *model)
        .filter(|model| can_think(model))
        .collect();
    assert_eq!(thinkers, [MODELS[0].0, MODELS[1].0]);
    for (name, model) in ["think-qwen", "think-smol"].into_iter().zip(thinkers) {
        let plan = plan(name);
        let Some(StructureSpec::Solo { solver }) = &plan.structure else {
            panic!("{name} is not a solver alone");
        };
        assert_eq!(
            (solver.model.as_str(), solver.room),
            (model, Some(Room::Think))
        );
        assert_eq!(
            plan.more_room,
            Some(MoreRoom {
                plan: None,
                think: Some(3072)
            }),
            "{name}"
        );
        assert_eq!(plan.models.len(), 1, "{name}");
        assert_eq!(plan.models[0].thinking.as_deref(), Some("medium"), "{name}");
        // The solver's own prompt and no other.
        assert_eq!(plan.prompts, Prompts::default(), "{name}");
        assert_eq!(plan.only_tasks.as_ref(), Some(&listed), "{name}");
    }
}

#[test]
fn the_three_families_are_handed_their_recorded_solo_answers_and_a_gate_or_each_model_takes_one() {
    let proposed = proposed();
    let (first, others) = (plan("solo-1"), plan("solo-smol-phi"));
    // The three models as their solo runs name them, digest and all.
    let models = vec![
        first.models[0].clone(),
        others.models[0].clone(),
        others.models[1].clone(),
    ];
    let solvers: Vec<SolverSpec> = MODELS
        .iter()
        .map(|(model, _)| SolverSpec::plain(*model))
        .collect();
    let mut selecting = Vec::new();
    for name in [
        "c-three-gate",
        "c-three-select-qwen",
        "c-three-select-smol",
        "c-three-select-phi",
    ] {
        let plan = plan(name);
        assert_eq!(plan.name, format!("slice-2-{name}"));
        // No solver is asked: each one's answers are those of its
        // model's recorded solo run, the first of each.
        assert_eq!(
            plan.experiment,
            Experiment::RecordedAnswers {
                of: the_three_recorded(),
                answers: HandedInAs::AsRecorded,
            },
            "{name}"
        );
        assert_eq!(plan.models, models, "{name}");
        assert_eq!(tasks_of(&plan), tasks_of(&first), "{name}");
        assert_eq!(plan.more_room, None, "{name}");
        assert_eq!(plan.only_tasks, None, "{name}");
        assert!(plan.recorded_as.is_empty(), "{name}");
        match plan.structure.as_ref().unwrap() {
            // The gate asks no model, and so the plan states no prompt
            // beside the solver's, by which the recorded stores are
            // known to be of this plan's asking.
            StructureSpec::SelectingGate { solvers: stated } => {
                assert_eq!(name, "c-three-gate");
                assert_eq!(stated, &solvers);
                assert_eq!(plan.prompts, Prompts::default());
            }
            // The selector's prompt is the proposed one, word for word.
            StructureSpec::Selector {
                solvers: stated,
                selector,
            } => {
                assert_eq!(stated, &solvers, "{name}");
                assert_eq!(
                    plan.prompts,
                    Prompts {
                        selector: proposed.prompts.selector.clone(),
                        ..Prompts::default()
                    },
                    "{name}"
                );
                // Its choice is read by the looser rule from the start,
                // as ruled on 4 December: a number alone on a line,
                // inside a fence, or written as `Answer 2`.
                assert_eq!(
                    plan.prompts.selector.as_ref().unwrap().choice,
                    ReadsChoice::Loosely,
                    "{name}"
                );
                selecting.push(selector.model.clone().unwrap());
            }
            other => panic!("{name}: {other:?}"),
        }
    }
    // Once with each model selecting, in stage 2's order.
    assert_eq!(selecting, MODELS.map(|(model, _)| model.to_owned()));
}

#[test]
fn reviewer_b_is_asked_of_the_third_model_on_the_recorded_drafts_of_each_of_the_other_two() {
    let proposed = proposed();
    let reviewing = MODELS[2].0;
    for (name, baseline, store, model, own) in [
        (
            "c-phi-reviews-qwen",
            SOLO_BASELINE,
            SOLO_STORE,
            MODELS[0].0,
            "b-reviewer-b-qwen",
        ),
        (
            "c-phi-reviews-smol",
            SOLO_OF_THE_OTHER_TWO,
            SOLO_STORES_OF_THE_OTHER_TWO[0],
            MODELS[1].0,
            "b-reviewer-b",
        ),
    ] {
        let plan = plan(name);
        assert_eq!(plan.name, format!("slice-2-{name}"));
        // Nodes added to the drafting model's recorded solo store, and
        // to no other.
        assert_eq!(
            plan.experiment,
            Experiment::AddNodes {
                to: baseline.to_owned(),
                stores: vec![store.to_owned()]
            },
            "{name}"
        );
        // The drafting model, which is asked nothing again, and the
        // reviewing one.
        let named: Vec<&str> = plan
            .models
            .iter()
            .map(|model| model.name.as_str())
            .collect();
        assert_eq!(named, [model, reviewing], "{name}");
        assert_eq!(
            plan.structure,
            Some(StructureSpec::SolverReviewer {
                solver: SolverSpec::plain(model),
                reviewer: CallerSpec {
                    model: Some(reviewing.to_owned())
                },
            }),
            "{name}"
        );
        // Reviewer B's prompt as run B asked it, word for word: all
        // that differs from that arm is whose model reviews.
        let own = self::plan(own);
        assert_eq!(
            plan.prompts,
            Prompts {
                reviewer: Some(proposed.reviewer_b.clone()),
                ..Prompts::default()
            },
            "{name}"
        );
        assert_eq!(plan.prompts, own.prompts, "{name}");
        let Some(StructureSpec::SolverReviewer { reviewer, .. }) = &own.structure else {
            panic!("{name}: the arm it is set beside has no reviewer");
        };
        assert_eq!(reviewer.model, None, "{name}");
        assert_eq!(plan.more_room, None, "{name}");
        assert_eq!(plan.only_tasks, None, "{name}");
        assert!(plan.recorded_as.is_empty(), "{name}");
    }
}

/// A judging again is of the run `of`, takes its answers as `answers`
/// says, and judges each of the run's sets under itself.
fn holds(name: &str, of: &str, answers: Answers) {
    let judging = judging(name);
    let run = plan(of);
    assert_eq!(judging.name, format!("slice-2-{name}"));
    assert_eq!(judging.of, run.name, "{name}");
    assert_eq!(judging.answers, answers, "{name}");
    // The verdicts each new one is set beside are those of the
    // judge the run itself was made under.
    let results = json_of(&experiments().join(format!("slice-2/{of}/out/results.json")));
    assert_eq!(results["judge"], judging.recorded_judge.as_str(), "{name}");
    // Each set under itself: the same tasks and the same checkers,
    // so all that differs is how an answer is taken.
    let under: Vec<PathBuf> = judging
        .sets
        .iter()
        .map(|set| set.under.canonicalize().unwrap())
        .collect();
    let sets: Vec<PathBuf> = run
        .task_sets
        .iter()
        .map(|set| set.canonicalize().unwrap())
        .collect();
    assert_eq!(under, sets, "{name}");
    for set in &judging.sets {
        assert_eq!(
            set.under.file_name().unwrap().to_str(),
            Some(set.recorded.as_str()),
            "{name}"
        );
    }
}

#[test]
fn every_arm_of_run_b_is_judged_again_without_appended_tests_and_reviewer_bs_arms_read_loosely() {
    for arm in ARMS_OF_RUN_B {
        holds(
            &format!("{arm}-judged-stripped"),
            arm,
            Answers::WithoutAppendedTests,
        );
    }
    for arm in ["b-reviewer-b-qwen", "b-reviewer-b"] {
        holds(
            &format!("{arm}-judged-loosely"),
            arm,
            Answers::ReviewedLoosely,
        );
    }
    // The eleven are every plan of the runs but run A's two, the two
    // second solo runs, the thinking arms that were in no run, and
    // this stretch's own.
    let mut arms: Vec<&str> = EVERY_PLAN
        .into_iter()
        .filter(|name| {
            !(name.starts_with("a-")
                || name.starts_with("c-")
                || name.starts_with("think-")
                || name.ends_with("-2"))
        })
        .collect();
    arms.sort_unstable();
    let mut judged = ARMS_OF_RUN_B.to_vec();
    judged.sort_unstable();
    assert_eq!(judged, arms);
}

#[test]
fn the_new_arms_are_set_against_the_best_single_model_and_against_it_with_the_code_gate() {
    let best = SOLO_STORES_OF_THE_OTHER_TWO[1];
    // The best single model: of the three recorded solo stores, the one
    // that passed the most tasks.
    let passed = |of: &RecordedOf| {
        let run = of.experiment.trim_start_matches("slice-2-");
        let results = json_of(&experiments().join(format!("slice-2/{run}/out/results.json")));
        let store = results["stores"]
            .as_array()
            .unwrap()
            .iter()
            .find(|store| store["store"] == of.store.as_str())
            .unwrap()
            .clone();
        store["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|task| task["measures"]["passed"] == true)
            .count()
    };
    let three = the_three_recorded();
    let most = three.iter().max_by_key(|of| passed(of)).unwrap();
    assert_eq!(
        (most.experiment.as_str(), most.store.as_str()),
        (SOLO_OF_THE_OTHER_TWO, best)
    );

    let earlier = comparison("b-compared-phi");
    let said = |arm: &ArmSpec| (plan_of(&arm.results), arm.stores.clone());
    let wanted = |plan: &str, stores: &[&str]| {
        (
            plan.to_owned(),
            stores.iter().map(|store| (*store).to_owned()).collect(),
        )
    };
    for (name, rest) in [
        (
            "c-compared",
            vec![
                wanted("c-three-gate", &["first"]),
                wanted("c-phi-reviews-qwen", &[SOLO_STORE]),
                wanted("c-phi-reviews-smol", &[SOLO_STORES_OF_THE_OTHER_TWO[0]]),
                wanted("solo-1", &[SOLO_STORE]),
            ],
        ),
        (
            "c-compared-select",
            vec![
                wanted("c-three-select-qwen", &["first"]),
                wanted("c-three-select-smol", &["first"]),
                wanted("c-three-select-phi", &["first"]),
            ],
        ),
    ] {
        let compared = comparison(name);
        assert_eq!(compared.name, format!("slice-2-{name}"));
        // Drawn as run B's comparisons were.
        assert_eq!(
            (compared.seed, compared.resamples),
            (earlier.seed, earlier.resamples),
            "{name}"
        );
        // First that model alone and then it with the gate, each the
        // arm run B's comparison of that model called by the same name.
        let arms: Vec<(String, Vec<String>)> = compared.arms.iter().map(said).collect();
        assert_eq!(arms[0], wanted("solo-smol-phi", &[best]), "{name}");
        assert_eq!(arms[1], wanted("b-gate", &[best]), "{name}");
        for arm in &compared.arms[..2] {
            let was = earlier
                .arms
                .iter()
                .find(|was| was.name == arm.name)
                .unwrap_or_else(|| panic!("{name}: {}", arm.name));
            assert_eq!(said(was), said(arm), "{name}");
        }
        assert_eq!(arms[2..], rest[..], "{name}");
        // Each arm is a store of its own but the ceiling, which is the
        // last of its comparison.
        for (at, arm) in compared.arms.iter().enumerate() {
            let ceiling = name == "c-compared" && at + 1 == compared.arms.len();
            assert_eq!(arm.passed_by_any, ceiling, "{name}: {}", arm.name);
            assert_eq!(arm.and.is_empty(), !ceiling, "{name}: {}", arm.name);
        }
    }
    // The ceiling is the three recorded solo stores taken together: a
    // task is passed in it where at least one of the three passed it.
    let ceiling = comparison("c-compared").arms.pop().unwrap();
    let mut stores = vec![said(&ceiling)];
    stores.extend(
        ceiling
            .and
            .iter()
            .map(|more| (plan_of(&more.results), more.stores.clone())),
    );
    assert_eq!(
        stores,
        [
            wanted("solo-1", &[SOLO_STORE]),
            wanted("solo-smol-phi", &SOLO_STORES_OF_THE_OTHER_TWO)
        ]
    );
    let together: Vec<RecordedOf> = stores
        .iter()
        .flat_map(|(plan, stores)| {
            stores.iter().map(move |store| RecordedOf {
                experiment: format!("slice-2-{plan}"),
                store: store.clone(),
                left_out: false,
            })
        })
        .collect();
    assert_eq!(together, three);
}

/// The last of the rulings of 4 December, which calls no model: each
/// selector's store is judged again with its choices given in words
/// read, and the selecting gate is run once more on the three models'
/// answers with what each model appended taken out first.
#[test]
fn the_plans_that_call_no_model_read_choices_in_words_and_strip_the_answers_before_the_gate() {
    let said = |arm: &ArmSpec| (plan_of(&arm.results), arm.stores.clone());
    let earlier = comparison("c-compared-select");

    // Each selector's store, judged again under its own sets.
    let selectors = ["qwen", "smol", "phi"].map(|key| format!("c-three-select-{key}"));
    for of in &selectors {
        holds(
            &format!("{of}-judged-in-words"),
            of,
            Answers::ChoiceReadInWords,
        );
    }
    // The three arms again, against the same two as before: all that
    // differs from the comparison of 4 December is that each selector's
    // arm is read from its judging again.
    let compared = comparison("c-compared-select-in-words");
    assert_eq!(compared.name, "slice-2-c-compared-select-in-words");
    assert_eq!(
        (compared.seed, compared.resamples),
        (earlier.seed, earlier.resamples)
    );
    assert_eq!(compared.arms.len(), earlier.arms.len());
    for (arm, was) in compared.arms[..2].iter().zip(&earlier.arms[..2]) {
        assert_eq!((&arm.name, said(arm)), (&was.name, said(was)));
        assert!(arm.and.is_empty() && !arm.passed_by_any, "{}", arm.name);
    }
    for ((arm, was), of) in compared.arms[2..]
        .iter()
        .zip(&earlier.arms[2..])
        .zip(&selectors)
    {
        assert_eq!(plan_of(&was.results), *of);
        assert_eq!(
            said(arm),
            (format!("{of}-judged-in-words"), was.stores.clone())
        );
        assert!(arm.name.starts_with(&was.name), "{}", arm.name);
        assert!(arm.and.is_empty() && !arm.passed_by_any, "{}", arm.name);
    }

    // The selecting gate once more: the plan of 4 December, but for its
    // name and how the answers are handed in.
    let (first, stripped) = (plan("c-three-gate"), plan("c-three-gate-stripped"));
    assert_eq!(stripped.name, "slice-2-c-three-gate-stripped");
    assert_eq!(
        stripped.experiment,
        Experiment::RecordedAnswers {
            of: the_three_recorded(),
            answers: HandedInAs::WithoutAppendedTests,
        }
    );
    assert_eq!(tasks_of(&stripped), tasks_of(&first));
    // As the two are written, they differ in those two words and in
    // nothing else.
    let written = |name: &str| json_of(&experiments().join(format!("slice-2/{name}/plan.json")));
    let (mut again, before) = (written("c-three-gate-stripped"), written("c-three-gate"));
    again["name"] = before["name"].clone();
    assert_eq!(
        again["experiment"]
            .as_object_mut()
            .unwrap()
            .remove("answers"),
        Some(json!("without_appended_tests"))
    );
    assert_eq!(again, before);
    // The rule the answers are stripped by is the one the judgings again
    // of 4 December took the same answers by.
    for of in ["solo-1", "solo-smol-phi"] {
        let judged =
            json_of(&experiments().join(format!("slice-2/{of}-judged-stripped/out/manifest.json")));
        assert_eq!(
            judged["answers"]["rule"],
            HandedInAs::WithoutAppendedTests.rule().unwrap(),
            "{of}"
        );
    }

    // It is set against the best single model alone and with the code
    // gate, and the ceiling: the arms the comparison of 4 December set
    // the selecting gate against, each read from its judging again
    // without appended tests.
    let unstripped = comparison("c-compared");
    let compared = comparison("c-compared-stripped");
    assert_eq!(compared.name, "slice-2-c-compared-stripped");
    assert_eq!(
        (compared.seed, compared.resamples),
        (unstripped.seed, unstripped.resamples)
    );
    let stripped_of = |arm: &ArmSpec| {
        let (plan, stores) = said(arm);
        (format!("{plan}-judged-stripped"), stores)
    };
    let ceiling = unstripped.arms.last().unwrap();
    assert!(ceiling.passed_by_any);
    assert_eq!(compared.arms.len(), 4);
    assert_eq!(said(&compared.arms[0]), stripped_of(&unstripped.arms[0]));
    assert_eq!(said(&compared.arms[1]), stripped_of(&unstripped.arms[1]));
    assert_eq!(plan_of(&unstripped.arms[2].results), "c-three-gate");
    assert_eq!(
        said(&compared.arms[2]),
        ("c-three-gate-stripped".to_owned(), vec!["first".to_owned()])
    );
    assert_eq!(said(&compared.arms[3]), stripped_of(ceiling));
    for (at, arm) in compared.arms.iter().enumerate() {
        assert_eq!(arm.passed_by_any, at == 3, "{}", arm.name);
        assert_eq!(arm.and.is_empty(), at != 3, "{}", arm.name);
    }
    let parts = |arm: &ArmSpec, stripped: bool| -> Vec<(String, Vec<String>)> {
        arm.and
            .iter()
            .map(|more| {
                let plan = plan_of(&more.results);
                let plan = if stripped {
                    format!("{plan}-judged-stripped")
                } else {
                    plan
                };
                (plan, more.stores.clone())
            })
            .collect()
    };
    assert_eq!(parts(&compared.arms[3], false), parts(ceiling, true));
}

/// The commit the runs of 4 December on recorded answers, and the
/// judgings again of that day, were made from.
const COMMIT_OF_THE_RUNS: &str = "4787800430ef5669212d502b8218a0c67ba2f708";
/// The one judging again that checked nothing, and the commit it was
/// made again from so that its manifest names its code.
const MADE_AGAIN: &str = "b-plan-smol-judged-stripped";
const COMMIT_OF_THE_ONE_MADE_AGAIN: &str = "c2caea2173b76d9ef91f2803453f052fa7a936ca";

/// Each run of 4 December on recorded answers, by its own manifest and
/// results: made from the lab's code as committed, on the three solo
/// stores in the plan's order, with no solver asked, and with the
/// selector's choice read as the plan says.
#[test]
fn the_runs_on_recorded_answers_were_made_as_their_plans_say_by_their_own_manifests() {
    let made = |name: &str| {
        let out = experiments().join("slice-2").join(name).join("out");
        (
            json_of(&out.join("manifest.json")),
            json_of(&out.join("results.json")),
        )
    };
    let made_from = |manifest: &Value, commit: &str, name: &str| {
        assert_eq!(
            manifest["code"],
            json!([{ "commit": commit, "differs_from_it": [] }]),
            "{name}"
        );
    };
    let recorded = the_three_recorded();
    for (name, selects) in [
        ("c-three-gate", None),
        ("c-three-select-qwen", Some(MODELS[0].0)),
        ("c-three-select-smol", Some(MODELS[1].0)),
        ("c-three-select-phi", Some(MODELS[2].0)),
    ] {
        let plan = plan(name);
        let (manifest, results) = made(name);
        assert_eq!(manifest["experiment"], plan.name.as_str(), "{name}");
        made_from(&manifest, COMMIT_OF_THE_RUNS, name);
        // The answers came from the three solo stores, each in its
        // solver's place, and every task was taken up.
        let handed_in = &manifest["stores"][0]["answers_handed_in"];
        assert_eq!(handed_in["tasks_taken_up"], 331, "{name}");
        for (at, of) in recorded.iter().enumerate() {
            let from = &handed_in["from"][at];
            assert_eq!(from["node"], format!("solver-{}", at + 1), "{name}");
            assert_eq!(from["experiment"], of.experiment.as_str(), "{name}");
            assert_eq!(from["store"], of.store.as_str(), "{name}");
        }
        // No solver's model was asked anything. The server was asked of
        // the selecting model alone, and ran the version the plan names.
        for model in manifest["models"].as_array().unwrap() {
            if selects == model["name"].as_str() {
                assert_eq!(model["runtime"]["version"], SERVER, "{name}");
            } else {
                assert_eq!(model["runtime"], Value::Null, "{name}");
            }
        }
        // A selector read its choice loosely, and the manifest says so.
        match selects {
            Some(_) => assert_eq!(manifest["prompts"]["selector"]["choice"], "loosely"),
            None => assert_eq!(manifest["prompts"]["selector"], Value::Null),
        }
        let stores = results["stores"].as_array().unwrap();
        assert_eq!(stores.len(), 1, "{name}");
        assert_eq!(stores[0]["tasks"].as_array().unwrap().len(), 331, "{name}");
        assert_eq!(stores[0]["tasks_left_out"], json!({}), "{name}");
        // Only the selector called a model, where there is one.
        let nodes = stores[0]["nodes"].as_object().unwrap();
        for (node, said) in nodes {
            let calls = said["calls_made"].as_u64().unwrap_or(0);
            match (node.as_str(), selects) {
                ("selector", Some(model)) => {
                    assert!(calls > 0, "{name}");
                    assert_eq!(said["model"]["name"], model, "{name}");
                }
                ("selecting-gate", None) => {}
                _ => assert_eq!(calls, 0, "{name}: {node}"),
            }
        }
    }

    // The third model's reviews of the other two's drafts: added to the
    // drafting model's solo store, every draft reused and none written
    // again, every review made by the third model, under the server's
    // version the plans name.
    for (name, store) in [
        ("c-phi-reviews-qwen", SOLO_STORE),
        ("c-phi-reviews-smol", SOLO_STORES_OF_THE_OTHER_TWO[0]),
    ] {
        let plan = plan(name);
        let (manifest, results) = made(name);
        assert_eq!(manifest["experiment"], plan.name.as_str(), "{name}");
        made_from(&manifest, COMMIT_OF_THE_RUNS, name);
        let stores: Vec<&str> = manifest["stores"]
            .as_array()
            .unwrap()
            .iter()
            .map(|store| store["store"].as_str().unwrap())
            .collect();
        assert_eq!(stores, [store], "{name}");
        for model in manifest["models"].as_array().unwrap() {
            assert_eq!(model["runtime"]["version"], SERVER, "{name}");
        }
        let nodes = &results["stores"][0]["nodes"];
        assert_eq!(nodes["solver"]["calls_made"], 0, "{name}");
        assert_eq!(nodes["solver"]["calls_reused"], 331, "{name}");
        assert_eq!(nodes["reviewer"]["calls_reused"], 0, "{name}");
        assert!(
            nodes["reviewer"]["calls_made"].as_u64().unwrap() > 0,
            "{name}"
        );
        assert_eq!(nodes["reviewer"]["model"]["name"], MODELS[2].0, "{name}");
        assert_eq!(
            results["stores"][0]["tasks"].as_array().unwrap().len(),
            331,
            "{name}"
        );
    }

    // Each judging again: of the stores its plan names, with the answers
    // taken as its plan says, and no model called. One checked nothing
    // and was made again, once a judging said its code either way.
    let stripped = ARMS_OF_RUN_B.map(|arm| format!("{arm}-judged-stripped"));
    let loosely = ["b-reviewer-b-qwen", "b-reviewer-b"].map(|arm| format!("{arm}-judged-loosely"));
    for name in stripped.iter().chain(&loosely) {
        let plan = judging(name);
        let manifest = json_of(&experiments().join(format!("slice-2/{name}/out/manifest.json")));
        assert_eq!(manifest["judging_again"], plan.name.as_str(), "{name}");
        assert_eq!(manifest["of"], plan.of.as_str(), "{name}");
        assert_eq!(manifest["models_called"], 0, "{name}");
        assert_eq!(
            manifest["answers"]["taken"],
            serde_json::to_value(plan.answers).unwrap(),
            "{name}"
        );
        let commit = if name == MADE_AGAIN {
            COMMIT_OF_THE_ONE_MADE_AGAIN
        } else {
            COMMIT_OF_THE_RUNS
        };
        made_from(&manifest, commit, name);
    }

    // Each comparison's output is of its plan's arms, in its order, under
    // its seed and its draws.
    for name in ["c-compared", "c-compared-select"] {
        let plan = comparison(name);
        let out = json_of(&experiments().join(format!("slice-2/{name}/out/comparison.json")));
        let arms: Vec<&str> = out["arms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arm| arm["name"].as_str().unwrap())
            .collect();
        let planned: Vec<&str> = plan.arms.iter().map(|arm| arm.name.as_str()).collect();
        assert_eq!(arms, planned, "{name}");
        assert_eq!(out["comparison"], plan.name.as_str(), "{name}");
        assert_eq!(out["tasks_drawn_again"]["times"], plan.resamples, "{name}");
        assert_eq!(out["tasks_drawn_again"]["seed"], plan.seed, "{name}");
        for arm in out["arms"].as_array().unwrap() {
            assert_eq!(arm["tasks_finished_in_every_store"], 331, "{name}");
        }
    }
}

/// The commit the runs of the last ruling of 4 December were made
/// from: the judgings with choices given in words read, the selecting
/// gate on answers without their appended tests, and the two
/// comparisons.
const COMMIT_OF_THE_LAST_RUNS: &str = "cb59535ac93e3b5a1e446ff60623a0a8f7347c48";

/// Each run of the last ruling of 4 December, by its own manifest and
/// results: made from the lab's code as committed, with no model
/// called, the choices read by the rule under its name, and the answers
/// handed to the gate stripped by the rule the morning's judgings took
/// the same answers by.
#[test]
fn the_runs_of_the_last_ruling_were_made_as_their_plans_say_by_their_own_manifests() {
    let out =
        |name: &str, file: &str| json_of(&experiments().join(format!("slice-2/{name}/out/{file}")));
    let code = json!([{ "commit": COMMIT_OF_THE_LAST_RUNS, "differs_from_it": [] }]);

    // The three judgings: each of one selector's store, with words read
    // by the rule under its name and no model called. Every run's own
    // account came out again as its store has it, and every answer
    // named in words was put to the judge.
    for key in ["qwen", "smol", "phi"] {
        let name = format!("c-three-select-{key}-judged-in-words");
        let plan = judging(&name);
        let manifest = out(&name, "manifest.json");
        assert_eq!(manifest["judging_again"], plan.name.as_str(), "{name}");
        assert_eq!(manifest["of"], plan.of.as_str(), "{name}");
        assert_eq!(manifest["models_called"], 0, "{name}");
        assert_eq!(manifest["code"], code, "{name}");
        let taken = json!({ "taken": "choice_read_in_words", "rule": "choice-in-words/1" });
        assert_eq!(manifest["answers"], taken, "{name}");
        let results = out(&name, "results.json");
        assert_eq!(results["answers"], taken, "{name}");
        let stores = results["stores"].as_array().unwrap();
        assert_eq!(stores.len(), 1, "{name}");
        assert_eq!(stores[0]["tasks"].as_array().unwrap().len(), 331, "{name}");
        let said = &stores[0]["answers"];
        assert_eq!(said["order_made_again_differs"], json!([]), "{name}");
        assert_eq!(said["reading_made_again_differs"], json!([]), "{name}");
        let in_words: u64 = said["choices"]["read_in_words"]
            .as_object()
            .unwrap()
            .values()
            .map(|count| count.as_u64().unwrap())
            .sum();
        assert_eq!(said["changed_and_checked_again"], in_words, "{name}");
    }

    // The selecting gate on the stripped answers: the three solo stores,
    // each in its solver's place, every task taken up, the answers
    // taken by the rule under its name, and no model asked anything.
    let name = "c-three-gate-stripped";
    let plan = plan(name);
    let manifest = out(name, "manifest.json");
    assert_eq!(manifest["experiment"], plan.name.as_str());
    assert_eq!(manifest["code"], code);
    let handed_in = &manifest["stores"][0]["answers_handed_in"];
    assert_eq!(handed_in["tasks_taken_up"], 331);
    assert_eq!(handed_in["taken"], "without_appended_tests");
    assert_eq!(handed_in["rule"], "appended/1");
    for (at, of) in the_three_recorded().iter().enumerate() {
        let from = &handed_in["from"][at];
        assert_eq!(from["node"], format!("solver-{}", at + 1));
        assert_eq!(from["experiment"], of.experiment.as_str());
        assert_eq!(from["store"], of.store.as_str());
    }
    for model in manifest["models"].as_array().unwrap() {
        assert_eq!(model["runtime"], Value::Null);
    }
    assert_eq!(manifest["prompts"]["selector"], Value::Null);
    let results = out(name, "results.json");
    let stores = results["stores"].as_array().unwrap();
    assert_eq!(stores.len(), 1);
    assert_eq!(stores[0]["tasks"].as_array().unwrap().len(), 331);
    assert_eq!(stores[0]["tasks_left_out"], json!({}));
    assert_eq!(
        stores[0]["answers_handed_in_as"]["taken"],
        "without_appended_tests"
    );
    // The gate's own checks are its calls, and it has no model. A
    // node that stands in a solver's place made none.
    let nodes = stores[0]["nodes"].as_object().unwrap();
    assert_eq!(nodes["selecting-gate"]["model"], Value::Null);
    for (node, said) in nodes {
        if node != "selecting-gate" {
            assert_eq!(said["calls_made"].as_u64().unwrap_or(0), 0, "{node}");
        }
    }

    // Each comparison's output is of its plan's arms, in its order, under
    // its seed and its draws, over all 331 tasks.
    for name in ["c-compared-select-in-words", "c-compared-stripped"] {
        let plan = comparison(name);
        let out = out(name, "comparison.json");
        let arms: Vec<&str> = out["arms"]
            .as_array()
            .unwrap()
            .iter()
            .map(|arm| arm["name"].as_str().unwrap())
            .collect();
        let planned: Vec<&str> = plan.arms.iter().map(|arm| arm.name.as_str()).collect();
        assert_eq!(arms, planned, "{name}");
        assert_eq!(out["comparison"], plan.name.as_str(), "{name}");
        assert_eq!(out["tasks_drawn_again"]["times"], plan.resamples, "{name}");
        assert_eq!(out["tasks_drawn_again"]["seed"], plan.seed, "{name}");
        for arm in out["arms"].as_array().unwrap() {
            assert_eq!(arm["tasks_finished_in_every_store"], 331, "{name}");
        }
    }
}
