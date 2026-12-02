//! Mindustry packet ID table (build 160, official release).
//!
//! IDs 0..6 are the seven packets hard-registered in mindustry.net.Net.<clinit>.
//! IDs 7..172 are the generated `mindustry.gen.*CallPacket` classes, registered
//! by Call.registerPackets() in alphabetical class-name order. Extracted from
//! the game jar's bootstrap methods and cross-checked against all 156
//! *CallPacket classes.

pub const GAME_BUILD: i32 = 160;
pub const GAME_VERSION_TYPE: &str = "official";

pub const BASE_PACKETS: [&str; 7] = [
    "StreamBegin",            // 0
    "StreamChunk",            // 1
    "WorldStream",            // 2
    "ConnectPacket",          // 3
    "AssetRequirementStream", // 4
    "AssetStream",            // 5
    "TextureStream",          // 6
];

pub const CALL_PACKETS: [&str; 166] = [
    "AdminRequestCallPacket",
    "AnnounceCallPacket",
    "AssemblerDroneSpawnedCallPacket",
    "AssemblerUnitSpawnedCallPacket",
    "AutoDoorToggleCallPacket",
    "BeginBreakCallPacket",
    "BeginPlaceCallPacket",
    "BlockSnapshotCallPacket",
    "BuildDestroyedCallPacket",
    "BuildHealthUpdateCallPacket",
    "BuildingControlSelectCallPacket",
    "ClearItemsCallPacket",
    "ClearLiquidsCallPacket",
    "ClearObjectivesCallPacket",
    "ClientBinaryPacketReliableCallPacket",
    "ClientBinaryPacketUnreliableCallPacket",
    "ClientLogicDataReliableCallPacket",
    "ClientLogicDataUnreliableCallPacket",
    "ClientPacketReliableCallPacket",
    "ClientPacketUnreliableCallPacket",
    "ClientPlanSnapshotCallPacket",
    "ClientPlanSnapshotReceivedCallPacket",
    "ClientSnapshotCallPacket",
    "CommandBuildingCallPacket",
    "CommandUnitsCallPacket",
    "CompleteObjectiveCallPacket",
    "ConnectCallPacket",
    "ConnectConfirmCallPacket",
    "ConstructFinishCallPacket",
    "CopyToClipboardCallPacket",
    "CreateBulletCallPacket",
    "CreateMarkerCallPacket",
    "CreateWeatherCallPacket",
    "DebugStatusClientCallPacket",
    "DebugStatusClientUnreliableCallPacket",
    "DeconstructFinishCallPacket",
    "DeletePlansCallPacket",
    "DestroyPayloadCallPacket",
    "DropItemCallPacket",
    "EffectCallPacket",
    "EffectCallPacket2",
    "EffectReliableCallPacket",
    "EntitySnapshotCallPacket",
    "FillTileBlocksCallPacket",
    "FillTileFloorsCallPacket",
    "FillTileOverlaysCallPacket",
    "FollowUpMenuCallPacket",
    "GameOverCallPacket",
    "HiddenSnapshotCallPacket",
    "HideFollowUpMenuCallPacket",
    "HideHudTextCallPacket",
    "HideMenuBuilderCallPacket",
    "InfoMessageCallPacket",
    "InfoPopupCallPacket",
    "InfoPopupCallPacket2",
    "InfoPopupReliableCallPacket",
    "InfoPopupReliableCallPacket2",
    "InfoToastCallPacket",
    "KickCallPacket",
    "KickCallPacket2",
    "LabelCallPacket",
    "LabelCallPacket2",
    "LabelCallPacket3",
    "LabelReliableCallPacket",
    "LabelReliableCallPacket2",
    "LabelReliableCallPacket3",
    "LandingPadLandedCallPacket",
    "LogicExplosionCallPacket",
    "MenuCallPacket",
    "MenuBuilderCallPacket",
    "MenuBuilderChooseCallPacket",
    "MenuBuilderUpdateCallPacket",
    "MenuChooseCallPacket",
    "OpenURICallPacket",
    "PayloadDroppedCallPacket",
    "PickedBuildPayloadCallPacket",
    "PickedUnitPayloadCallPacket",
    "PingCallPacket",
    "PingLocationCallPacket",
    "PingResponseCallPacket",
    "PlayMusicCallPacket",
    "PlayerDisconnectCallPacket",
    "PlayerSpawnCallPacket",
    "RemoveMarkerCallPacket",
    "RemoveQueueBlockCallPacket",
    "RemoveTileCallPacket",
    "RemoveWorldLabelCallPacket",
    "RequestAssetsCallPacket",
    "RequestBlockSnapshotCallPacket",
    "RequestBuildPayloadCallPacket",
    "RequestDebugStatusCallPacket",
    "RequestDropPayloadCallPacket",
    "RequestItemCallPacket",
    "RequestUnitPayloadCallPacket",
    "RequestWorldCallPacket",
    "ResearchedCallPacket",
    "RotateBlockCallPacket",
    "SectorCaptureCallPacket",
    "SendChatMessageCallPacket",
    "SendMessageCallPacket",
    "SendMessageCallPacket2",
    "ServerBinaryPacketReliableCallPacket",
    "ServerBinaryPacketUnreliableCallPacket",
    "ServerPacketReliableCallPacket",
    "ServerPacketUnreliableCallPacket",
    "SetCameraPositionCallPacket",
    "SetFlagCallPacket",
    "SetFloorCallPacket",
    "SetHudTextCallPacket",
    "SetHudTextReliableCallPacket",
    "SetItemCallPacket",
    "SetItemsCallPacket",
    "SetLiquidCallPacket",
    "SetLiquidsCallPacket",
    "SetMapAreaCallPacket",
    "SetObjectivesCallPacket",
    "SetOverlayCallPacket",
    "SetPlayerTeamEditorCallPacket",
    "SetPositionCallPacket",
    "SetRuleCallPacket",
    "SetRulesCallPacket",
    "SetTeamCallPacket",
    "SetTeamsCallPacket",
    "SetTileCallPacket",
    "SetTileBlocksCallPacket",
    "SetTileFloorsCallPacket",
    "SetTileItemsCallPacket",
    "SetTileLiquidsCallPacket",
    "SetTileOverlaysCallPacket",
    "SetUnitCommandCallPacket",
    "SetUnitStanceCallPacket",
    "SoundCallPacket",
    "SoundAtCallPacket",
    "SpawnEffectCallPacket",
    "StateSnapshotCallPacket",
    "SyncVariableCallPacket",
    "TakeItemsCallPacket",
    "TextInputCallPacket",
    "TextInputCallPacket2",
    "TextInputResultCallPacket",
    "TileConfigCallPacket",
    "TileTapCallPacket",
    "TraceInfoCallPacket",
    "TransferInventoryCallPacket",
    "TransferItemEffectCallPacket",
    "TransferItemToCallPacket",
    "TransferItemToUnitCallPacket",
    "UnitBlockSpawnCallPacket",
    "UnitBuildingControlSelectCallPacket",
    "UnitCapDeathCallPacket",
    "UnitClearCallPacket",
    "UnitControlCallPacket",
    "UnitDeathCallPacket",
    "UnitDespawnCallPacket",
    "UnitDestroyCallPacket",
    "UnitEnteredPayloadCallPacket",
    "UnitEnvDeathCallPacket",
    "UnitSafeDeathCallPacket",
    "UnitSpawnCallPacket",
    "UnitTetherBlockSpawnedCallPacket",
    "UpdateGameOverCallPacket",
    "UpdateMarkerCallPacket",
    "UpdateMarkerTextCallPacket",
    "UpdateMarkerTextureCallPacket",
    "WarningToastCallPacket",
    "WorldDataBeginCallPacket",
];

/// Get numeric packet ID by class name (case-sensitive).
pub fn packet_id(name: &str) -> Option<u8> {
    if let Some(i) = BASE_PACKETS.iter().position(|&n| n == name) {
        return Some(i as u8);
    }
    CALL_PACKETS.iter().position(|&n| n == name).map(|i| (7 + i) as u8)
}

/// Get class name by numeric ID.
pub fn packet_name(id: u8) -> String {
    let i = id as usize;
    if i < BASE_PACKETS.len() {
        return BASE_PACKETS[i].to_string();
    }
    CALL_PACKETS.get(i - 7).map(|s| s.to_string())
        .unwrap_or_else(|| format!("Unknown({})", id))
}

pub const FRAMEWORK_MARKER: u8 = 0xFE;
pub const FW_PING: u8 = 0;
pub const FW_DISCOVER_HOST: u8 = 1;
pub const FW_KEEPALIVE: u8 = 2;
pub const FW_REGISTER_UDP: u8 = 3;
pub const FW_REGISTER_TCP: u8 = 4;

pub const ID_CONNECT: u8 = 3;
pub const ID_CONNECT_CONFIRM: u8 = 34;
pub const ID_KICK: u8 = 65;
pub const ID_PING: u8 = 84;
pub const ID_SEND_CHAT: u8 = 105;
pub const ID_SEND_MESSAGE: u8 = 106;
pub const ID_STATE_SNAPSHOT: u8 = 141;
pub const ID_WORLD_DATA_BEGIN: u8 = 172;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn table_size() {
        assert_eq!(BASE_PACKETS.len() + CALL_PACKETS.len(), 173);
    }
    #[test]
    fn key_ids() {
        assert_eq!(packet_id("ConnectPacket"), Some(3));
        assert_eq!(packet_id("SendChatMessageCallPacket"), Some(105));
        assert_eq!(packet_id("ClientSnapshotCallPacket"), Some(29));
        assert_eq!(packet_id("ConnectConfirmCallPacket"), Some(34));
        assert_eq!(packet_id("WorldDataBeginCallPacket"), Some(172));
        assert_eq!(packet_name(3), "ConnectPacket");
        assert_eq!(packet_name(105), "SendChatMessageCallPacket");
    }
}
