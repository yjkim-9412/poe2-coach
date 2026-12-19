use coach_core::agents::EXAMPLE_PLAN;
use coach_core::plan::BuildPlan;

/// The bundled example plan after `edit` changes its JSON.
pub fn example_with(edit: impl FnOnce(&mut serde_json::Value)) -> BuildPlan {
    let mut v: serde_json::Value = serde_json::from_str(EXAMPLE_PLAN).unwrap();
    edit(&mut v);
    serde_json::from_value(v).unwrap()
}
