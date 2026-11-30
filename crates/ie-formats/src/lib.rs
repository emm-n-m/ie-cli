mod are;
mod bcs;
mod chr;
mod common;
mod cre;
mod dlg;
mod effects;
mod itm;
mod save;
mod spl;
mod sto;
mod verify;

use ie_core::{ResolverBundle, ResourceBytes, ResourceType};
use serde_json::Value;
use thiserror::Error;

pub use are::{AreaJson, parse_are};
pub use are::{AreaScalarPatch, patch_are_scalars};
pub use chr::{CharacterHeaderJson, CharacterJson, CharacterParseError, patch_chr_scalars};
pub use common::{RawDecoded, RawDecodedFlags};
pub use cre::{
    CreatureHeaderNames, CreatureItemInsertResult, CreatureItemWriteError, CreatureScalarPatch,
    NewItem, SlotChoice, add_item_to_cre, parse_cre_names, patch_cre_scalars,
};
pub use dlg::{
    DialogGraphOptions, DialogGraphStringMode, DialogJson, dialog_json_to_dot,
    dialog_json_to_mermaid, dialog_jsons_to_dot, dialog_jsons_to_mermaid, parse_dlg,
};
pub use save::{
    AddItemResult, GameStateJson, MemberSelector, SaveArchiveJson, add_item_to_save_gam, parse_gam,
    parse_sav,
};
pub use verify::{
    AreaSource, AreaSourceEntry, AreaSourceError, EntranceRegistry, VerifyCategory, VerifyIssue,
    VerifyOptions, VerifySeverity, build_entrance_registry, filter_issues, verify_are,
};

pub fn decode_to_json(
    resource: &ResourceBytes,
    resolvers: ResolverBundle<'_>,
) -> Result<Value, FormatError> {
    let resource_type = resource.metadata.resource_type;

    match resource_type {
        ResourceType::Are => {
            let area = are::parse_are(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.links,
            )?;
            serde_json::to_value(&area).map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Itm => {
            let item = itm::parse_itm_with_variant(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.strref,
                resource.metadata.game_variant,
            )?;
            serde_json::to_value(&item).map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Spl => {
            let spell = spl::parse_spl_with_variant(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.strref,
                resource.metadata.game_variant,
            )?;
            serde_json::to_value(&spell).map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Cre => {
            let creature = cre::parse_cre_with_variant(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.strref,
                resource.metadata.game_variant,
            )?;
            serde_json::to_value(&creature)
                .map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Chr => {
            let character = chr::parse_chr(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.strref,
                resource.metadata.game_variant,
            )?;
            serde_json::to_value(&character)
                .map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Sto => {
            let store = sto::parse_sto(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.strref,
            )?;
            serde_json::to_value(&store).map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Dlg => {
            let dialog = dlg::parse_dlg(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.strref,
            )?;
            serde_json::to_value(&dialog).map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Bcs => {
            let script = bcs::parse_bcs(
                &resource.bytes,
                &resource.metadata.resource_name,
                resolvers.ids,
            )?;
            serde_json::to_value(&script).map_err(|err| FormatError::Serialization(err.to_string()))
        }
        ResourceType::Unknown => Err(FormatError::UnsupportedResourceType),
    }
}

#[derive(Debug, Error)]
pub enum FormatError {
    #[error("resource decoding is not implemented yet for {0:?}")]
    NotImplemented(ResourceType),
    #[error("unsupported resource type")]
    UnsupportedResourceType,
    #[error("resource parsing failure: {0}")]
    Parse(String),
    #[error("JSON serialization failure: {0}")]
    Serialization(String),
}

impl From<serde_json::Error> for FormatError {
    fn from(err: serde_json::Error) -> Self {
        FormatError::Serialization(err.to_string())
    }
}
