use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{BlockKind, BlockStatus, ClassSkipCandidate, Course, TimeBlock};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AbsenceBudget {
    pub max_absences: u32,
    pub used: u32,
    pub remaining_total: u32,
    pub remaining_safe: u32,
    pub utilization_pct: f32,
}

pub fn compute_budget(course: &Course) -> AbsenceBudget {
    let max_absences = ((course.total_semester_classes as f32) * course.max_absence_percent)
        .floor()
        .max(0.0) as u32;
    let remaining_total = max_absences.saturating_sub(course.absences_used);
    let remaining_safe = remaining_total.saturating_sub(course.safety_buffer_classes);
    let utilization_pct = if max_absences == 0 {
        1.0
    } else {
        (course.absences_used as f32 / max_absences as f32).min(1.0)
    };

    AbsenceBudget {
        max_absences,
        used: course.absences_used,
        remaining_total,
        remaining_safe,
        utilization_pct,
    }
}

pub fn can_safely_skip(course: &Course, absence_weight: u32) -> bool {
    let budget = compute_budget(course);
    budget.remaining_safe >= absence_weight
}

/// Evaluates upcoming class blocks before `before_deadline` and returns ranked safe skip candidates
/// sufficient to cover `needed_minutes` (never exceeding `max_absences - safety_buffer_classes`).
pub fn suggest_class_skips(
    courses: &[Course],
    blocks: &[TimeBlock],
    needed_minutes: i64,
    before_deadline: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Vec<ClassSkipCandidate> {
    if needed_minutes <= 0 {
        return Vec::new();
    }

    let course_map: HashMap<Uuid, &Course> = courses.iter().map(|c| (c.id, c)).collect();
    let mut simulated_used: HashMap<Uuid, u32> = courses
        .iter()
        .map(|c| (c.id, c.absences_used))
        .collect();

    // Collect eligible upcoming class blocks
    let mut eligible: Vec<(&TimeBlock, &Course)> = blocks
        .iter()
        .filter(|b| {
            b.kind == BlockKind::Class
                && !b.is_locked
                && !b.is_skipped
                && b.status == BlockStatus::Planned
                && b.start_at >= now
                && b.end_at <= before_deadline
        })
        .filter_map(|b| {
            let cid = b.course_id?;
            let course = course_map.get(&cid)?;
            if can_safely_skip(course, b.absence_weight.max(1)) {
                Some((b, *course))
            } else {
                None
            }
        })
        .collect();

    // Rank: highest safe skips remaining first, lowest course importance, longest useful duration
    eligible.sort_by(|(ba, ca), (bb, cb)| {
        let bud_a = compute_budget(ca);
        let bud_b = compute_budget(cb);
        bud_b
            .remaining_safe
            .cmp(&bud_a.remaining_safe)
            .then_with(|| ca.importance.cmp(&cb.importance))
            .then_with(|| bb.duration_minutes().cmp(&ba.duration_minutes()))
            .then_with(|| ba.start_at.cmp(&bb.start_at))
    });

    let mut suggestions = Vec::new();
    let mut freed_minutes = 0i64;

    for (block, course) in eligible {
        if freed_minutes >= needed_minutes {
            break;
        }

        let weight = block.absence_weight.max(1);
        let budget = compute_budget(course);
        let current_sim = *simulated_used.get(&course.id).unwrap_or(&course.absences_used);
        let after_used = current_sim + weight;
        let max_safe = budget.max_absences.saturating_sub(course.safety_buffer_classes);

        if after_used > max_safe {
            continue;
        }

        simulated_used.insert(course.id, after_used);
        let remaining_safe_after = max_safe.saturating_sub(after_used);

        let reason_pt = format!(
            "Libera {} min em {} (faltas após dispensa: {}/{}, margem segura restante: {})",
            block.duration_minutes(),
            course.name,
            after_used,
            budget.max_absences,
            remaining_safe_after
        );

        suggestions.push(ClassSkipCandidate {
            course_id: course.id,
            course_name: course.name.clone(),
            block_id: block.id,
            start_at: block.start_at,
            end_at: block.end_at,
            absence_weight: weight,
            absences_used_after: after_used,
            max_absences: budget.max_absences,
            remaining_safe_skips_after: remaining_safe_after,
            reason_pt,
        });

        freed_minutes += block.duration_minutes();
    }

    suggestions
}
