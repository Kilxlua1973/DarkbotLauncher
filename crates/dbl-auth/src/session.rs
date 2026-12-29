//! A valid game session and the safe account view for the UI.

use dbl_core::account::{Account, AccountStatus, SkinModel};
use serde::Serialize;

use crate::Secret;

/// Everything the game launch needs. Lives only in Rust; never serialized.
#[derive(Debug, Clone)]
pub struct Session {
    pub account: Account,
    pub access_token: Secret,
    pub xuid: Option<String>,
    /// Offline start: online servers and Realms will not work in this session.
    pub offline: bool,
}

/// What the UI may know about an account. Contains no tokens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSummary {
    pub id: String,
    pub mc_uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
    pub skin_model: SkinModel,
    pub cape_url: Option<String>,
    pub status: AccountStatus,
    pub active: bool,
    pub last_verified_at: Option<i64>,
    /// May this account start an installed instance without internet?
    pub can_play_offline: bool,
}

impl AccountSummary {
    pub fn from_account(a: &Account, active_id: Option<&str>) -> Self {
        Self {
            id: a.id.clone(),
            mc_uuid: a.mc_uuid.clone(),
            name: a.name.clone(),
            skin_url: a.skin_url.clone(),
            skin_model: a.skin_model,
            cape_url: a.cape_url.clone(),
            status: a.status,
            active: active_id == Some(a.id.as_str()),
            last_verified_at: a.last_verified_at,
            can_play_offline: may_play_offline(a),
        }
    }
}

/// Offline start only for an account this launcher verified online as owning the game.
pub fn may_play_offline(a: &Account) -> bool {
    a.last_verified_at.is_some() && a.status == AccountStatus::Ready
}
