//! Weight profiles for Best XI and Squad analysis (the roles a slot can be scored on), and the
//! names these screens show for them.

use std::sync::Arc;

use scoutreporter_core::best_xi::roles::{Role, short_role};
use scoutreporter_core::settings::{load_weight_config, profile_name as core_profile_name};
use scoutreporter_core::weights::{BuiltIn, WeightProfile};

use crate::ctx::Ctx;
use crate::i18n::Tr;
use crate::store::keys;

/// Every weight profile, read once per change of the stored value.
#[derive(Clone, Debug, Default)]
pub struct Profiles {
    /// The stored value they were read from (None: never read).
    raw: Option<Option<String>>,
    pub list: Arc<Vec<WeightProfile>>,
    /// Bumped on every change (role scores cached per version).
    pub version: u64,
}

impl Profiles {
    /// Read the profiles again if the stored value changed; true when it did.
    pub fn refresh(&mut self, ctx: &Ctx) -> bool {
        // MERGE: use the Ctx accessor for the weight profiles (and its change marker) instead.
        let raw = ctx.store.get(keys::WEIGHT_PROFILES).map(str::to_string);
        if self.raw.as_ref() == Some(&raw) {
            return false;
        }
        self.list = Arc::new(load_weight_config(raw.as_deref()).profiles);
        self.raw = Some(raw);
        self.version += 1;
        true
    }
}

/// A profile's name for display (`useProfileName`): FM27 built-ins in the language.
pub fn profile_name(tr: &Tr, p: &WeightProfile) -> String {
    core_profile_name(p, |id| {
        let key = format!("fm.fm27Roles.{id}");
        tr.has(&key).then(|| tr.t(&key))
    })
}

/// A resolved role's name without "FM27 · " (`useRoleName`). `resolve_role` drops the built-in
/// mark, but only a profile whose id and name are still an FM27 default's is translated.
pub fn role_name(tr: &Tr, role: &Role) -> String {
    let p = WeightProfile { id: role.id.clone(), name: role.name.clone(), built_in: Some(BuiltIn::Fm27), ..Default::default() };
    short_role(&profile_name(tr, &p)).to_string()
}
