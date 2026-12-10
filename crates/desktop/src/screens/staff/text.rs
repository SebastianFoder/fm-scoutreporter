//! The staff screens' copy (port of StaffCells.tsx's hooks): role names, summaries and group labels
//! in the language (core keeps them in English; FM's own role names come from `fm.staffRoles`, the
//! coaching-group coaches from `staff.roles.names`), scores, rating texts and descriptions.

use scoutreporter_core::settings::{ColourConfig, Thresholds};
use scoutreporter_core::staff::staff_attributes::{StaffAttributeGroup, StaffAttributeKey, StaffRating, band_for_value};
use scoutreporter_core::staff::staff_roles::{StaffRole, StaffRoleGroup, StaffRoleScore};
use scoutreporter_core::util::js_number_string;

use crate::ctx::Ctx;
use crate::i18n::{Tr, num, s};
use crate::store::keys;

/// How attribute cells read: FM26's words, or the 1-20 range.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ValueMode {
    #[default]
    Words,
    Numbers,
}

/// The active attribute colour profile's thresholds.
// MERGE: use the Ctx accessor (Players workstream) once it exists.
pub fn thresholds(ctx: &Ctx) -> Thresholds {
    ColourConfig::load(ctx.store.get(keys::ATTRIBUTE_COLOR_PROFILES)).thresholds()
}

/// "coach-set-pieces" -> "setPieces": the coaching role's key in `fm.coachingGroups`.
fn coaching_group_key(role_id: &str) -> String {
    let rest = role_id.strip_prefix("coach-").unwrap_or(role_id);
    let mut out = String::with_capacity(rest.len());
    let mut upper = false;
    for c in rest.chars() {
        if c == '-' {
            upper = true;
        } else if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// "12-14" with an en dash, or "20" for a one-value band.
pub fn band_range(min: u8, max: u8) -> String {
    if min == max { min.to_string() } else { format!("{min}\u{2013}{max}") }
}

/// Text for an attribute cell: the short word, or the 1-20 range (the exact number when known).
pub fn rating_text(r: &StaffRating, mode: ValueMode) -> String {
    match mode {
        ValueMode::Words => r.band.short.to_string(),
        ValueMode::Numbers if r.exact => js_number_string(r.value),
        ValueMode::Numbers => band_range(r.band.min, r.band.max),
    }
}

/// Full role name: "Coach: set pieces".
pub fn role_name(tr: &Tr, role: &StaffRole) -> String {
    let fm = format!("fm.staffRoles.{}", role.id);
    if tr.has(&fm) {
        return tr.t(&fm);
    }
    let own = format!("staff.roles.names.{}", role.id);
    if tr.has(&own) { tr.t(&own) } else { role.name.to_string() }
}

/// Coaching roles without "Coach:" ("Set pieces"), for lists already grouped under Coaching.
pub fn role_short_name(tr: &Tr, role: &StaffRole) -> String {
    let key = format!("fm.coachingGroups.{}", coaching_group_key(role.id));
    if role.group == StaffRoleGroup::Coaching && tr.has(&key) { tr.t(&key) } else { role_name(tr, role) }
}

pub fn role_summary(tr: &Tr, role: &StaffRole) -> String {
    let key = format!("staff.roles.summaries.{}", role.id);
    if tr.has(&key) { tr.t(&key) } else { role.summary.to_string() }
}

pub fn role_group(tr: &Tr, g: StaffRoleGroup) -> String {
    match g {
        StaffRoleGroup::Management => tr.t("staff.roles.groups.management"),
        StaffRoleGroup::RecruitmentAndAnalysis => tr.t("staff.roles.groups.recruitmentAndAnalysis"),
        StaffRoleGroup::Coaching => tr.t("fm.staffAttributeGroups.Coaching"),
        StaffRoleGroup::Medical => tr.t("fm.staffAttributeGroups.Medical"),
    }
}

pub fn attribute_group(tr: &Tr, g: StaffAttributeGroup) -> String {
    tr.t(&format!("fm.staffAttributeGroups.{g:?}"))
}

pub fn attribute_name(tr: &Tr, k: StaffAttributeKey) -> String {
    tr.t(&format!("fm.staffAttributes.{}", k.as_str()))
}

pub fn attribute_abbr(tr: &Tr, k: StaffAttributeKey) -> String {
    tr.t(&format!("fm.staffAttributeAbbr.{}", k.as_str()))
}

/// A role score with one decimal ("12.5" / "12,5").
pub fn score(tr: &Tr, score: f64) -> String {
    tr.fixed(score, 1)
}

/// "Good (12-14)" / "15 (Very Good)" for tooltips; the word is FM's own, as exported.
pub fn describe(tr: &Tr, r: &StaffRating) -> String {
    if r.exact {
        tr.f("staff.rating.exact", &[("value", num(r.value)), ("word", s(r.band.word))])
    } else {
        tr.f("staff.rating.word", &[("word", s(r.band.word)), ("range", s(band_range(r.band.min, r.band.max)))])
    }
}

/// The score cell's tooltip.
pub fn score_title(tr: &Tr, sc: &StaffRoleScore) -> String {
    let args = [("role", s(role_name(tr, sc.role))), ("score", s(score(tr, sc.score))), ("word", s(band_for_value(sc.score).word)), ("percent", num(sc.coverage))];
    if sc.coverage < 1.0 { tr.f("staff.score.partial", &args) } else { tr.f("staff.score.title", &args[..3]) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scoutreporter_core::staff::staff_attributes::parse_staff_rating;
    use scoutreporter_core::staff::staff_roles::{STAFF_ROLES, staff_role_by_id};
    use scoutreporter_i18n::Locale;

    #[test]
    fn role_and_rating_text() {
        let tr = Tr::new(Locale::En);
        let set = staff_role_by_id("coach-set-pieces").unwrap();
        assert_eq!(coaching_group_key("coach-attacking-tactical"), "attackingTactical");
        assert_eq!(role_name(&tr, set), "Coach: set pieces");
        assert_eq!(role_short_name(&tr, set), "Set pieces");
        assert_eq!(role_name(&tr, staff_role_by_id("coach-attacking-tactical").unwrap()), "Coach: attacking tactical");
        assert_eq!(role_group(&tr, StaffRoleGroup::RecruitmentAndAnalysis), "Recruitment and analysis");
        assert_eq!(attribute_group(&tr, StaffAttributeGroup::Knowledge), "Knowledge");
        assert_eq!(attribute_abbr(&tr, StaffAttributeKey::JudgingCurrentAbility), "JCA");
        let good = parse_staff_rating(Some("Good")).unwrap();
        assert_eq!(rating_text(&good, ValueMode::Words), "Good");
        assert_eq!(rating_text(&good, ValueMode::Numbers), "12\u{2013}14");
        assert_eq!(rating_text(&parse_staff_rating(Some("15")).unwrap(), ValueMode::Numbers), "15");
        assert_eq!(describe(&tr, &good), "Good (12\u{2013}14)");
        assert_eq!(describe(&tr, &parse_staff_rating(Some("15")).unwrap()), "15 (Very Good)");
        let sc = StaffRoleScore { role: set, score: 12.5, coverage: 0.8 };
        assert_eq!(score_title(&tr, &sc), "Coach: set pieces: 12.5 (Good). 80% of this role's weight was in the export");
        // Every role has a name and summary in every language.
        for locale in [Locale::En, Locale::Ar, Locale::Ja] {
            let tr = Tr::new(locale);
            for r in &STAFF_ROLES {
                assert!(!role_name(&tr, r).is_empty() && !role_summary(&tr, r).is_empty());
            }
        }
    }
}
