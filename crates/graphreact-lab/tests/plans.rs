//! The plans of the second slice's real runs, as they stand in
//! `experiments/slice-2`: what each states is held to what was ruled.
//!
//! No model is called, no container is run and no store is opened. A
//! plan here is read as the runner reads it, and no more is done with
//! it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use graphreact_lab::{
    Experiment, MoreRoom, Plan, PromptSpec, Prompts, ReadsVerdict, ReviewerPromptSpec, Room,
    StructureSpec, TaskSet,
};
use serde_json::Value;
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

const EVERY_PLAN: [&str; 17] = [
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
];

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
