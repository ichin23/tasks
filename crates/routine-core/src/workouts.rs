use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkoutProgramStatus {
    Draft,
    Active,
    Archived,
}

impl WorkoutProgramStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "active" => Self::Active,
            "archived" => Self::Archived,
            _ => Self::Draft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkoutMethod {
    Warmup,
    RepTarget,
    BiSet,
    DropSet,
    HeavyLight,
    Pyramid,
    Abdominal,
}

impl WorkoutMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Warmup => "warmup",
            Self::RepTarget => "rep_target",
            Self::BiSet => "bi_set",
            Self::DropSet => "drop_set",
            Self::HeavyLight => "heavy_light",
            Self::Pyramid => "pyramid",
            Self::Abdominal => "abdominal",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "warmup" => Self::Warmup,
            "bi_set" => Self::BiSet,
            "drop_set" => Self::DropSet,
            "heavy_light" => Self::HeavyLight,
            "pyramid" => Self::Pyramid,
            "abdominal" => Self::Abdominal,
            _ => Self::RepTarget,
        }
    }

    pub fn label_pt(self) -> &'static str {
        match self {
            Self::Warmup => "AQUECIMENTO",
            Self::RepTarget => "META DE REPETIÇÕES",
            Self::BiSet => "BI-SET",
            Self::DropSet => "DROP-SET",
            Self::HeavyLight => "6 PESADAS 12 LEVES",
            Self::Pyramid => "PIRÂMIDE",
            Self::Abdominal => "ABDOMINAL",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkoutSessionStatus {
    InProgress,
    Completed,
    Abandoned,
}

impl WorkoutSessionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::Abandoned => "abandoned",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "completed" => Self::Completed,
            "abandoned" => Self::Abandoned,
            _ => Self::InProgress,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkoutBlockStatus {
    Pending,
    Completed,
    Skipped,
}

impl WorkoutBlockStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Completed => "completed",
            Self::Skipped => "skipped",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "completed" => Self::Completed,
            "skipped" => Self::Skipped,
            _ => Self::Pending,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkoutBlockAction {
    Complete,
    Defer,
    Skip,
    Reopen,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutProgram {
    pub id: Uuid,
    pub name: String,
    pub source_filename: String,
    pub total_weeks: u32,
    pub linked_habit_id: Option<Uuid>,
    pub current_template_order: u32,
    pub status: WorkoutProgramStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutTemplate {
    pub id: Uuid,
    pub program_id: Uuid,
    pub week_number: u32,
    pub stage_label: String,
    pub code: String,
    pub title: String,
    pub order_index: u32,
    #[serde(default)]
    pub block_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutBlock {
    pub id: Uuid,
    pub template_id: Uuid,
    pub block_number: u32,
    pub method: WorkoutMethod,
    pub method_label: String,
    pub order_index: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutBlockExercise {
    pub id: Uuid,
    pub block_id: Uuid,
    pub order_index: u32,
    pub display_name: String,
    pub canonical_key: String,
    pub target_sets: Option<u32>,
    pub target_reps_text: String,
    pub prescription_raw: String,
    pub is_weighted: bool,
    pub video_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutBlockWithExercises {
    pub block: WorkoutBlock,
    pub exercises: Vec<WorkoutBlockExercise>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutTemplateDetail {
    pub template: WorkoutTemplate,
    pub blocks: Vec<WorkoutBlockWithExercises>,
    #[serde(default)]
    pub previous_sets: HashMap<String, Vec<PreviousSetHint>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutSession {
    pub id: Uuid,
    pub program_id: Option<Uuid>,
    pub template_id: Option<Uuid>,
    pub title: String,
    pub week_number: Option<u32>,
    pub workout_code: Option<String>,
    pub status: WorkoutSessionStatus,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub total_blocks: u32,
    pub completed_blocks: u32,
    pub skipped_blocks: u32,
    pub total_volume_kg: f64,
    pub pr_count: u32,
    pub linked_time_block_id: Option<Uuid>,
    pub linked_time_block_created: bool,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutSessionBlock {
    pub id: Uuid,
    pub session_id: Uuid,
    pub template_block_id: Option<Uuid>,
    pub block_number: u32,
    pub method: WorkoutMethod,
    pub method_label: String,
    pub queue_position: u32,
    pub status: WorkoutBlockStatus,
    pub skip_reason: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutSessionExercise {
    pub id: Uuid,
    pub session_block_id: Uuid,
    pub order_index: u32,
    pub display_name: String,
    pub canonical_key: String,
    pub target_sets: Option<u32>,
    pub target_reps_text: String,
    pub prescription_raw: String,
    pub is_weighted: bool,
    pub video_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutSetLog {
    pub id: Uuid,
    pub session_id: Uuid,
    pub session_block_id: Uuid,
    pub session_exercise_id: Uuid,
    pub exercise_canonical_key: String,
    pub exercise_display_name: String,
    pub set_number: u32,
    pub weight_kg: Option<f64>,
    pub reps: Option<u32>,
    pub note: String,
    pub completed: bool,
    pub is_pr: bool,
    pub logged_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreviousSetHint {
    pub set_number: u32,
    pub weight_kg: Option<f64>,
    pub reps: Option<u32>,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutSessionExerciseDetail {
    pub exercise: WorkoutSessionExercise,
    pub sets: Vec<WorkoutSetLog>,
    pub previous_sets: Vec<PreviousSetHint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutSessionBlockDetail {
    pub block: WorkoutSessionBlock,
    pub exercises: Vec<WorkoutSessionExerciseDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutSessionDetail {
    pub session: WorkoutSession,
    pub blocks: Vec<WorkoutSessionBlockDetail>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkoutConsistency {
    pub workouts_this_week: u32,
    pub weekly_target: u32,
    pub trained_today: bool,
    pub full_completion_streak: u32,
    pub completion_rate_30d: f64,
    pub total_completed_sessions: u32,
    pub last_session_volume_kg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackedExerciseSummary {
    pub canonical_key: String,
    pub display_name: String,
    pub last_weight_kg: Option<f64>,
    pub last_reps: Option<u32>,
    pub best_weight_kg: Option<f64>,
    pub delta_weight_kg: Option<f64>,
    pub sessions_count: u32,
    pub last_logged_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExerciseHistoryPoint {
    pub session_id: Uuid,
    pub session_date: String,
    pub started_at: DateTime<Utc>,
    pub max_weight_kg: f64,
    pub estimated_1rm_kg: f64,
    pub total_volume_kg: f64,
    pub sets: Vec<WorkoutSetLog>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExerciseHistoryResponse {
    pub canonical_key: String,
    pub display_name: String,
    pub best_weight_kg: Option<f64>,
    pub best_estimated_1rm_kg: Option<f64>,
    pub points: Vec<ExerciseHistoryPoint>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutProgramPreview {
    pub program: WorkoutProgram,
    pub total_templates: u32,
    pub total_blocks: u32,
    pub total_exercises: u32,
    pub youtube_links_count: u32,
    pub warnings: Vec<String>,
    pub suggested_habit_id: Option<Uuid>,
    pub templates: Vec<WorkoutTemplate>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutDashboardResponse {
    pub active_program: Option<WorkoutProgram>,
    pub draft_program: Option<WorkoutProgramPreview>,
    pub next_workout: Option<WorkoutTemplateDetail>,
    pub active_session: Option<WorkoutSessionDetail>,
    pub templates: Vec<WorkoutTemplate>,
    pub recent_sessions: Vec<WorkoutSession>,
    pub consistency: WorkoutConsistency,
    pub tracked_exercises: Vec<TrackedExerciseSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkoutFinishSummary {
    pub session: WorkoutSession,
    pub is_full_completion: bool,
    pub duration_minutes: u32,
    pub workouts_this_week: u32,
    pub weekly_target: u32,
    pub full_completion_streak: u32,
    pub linked_habit_completed: bool,
    pub linked_habit_name: Option<String>,
    pub next_workout_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedWorkoutProgram {
    pub name: String,
    pub source_filename: String,
    pub total_weeks: u32,
    pub templates: Vec<ParsedWorkoutTemplate>,
    pub youtube_links_count: u32,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedWorkoutTemplate {
    pub week_number: u32,
    pub stage_label: String,
    pub code: String,
    pub title: String,
    pub order_index: u32,
    pub blocks: Vec<ParsedWorkoutBlock>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedWorkoutBlock {
    pub block_number: u32,
    pub method: WorkoutMethod,
    pub method_label: String,
    pub order_index: u32,
    pub exercises: Vec<ParsedWorkoutExercise>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedWorkoutExercise {
    pub order_index: u32,
    pub display_name: String,
    pub canonical_key: String,
    pub target_sets: Option<u32>,
    pub target_reps_text: String,
    pub prescription_raw: String,
    pub is_weighted: bool,
    pub video_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ActivateProgramRequest {
    pub start_template_order: Option<u32>,
    pub linked_habit_id: Option<Uuid>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UpdateProgramSettingsRequest {
    pub current_template_order: Option<u32>,
    /// `None` = unchanged, `Some(None)` = unlink, `Some(Some(id))` = link
    #[serde(default, deserialize_with = "deserialize_optional_nullable_uuid")]
    pub linked_habit_id: Option<Option<Uuid>>,
}

fn deserialize_optional_nullable_uuid<'de, D>(
    deserializer: D,
) -> Result<Option<Option<Uuid>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Some(Option::<Uuid>::deserialize(deserializer)?))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartSessionRequest {
    pub template_id: Uuid,
    #[serde(default)]
    pub force_new: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertSetLogRequest {
    pub session_exercise_id: Uuid,
    pub set_number: u32,
    pub weight_kg: Option<f64>,
    pub reps: Option<u32>,
    #[serde(default)]
    pub note: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertSetLogResponse {
    pub set_log: WorkoutSetLog,
    pub session: WorkoutSession,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockActionRequest {
    pub action: WorkoutBlockAction,
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FinishSessionRequest {
    #[serde(default)]
    pub abandon: bool,
    #[serde(default)]
    pub notes: String,
}

fn fold_pt_char(c: char) -> char {
    match c {
        'á' | 'à' | 'ã' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'õ' | 'ô' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

pub fn canonicalize_exercise_key(raw: &str) -> String {
    let folded: String = raw.to_lowercase().chars().map(fold_pt_char).collect();

    // Normalize common Portuguese shorthand "c/" -> " com " before tokenization.
    let expanded = folded
        .replace(" c/", " com ")
        .replace("(c/", "(com ")
        .replace("c/ ", "com ");

    let mut out = String::with_capacity(expanded.len());
    let mut prev_underscore = true;
    for ch in expanded.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_underscore = false;
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }

    // Strip trailing time suffixes like "_1min", "_45s"
    let stripped = strip_trailing_time_token(&out);

    // Deterministic alias normalization for known Time Híbrido spelling variants
    let normalized = stripped.replace("peckdeck", "peck_deck");
    match normalized.as_str() {
        "puxada_alta_polia" => "puxada_alta".to_string(),
        _ => normalized,
    }
}

fn strip_trailing_time_token(key: &str) -> String {
    if let Some((prefix, last)) = key.rsplit_once('_') {
        let is_min = last.ends_with("min")
            && last.len() > 3
            && last[..last.len() - 3].chars().all(|c| c.is_ascii_digit());
        let is_sec = last.ends_with('s')
            && last.len() > 1
            && last[..last.len() - 1].chars().all(|c| c.is_ascii_digit());
        if (is_min || is_sec) && !prefix.is_empty() {
            return prefix.to_string();
        }
    }
    key.to_string()
}

pub fn estimate_1rm_epley(weight_kg: f64, reps: u32) -> f64 {
    if weight_kg <= 0.0 || !weight_kg.is_finite() || reps == 0 {
        return 0.0;
    }
    if reps == 1 {
        return weight_kg;
    }
    weight_kg * (1.0 + (reps as f64) / 30.0)
}

pub fn infer_is_weighted(method: WorkoutMethod, display_name: &str, reps_text: &str) -> bool {
    if matches!(method, WorkoutMethod::Warmup | WorkoutMethod::Abdominal) {
        let folded: String = display_name
            .to_lowercase()
            .chars()
            .map(fold_pt_char)
            .collect();
        if method == WorkoutMethod::Abdominal
            && (folded.contains("polia")
                || folded.contains("anilha")
                || folded.contains("halter")
                || folded.contains("maquina")
                || folded.contains("cabo"))
        {
            return true;
        }
        return false;
    }

    let name_folded: String = display_name
        .to_lowercase()
        .chars()
        .map(fold_pt_char)
        .collect();
    let reps_folded: String = reps_text
        .to_lowercase()
        .chars()
        .map(fold_pt_char)
        .collect();

    if name_folded.contains("peso do corpo")
        || name_folded.contains("mobilidade")
        || name_folded.contains("aquecimento")
        || name_folded.contains("alongamento")
        || name_folded.contains("tabata")
        || name_folded.contains("prancha")
        || name_folded.contains("cadeira chinesa")
        || name_folded.contains("flexao")
    {
        return false;
    }

    if reps_folded.contains("min")
        || reps_folded.contains("seg")
        || reps_folded.contains("tabata")
        || reps_folded.contains("mobilidade")
        || reps_folded.ends_with(" s")
        || (reps_folded.ends_with('s')
            && reps_folded.len() > 1
            && reps_folded[..reps_folded.len() - 1]
                .trim()
                .chars()
                .all(|c| c.is_ascii_digit()))
    {
        return false;
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonicalize_folds_accents_typos_and_known_variants() {
        assert_eq!(
            canonicalize_exercise_key("ELEVACÃO FRONTAL C/ HALTERES"),
            canonicalize_exercise_key("Elevação Frontal com Halteres")
        );
        assert_eq!(
            canonicalize_exercise_key("PECKDECK"),
            canonicalize_exercise_key("Peck Deck")
        );
        assert_eq!(
            canonicalize_exercise_key("PUXADA ALTA POLIA"),
            canonicalize_exercise_key("Puxada Alta")
        );
        assert_eq!(
            canonicalize_exercise_key("VOADOR (CROSSOVER POLIA ALTA)"),
            "voador_crossover_polia_alta"
        );
    }

    #[test]
    fn estimate_1rm_epley_handles_zero_one_and_multi_reps() {
        assert_eq!(estimate_1rm_epley(0.0, 10), 0.0);
        assert_eq!(estimate_1rm_epley(80.0, 1), 80.0);
        assert!((estimate_1rm_epley(60.0, 10) - 80.0).abs() < 0.01);
    }

    #[test]
    fn infer_is_weighted_classifies_bodyweight_and_timed_blocks() {
        assert!(!infer_is_weighted(
            WorkoutMethod::Warmup,
            "AQUECIMENTO/MOBILIDADE",
            "Mobilidade"
        ));
        assert!(!infer_is_weighted(
            WorkoutMethod::Abdominal,
            "SEQUÊNCIA TABATA",
            "Tabata"
        ));
        assert!(!infer_is_weighted(
            WorkoutMethod::BiSet,
            "FLEXÃO C/ PONTO ZERO",
            "15"
        ));
        assert!(!infer_is_weighted(
            WorkoutMethod::BiSet,
            "CADEIRA CHINESA",
            "1 min"
        ));
        assert!(!infer_is_weighted(
            WorkoutMethod::BiSet,
            "WALL SIT",
            "45 s"
        ));
        assert!(!infer_is_weighted(
            WorkoutMethod::Warmup,
            "AGACHAMENTO C/ PESO DO CORPO",
            "15"
        ));
        assert!(infer_is_weighted(
            WorkoutMethod::RepTarget,
            "SUPINO INCLINADO C/ HALTERES",
            "15"
        ));
    }
}
