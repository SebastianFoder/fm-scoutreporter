//! Port of fm27/fm27.test.ts.

mod common;
use common::{fixture, sorted};
use scoutreporter_core::AttributeKey::{self, *};
use scoutreporter_core::best_xi::formations::default_slot_role;
use scoutreporter_core::fm27::benchmarks::{
    FM27_ROLES, Fm27Role, age_benchmark, best_fm27_role, fm27_benchmark_profiles, fm27_role_scores,
};
use scoutreporter_core::fm27::ca_costs::PositionGroup::{self, *};
use scoutreporter_core::fm27::development::{AdviceTone, development_plan};
use scoutreporter_core::fm27::fm_scoring_weights::FM_SCORING_FM27_WEIGHTS;
use scoutreporter_core::fm27::match_lab::{MatchLabPosition, derive_goalkeeper_weights, derive_outfield_weights};
use scoutreporter_core::fm27::positions::parse_position_groups;
use scoutreporter_core::fm27::potential::{
    CaModelSet, calibrate_ca_model, compute_dataset_potentials, default_ca_model, growth_rates, project_potential,
};
use scoutreporter_core::fm27::profile_migration::{StoredWeightConfig, WEIGHT_SEED_VERSION, migrate_weight_config};
use scoutreporter_core::fm27::training::CoachingGroupId;
use scoutreporter_core::grades::{GRADE_SCALE, GradeTier, grade_for};
use scoutreporter_core::parser::csv_parser::parse_players_csv;
use scoutreporter_core::position_slots::PositionSlot;
use scoutreporter_core::weights::{AttributeWeights, BuiltIn, WeightEmphasis, WeightProfile};
use scoutreporter_core::{Attributes, Player, PlayerAttributes};

#[test]
fn parse_position_groups_maps_fm_position_strings_to_ca_cost_groups() {
    assert_eq!(parse_position_groups("GK"), [GK]);
    assert_eq!(parse_position_groups("D (C)"), [CB]);
    assert_eq!(parse_position_groups("D (RLC)"), [CB, FB]);
    assert_eq!(parse_position_groups("D/WB (R), DM, M (C)"), [FB, WB, DM, CM]);
    assert_eq!(parse_position_groups("M/AM (R), ST (C)"), [WM, AMW, ST]);
    assert_eq!(parse_position_groups("AM (RLC), ST (C)"), [AMC, AMW, ST]);
    assert_eq!(parse_position_groups(""), Vec::<PositionGroup>::new());
}

#[test]
fn ca_cost_table_only_uses_known_attribute_keys() {
    for g in PositionGroup::ALL {
        for (k, _) in g.ca_costs() {
            assert!(AttributeKey::ALL.contains(k), "{k}");
        }
        // No key twice in a table.
        let keys: Vec<_> = g.ca_costs().iter().map(|(k, _)| *k).collect();
        assert_eq!(sorted(&keys).windows(2).filter(|w| w[0] == w[1]).count(), 0, "{g}");
    }
}

#[test]
fn ca_model_fits_the_fm27_hidden_attributes_export_closely() {
    let players = parse_players_csv(&fixture("attribute-fm27-hidden.csv"));
    let models = calibrate_ca_model(&players);
    let gk = models.by_group(GK).unwrap_or(&models.global);
    assert_eq!(gk.n, 109);
    assert!(gk.r.unwrap_or(0.0) > 0.98, "r={:?}", gk.r);
    assert!(gk.rmse.unwrap_or(99.0) < 3.0, "rmse={:?}", gk.rmse);
}

fn with_attrs(p: &PlayerAttributes, attrs: &Attributes) -> PlayerAttributes {
    PlayerAttributes { attrs: *attrs, ..p.clone() }
}

fn with_ability(p: &PlayerAttributes, ca: i16, pa: i16) -> PlayerAttributes {
    PlayerAttributes { current_ability: Some(ca), potential_ability: Some(pa), ..p.clone() }
}

#[test]
fn project_potential_reaches_pa_and_never_lowers_an_attribute() {
    let players = parse_players_csv(&fixture("attribute-fm27-hidden.csv"));
    let d = compute_dataset_potentials(&players);
    assert_eq!(d.by_id(&players).len(), players.len());

    for (p, proj) in players.iter().zip(&d.projections) {
        let proj = proj.as_ref().expect("every keeper has CA and PA");
        for k in AttributeKey::ALL {
            assert!(proj.attributes[k] >= p.attr(k), "{} {k}", p.player);
            assert!(proj.attributes[k] <= 20);
        }
        // Personality attributes stay put.
        assert_eq!(proj.attributes[Determination], p.attr(Determination));
    }

    // The projected attributes should be worth about PA under the same model (within rounding + fit error).
    let shirkey = players.iter().find(|p| p.player == "Mason Shirkey").unwrap();
    let proj = project_potential(shirkey, &d.models).unwrap();
    let projected = with_attrs(shirkey, &proj.attributes);
    let at_pa = project_potential(&with_ability(&projected, 1, 1), &d.models).unwrap();
    let gain = at_pa.predicted_ca - proj.predicted_ca;
    let expected = (shirkey.potential_ability.unwrap() - shirkey.current_ability.unwrap()) as f64;
    assert!((gain - expected).abs() < 4.0, "gain={gain}");
    assert!(proj.attributes[Reflexes] > shirkey.attr(Reflexes));
}

#[test]
fn growth_rates_follow_the_training_test() {
    let st = growth_rates(&[ST], 18.0);
    let cb = growth_rates(&[CB], 18.0);
    assert!(st[Finishing] > cb[Finishing]);
    assert!(cb[Marking] > st[Marking]);
    for k in [Determination, Aggression, Bravery] {
        assert_eq!(st[k], 0.0);
        assert_eq!(growth_rates(&[GK], 18.0)[k], 0.0);
    }
    // Outfielders never grow goalkeeping attributes; keepers do not grow outfield finishing.
    assert_eq!(st[Reflexes], 0.0);
    assert_eq!(growth_rates(&[GK], 18.0)[Finishing], 0.0);
    assert!(growth_rates(&[GK], 18.0)[Reflexes] > 0.0);
    // At 24 a keeper's physicals still grow at full rate; an outfielder's have slowed.
    assert_eq!(growth_rates(&[GK], 24.0)[Agility] / growth_rates(&[GK], 18.0)[Agility], 1.0);
    assert!(growth_rates(&[CM], 24.0)[Agility] < growth_rates(&[CM], 18.0)[Agility]);
}

#[test]
fn outfield_projection_reaches_pa_under_the_ca_model() {
    let players = parse_players_csv(&fixture("attribute-fm27-outfield.csv"));
    let models = CaModelSet::new(default_ca_model());
    let base = &players[0];
    let now = project_potential(&with_ability(base, 100, 100), &models).unwrap();
    let ca = scoutreporter_core::util::js_round(now.predicted_ca) as i16;
    let proj = project_potential(&with_ability(base, ca, ca + 30), &models).unwrap();
    let after = project_potential(&with_ability(&with_attrs(base, &proj.attributes), 1, 1), &models).unwrap();
    let gain = after.predicted_ca - now.predicted_ca;
    assert!((gain - 30.0).abs() < 4.0, "gain={gain}");
    assert_eq!(proj.attributes[Handling], base.attr(Handling));
    assert!(proj.attributes[Pace] > base.attr(Pace));
}

#[test]
fn development_plan_gives_position_aware_advice() {
    let outfield = parse_players_csv(&fixture("attribute-fm27-outfield.csv"));
    let raw = PlayerAttributes { professionalism: Some(7), ..with_ability(&outfield[0], 100, 140) };
    let plan = development_plan(&Player::new(raw.clone()));
    assert_eq!(plan.focus.name, "Quickness");
    assert!(plan.training_role.name.contains("Attacking Midfielder"));
    let sessions = plan.sessions.as_ref().unwrap();
    assert_eq!(sessions.len(), 6);
    assert_eq!(sessions[0].relative, 1.0);
    assert!(plan.items.iter().any(|i| i.id == "prof" && i.tone == AdviceTone::Warning));
    let share: f64 = plan.coaching.iter().map(|c| c.share).sum();
    assert!(share > 0.9 && share <= 1.0001, "share={share}");

    let cb_raw = PlayerAttributes { position: "D (C)".into(), ..raw.clone() };
    assert!(development_plan(&Player::new(cb_raw)).training_role.name.contains("Defensive Midfielder"));

    let keepers = parse_players_csv(&fixture("attribute-fm27-hidden.csv"));
    let d = compute_dataset_potentials(&keepers);
    let gk = Player { raw: keepers[0].clone(), potential: d.projections[0].clone() };
    let gk_plan = development_plan(&gk);
    assert!(gk_plan.sessions.is_none());
    assert_eq!(gk_plan.end_age, 27);
    let mut ids: Vec<String> = gk_plan.coaching.iter().map(|c| format!("{:?}", c.group.id)).collect();
    ids.sort();
    assert_eq!(ids, [format!("{:?}", CoachingGroupId::Fitness), format!("{:?}", CoachingGroupId::Goalkeeping)]);

    let veteran = PlayerAttributes { age: 26, ..raw };
    let v_plan = development_plan(&Player::new(veteran));
    assert!(v_plan.items.iter().any(|i| i.id == "gap" && i.tone == AdviceTone::Warning));
}

#[test]
fn project_potential_returns_none_without_ca_pa() {
    let players = parse_players_csv(&fixture("attribute-fm27-outfield.csv"));
    assert!(!compute_dataset_potentials(&players).available);
}

#[test]
fn fm27_benchmark_helpers() {
    assert_eq!(fm27_benchmark_profiles().len(), 6);
    let roles: Vec<Fm27Role> = fm27_role_scores(|_| 12.0, false).iter().map(|r| r.role).collect();
    assert_eq!(roles, [Fm27Role::CB, Fm27Role::WB, Fm27Role::DM, Fm27Role::Ten, Fm27Role::Nine]);
    let gk: Vec<Fm27Role> = fm27_role_scores(|_| 12.0, true).iter().map(|r| r.role).collect();
    assert_eq!(gk, [Fm27Role::GK]);
    assert_eq!(age_benchmark(14.0), 10.3);
    assert_eq!(age_benchmark(19.0), 12.6);
    assert_eq!(age_benchmark(31.0), 13.8);
    assert_eq!(best_fm27_role(|_| 15.0, false).score, 15.0);
}

#[test]
fn grade_scale_anchored_on_the_prime_benchmark() {
    assert_eq!(grade_for(13.8).grade, "B-");
    assert_eq!(grade_for(13.5).grade, "B-");
    assert_eq!(grade_for(13.49).grade, "C+");
    assert_eq!(grade_for(16.0).grade, "A+");
    assert_eq!(grade_for(16.5).grade, "S");
    assert_eq!(grade_for(17.2).grade, "S+");
    assert_eq!(grade_for(19.0).grade, "S++");
    assert_eq!(grade_for(10.49).grade, "F");
    assert_eq!(grade_for(1.0).tier, GradeTier::F);
    // Every step is 0.5 below the one above it.
    for i in 1..GRADE_SCALE.len() - 1 {
        assert_eq!(GRADE_SCALE[i - 1].min - GRADE_SCALE[i].min, 0.5);
    }
}

#[test]
fn fm27_role_weights_are_match_lab_study_13b_under_the_documented_rule() {
    for r in &FM27_ROLES {
        let derived = match r.role {
            Fm27Role::GK => derive_goalkeeper_weights(),
            Fm27Role::CB => derive_outfield_weights(MatchLabPosition::CB),
            Fm27Role::WB => derive_outfield_weights(MatchLabPosition::FB),
            Fm27Role::DM => derive_outfield_weights(MatchLabPosition::DM),
            Fm27Role::Ten => derive_outfield_weights(MatchLabPosition::AM),
            Fm27Role::Nine => derive_outfield_weights(MatchLabPosition::ST),
        };
        assert_eq!(r.weights(), derived, "{}", r.role);
        assert_eq!(r.weights.iter().map(|w| w.1).fold(0.0, f64::max), 10.0, "{}", r.role);
    }
    // The study's headline differences survive the rule.
    let w = |role: Fm27Role| role.def();
    assert_eq!(w(Fm27Role::CB).weight(JumpingReach), Some(10.0));
    assert_eq!(w(Fm27Role::DM).weight(JumpingReach), None);
    assert_eq!(w(Fm27Role::Nine).weight(Finishing), Some(6.0));
    let mut gk_keys: Vec<&str> = w(Fm27Role::GK).weights.iter().map(|(k, _)| k.as_str()).collect();
    gk_keys.sort();
    assert_eq!(gk_keys, ["acceleration", "aerialReach", "agility", "determination", "reflexes"]);
}

#[test]
fn best_xi_slots_use_the_split_wb_and_dm_roles() {
    assert_eq!(default_slot_role(PositionSlot::DR), Fm27Role::WB);
    assert_eq!(default_slot_role(PositionSlot::WBL), Fm27Role::WB);
    assert_eq!(default_slot_role(PositionSlot::DM), Fm27Role::DM);
    assert_eq!(default_slot_role(PositionSlot::MC), Fm27Role::DM);
    for s in PositionSlot::ALL {
        assert!(FM27_ROLES.iter().any(|r| r.role == default_slot_role(s)));
    }
}

fn profile(
    id: &str,
    name: &str,
    weights: AttributeWeights,
    emphasis: Option<WeightEmphasis>,
    built_in: Option<BuiltIn>,
) -> WeightProfile {
    WeightProfile {
        id: id.into(),
        name: name.into(),
        description: None,
        weights,
        emphasis,
        built_in,
        extra: Default::default(),
    }
}

/// A v1 saved config: Default plus the five fm-scoring profiles as WeightConfig stored them.
fn v1_config() -> StoredWeightConfig {
    let name = |id: &str| match id {
        "fm27-cb" => "FM27 · Centre-back",
        "fm27-wb6" => "FM27 · Wing-back / DM (6)",
        "fm27-10" => "FM27 · Attacker / Winger (10)",
        "fm27-9" => "FM27 · Striker (9)",
        _ => "FM27 · Goalkeeper",
    };
    let mut profiles = vec![profile("default", "Default", AttributeWeights::new(), Some(WeightEmphasis::Linear), None)];
    for (id, weights) in FM_SCORING_FM27_WEIGHTS {
        let mut w = AttributeWeights::from_pairs(weights);
        w.set(Crossing, 0.0);
        w.set(Marking, 0.0);
        profiles.push(profile(id, name(id), w, Some(WeightEmphasis::Linear), Some(BuiltIn::Fm27)));
    }
    profiles.push(profile(
        "profile-1",
        "Mine",
        AttributeWeights::from_pairs(&[(Pace, 3.0)]),
        Some(WeightEmphasis::Squared),
        None,
    ));
    StoredWeightConfig { active_id: "fm27-wb6".into(), profiles, seeded: Some(1) }
}

fn ids(c: &StoredWeightConfig) -> Vec<&str> {
    c.profiles.iter().map(|p| p.id.as_str()).collect()
}

#[test]
fn saved_fm_scoring_profiles_move_to_the_match_lab_benchmarks() {
    let out = migrate_weight_config(v1_config());
    assert_eq!(out.seeded, Some(WEIGHT_SEED_VERSION));
    assert_eq!(ids(&out), ["default", "fm27-cb", "fm27-wb", "fm27-dm", "fm27-10", "fm27-9", "fm27-gk", "profile-1"]);
    assert_eq!(out.active_id, "fm27-wb");
    let bench = fm27_benchmark_profiles();
    for p in out.profiles.iter().filter(|p| p.built_in.is_some()) {
        assert_eq!(p.weights, bench.iter().find(|b| b.id == p.id).unwrap().weights, "{}", p.id);
    }
    assert_eq!(out.profiles.last(), v1_config().profiles.last());
    // Idempotent.
    assert_eq!(migrate_weight_config(out.clone()), out);
    // And it survives a JSON round trip unchanged.
    let json = serde_json::to_string(&out).unwrap();
    assert_eq!(serde_json::from_str::<StoredWeightConfig>(&json).unwrap(), out);
}

#[test]
fn edited_fm_scoring_profiles_keep_the_users_weights() {
    let mut config = v1_config();
    config.active_id = "fm27-9".into();
    for p in &mut config.profiles {
        if p.id == "fm27-wb6" || p.id == "fm27-9" {
            p.weights.set(Pace, 9.0);
        }
    }
    config.profiles.retain(|p| p.id != "fm27-gk"); // deleted by the user: stays deleted
    let out = migrate_weight_config(config);
    assert_eq!(ids(&out), ["default", "fm27-cb", "fm27-wb", "fm27-dm", "fm27-wb6", "fm27-10", "fm27-9", "profile-1"]);
    let wb6 = out.profiles.iter().find(|p| p.id == "fm27-wb6").unwrap();
    assert_eq!(wb6.built_in, None);
    assert_eq!(wb6.name, "Wing-back / DM (6), edited");
    assert_eq!(wb6.weights.get(Pace), Some(9.0));
    let striker = out.profiles.iter().find(|p| p.id == "fm27-9").unwrap();
    assert_eq!(striker.built_in, Some(BuiltIn::Fm27));
    assert_eq!(striker.weights.get(Pace), Some(9.0));
    assert_eq!(out.active_id, "fm27-9");
}

#[test]
fn a_config_from_before_any_seeding_gets_every_match_lab_benchmark() {
    let out = migrate_weight_config(StoredWeightConfig {
        active_id: "default".into(),
        profiles: vec![profile("default", "Default", AttributeWeights::new(), None, None)],
        seeded: None,
    });
    let mut expected = vec!["default"];
    expected.extend(FM27_ROLES.iter().map(|r| r.profile_id));
    assert_eq!(ids(&out), expected);
    assert_eq!(out.active_id, "default");
}
