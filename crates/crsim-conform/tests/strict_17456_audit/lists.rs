//! The column-coverage audit's lists (column_coverage.rs).

/// Tables whose loaders refuse a row that sets a column they neither read nor list as presentation,
/// inert or pending (`row_reader::with_unread`, buff_records MODELLED_BUFF_COLUMNS), or whose rows
/// mode_gate compares column by column against the Ladder row's.
pub const LOADER_GUARDED: [(&str, &str); 9] = [
    ("characters", "unit_records/build.rs with_unread"),
    ("buildings", "unit_records/build.rs with_unread"),
    ("area_effect_objects", "area_effect_records.rs with_unread"),
    ("projectiles", "projectile_records.rs with_unread"),
    ("character_abilities", "unit_records/ability.rs with_unread"),
    ("game_object_filters", "filter_records.rs tracking"),
    ("character_buffs", "buff_records.rs MODELLED_BUFF_COLUMNS"),
    ("game_modes", "mode_gate.rs battle_differences (outside_the_battle names the rest)"),
    ("battle_timelines", "mode_gate.rs timeline_difference"),
];

const REPLAY_IDS: &str = "a replay's global ids: table id x IDS_PER_TABLE + row index (replay_scenario/rows.rs)";

/// Tables whose row index crsim reads (`GameRow::index`), and why the index means the same in every
/// version; anything else must be looked up by name, as a shifted index would silently change it.
pub const INDEXED: [(&str, &str); 14] = [
    ("augments", "the table order a side's pool is built in, as libg 0xff9084 walks it (augment/config.rs)"),
    ("locations", REPLAY_IDS),
    ("game_tags", "the tag's bit, as the client's tag masks use it (battle_world/setup.rs)"),
    ("variables", "a key for the variable's start, looked up by name (battle_world/setup.rs)"),
    ("exp_levels", "the king level, index = level - 1 (replay_scenario/header.rs)"),
    ("spells_characters", REPLAY_IDS),
    ("spells_buildings", REPLAY_IDS),
    ("spells_other", REPLAY_IDS),
    ("spells_evolved", REPLAY_IDS),
    ("spells_hero_form", REPLAY_IDS),
    ("support_cards", REPLAY_IDS),
    ("game_modes", REPLAY_IDS),
    ("arenas", REPLAY_IDS),
    ("arenas_alt", REPLAY_IDS),
];

/// Columns read only to refuse a value crsim does not play: (table, column, refusal site).
pub const REFUSED: [(&str, &str, &str); 3] = [
    ("locations", "WinCondition", "battle_records/modes.rs check_win_conditions"),
    ("spells_augment", "PostSpawnAction", "card_records.rs check_augment_play"),
    ("spells_augment", "ProjectileAngle", "card_records.rs check_augment_play"),
];

type Group = (&'static str, &'static [(&'static str, &'static [&'static str])]);

/// arenas and arenas_alt (the seasonal arenas) share their columns.
const ARENA_PRESENTATION: &[&str] = &[
    "BackgroundExportName", "BackgroundOverlayExportName", "BackgroundSWF", "BgGlow", "Glow", "IconExportName",
    "IconSWF", "LeagueArenaExportName", "LeagueArenaSWF", "LeagueBadgeOffsetY", "MinScale", "SubtitleTID", "TID",
    "Water", "WaterParamMapFilename",
];

const ARENA_META: &[&str] = &[
    "Arena", "BattleRewardGold", "BoostTimeH", "ChestArena", "ChestRewardMultiplier", "ChestWildcardPercent100Champion",
    "ChestWildcardPercent100Common", "ChestWildcardPercent100Epic", "ChestWildcardPercent100Legendary",
    "ChestWildcardPercent100Rare", "ChestWildcardsEnabled", "DailyDonationCapacityLimit", "DemoteTrophyLimit",
    "DisableIn2v2", "FixedTowerSkinSet", "IsInUse", "League", "LoseTrophyPercentage", "LoseTrophyScore",
    "MatchmakingMaxSeconds", "MatchmakingMaxTrophyDelta", "MatchmakingMinTrophyDelta", "MaxDonationCountCommon",
    "MaxDonationCountEpic", "MaxDonationCountRare", "PVEArena", "ReachedBoost", "Realm", "RequestSize",
    "RequiredKingLevel", "ShopChestRewardMultiplier", "ThreeVsThreeLocation", "TrainingCamp",
    "TrophyLimit", "TrophyRoad", "TvArena", "WinTrophyPercentage", "WinTrophyScore",
];

/// Read only for a location id outside the locations table (replay_scenario/location.rs).
const ARENA_LOCATIONS: &[&str] = &["PvpLocation", "TeamVsTeamLocation"];

const ROW_KEY: Group = ("the row's name, which GameRow::name reads", &[
    ("arenas", &["Name"]), ("arenas_alt", &["Name"]), ("draft_deck", &["Name"]), ("exp_levels", &["Name"]), ("game_tags", &["Name"]),
    ("globals", &["Name"]), ("locations", &["Name"]), ("npcs", &["Name"]), ("pick_cards", &["Name"]),
    ("predefined_decks", &["Name"]), ("rarities", &["Name"]), ("spell_sets", &["Name"]),
    ("spells_buildings", &["Name"]), ("spells_characters", &["Name"]), ("spells_evolved", &["Name"]),
    ("spells_hero_form", &["Name"]), ("spells_other", &["Name"]),
]);

const PRESENTATION: Group = ("presentation: art, sound, effects, text ids and icons the client draws", &[
    ("arenas", ARENA_PRESENTATION),
    ("arenas_alt", ARENA_PRESENTATION),
    ("game_tags", &["Description", "Note"]),
    ("locations", &[
        "AmbientSound", "CloudCount", "CloudExportName", "CloudFileName", "CloudMaxAlpha", "CloudMaxScale",
        "CloudMaxSpeed", "CloudMinAlpha", "CloudMinScale", "CloudMinSpeed", "CloudRandomFlip", "CrowdEffects",
        "ExtraTimeMusic", "FileName", "LegacyGlobalId", "LoopingEffect", "LoopingEffectFinalMinute",
        "LoopingEffectOvertime", "LoopingEffectOvertimeSide", "LoopingEffectRegularTime", "MusicOverride",
        "ReflectionBlue", "ReflectionGreen", "ReflectionRed", "ShadowA", "ShadowB", "ShadowG", "ShadowOffsetX",
        "ShadowOffsetY", "ShadowR", "Sound", "WalkEffectOvertime",
    ]),
    ("npcs", &["BannerBG", "BannerFG", "OwnTowerDestroyedTaunt", "StartTaunt", "TID"]),
    ("predefined_decks", &["TID"]),
    ("rarities", &[
        "AppearEffect", "Blue", "BuySound", "CardCappedLevelBgExportName", "CardCappedLevelBgFrameIdx",
        "CardEvoCappedLevelBgExportName", "CardGlowInstanceName", "CardHeroCappedLevelBgExportName",
        "CardTxtBgFrameIdx", "CastEffect", "EvoLevelColor", "FormTopDiamondExportName", "GoldFrameExportName", "Green",
        "IconExportName", "IconSWF", "LoopEffect", "QuestionMarkCenteredExportName", "QuestionMarkColoredExportName",
        "QuestionMarkExportName", "Red", "RotateExportName", "SpellAvailableSound", "SpellSelectedSound", "TID",
        "TokenExportName", "TokenFlyingIconExportName", "TokenFlyingIconSWF", "TokenSWF",
    ]),
    ("spell_sets", &["TID"]),
    ("spells_buildings", &[
        "CastSound", "HideRadiusIndicator", "HighresImage", "HighresPlaceholderAsset", "IconFile", "IconSWF", "TID",
        "TID_INFO",
    ]),
    ("spells_characters", &[
        "CastSound", "Effect", "HighresImage", "HighresPlaceholderAsset", "IconFile", "IconSWF", "TID", "TID_INFO",
        "IndicatorEffect", "IndicatorFileName",
    ]),
    ("spells_evolved", &[
        "CastSound", "Effect", "HighresImage", "HighresPlaceholderAsset", "IconFile", "IconSWF", "TID", "TID_INFO",
        "IndicatorEffect", "IndicatorFileName", "BattleIconFile", "EvoShardImageScale", "HideRadiusIndicator",
        "TargetIndicatorType",
    ]),
    ("spells_hero_form", &[
        "CastSound", "Effect", "HighresImage", "HighresPlaceholderAsset", "IconFile", "IconSWF", "TID", "TID_INFO",
        "IndicatorEffect", "IndicatorFileName", "CollectionPrefabAsset", "HideRadiusIndicator", "TargetIndicatorType",
    ]),
    ("spells_other", &[
        "CastSound", "Effect", "HighresImage", "HighresPlaceholderAsset", "IconFile", "IconSWF", "TID", "TID_INFO",
        "IndicatorEffect", "IndicatorFileName", "HideRadiusIndicator", "IndicatorPrestigeExportName",
        "IndicatorPrestigeExportName2", "IndicatorPrestigeSWF",
    ]),
    ("support_cards", &[
        "AbilityContainerExportName", "AbilityContainerFilename", "AbilityIconExportName", "AbilityIconFilename",
        "AbilityInfoTID", "AbilityTID", "HighresImage", "HighresImageIncludesTower", "IconExportName", "IconSWF",
        "TID", "TID_INFO", "TowerSkinUIExportName",
    ]),
    ("support_rarities", &[
        "AppearEffect", "CardCappedLevelBgFrameIdx", "CardExportName", "CardFileName", "CardTextBgExportName",
        "IconExportName", "IconSWF", "InfoPageExportName", "InfoPageFilename", "LoopEffect", "TID", "TextColor",
    ]),
]);

const CARD_UI: Group = ("card UI: info-screen stats, tags, sort order and visibility flags", &[
    ("rarities", &["SortCapacity", "SortOrder"]),
    ("shapes", &["StatsTags"]),
    ("spells_buildings", &["CardPropertyTags", "EvoInfoSpeed", "PrestigeCount", "PveDefenseType", "Stats", "TypeOfSpell", "UnlockArena"]),
    ("spells_characters", &[
        "CardPropertyTags", "PrestigeCount", "PveDefenseType", "Stats", "StatsTags", "StatsUnderInfo", "Tribe",
        "TypeOfSpell", "UnlockArena",
    ]),
    ("spells_evolved", &[
        "InBattleStats", "NotInUse", "NotVisible", "PrestigeCount", "PveDefenseType", "Rarity", "Stats", "StatsTags",
        "Tribe", "TypeOfSpell", "UnlockArena",
    ]),
    ("spells_hero_form", &[
        "PrestigeCount", "PveDefenseType", "Rarity", "Stats", "StatsTags", "StatsUnderInfo", "Tribe", "TypeOfSpell",
        "UnlockArena",
    ]),
    ("spells_other", &[
        "CardPropertyTags", "EvoInfoSpeed", "InBattleStats", "PrestigeCount", "PveDefenseType", "Stats", "StatsTags",
        "TypeOfSpell", "UnlockArena",
    ]),
    ("support_cards", &["AbilityStatCharacterSpawnCount", "AbilityStats", "NotInUse", "NotVisible", "StatCharacter", "Stats", "UnlockArena"]),
    ("support_rarities", &["SortCapacity", "SortOrder"]),
]);

const META: Group = ("meta: progression, rewards, economy, matchmaking and collection rules; a replay carries its levels", &[
    ("arenas", ARENA_META),
    ("arenas_alt", ARENA_META),
    ("card_groups", &["SupportCards"]),
    ("exp_levels", &[
        "BookToWcChampion", "BookToWcCommon", "BookToWcEpic", "BookToWcLegendary", "BookToWcRare", "ExpToNextLevel",
        "GoldCoinConversion", "LevelUpChest", "OriginalExpToNextLevel", "TowerLevel", "TroopLevel",
    ]),
    ("globals", &["NumberArray2", "StringArray"]),
    ("locations", &["NpcOnly", "PvpOnly"]),
    ("rarities", &[
        "BlingTokenConversionValue", "CanBeInChests", "ChanceWeight", "DonateCapacity", "DonateReward", "DonateXP",
        "DowngradeMultiplier", "DowngradeRarity", "GemCostPerCard100000th", "GoldConversionValue",
        "HeroFormToSpellsValue", "IfChestChanceOverXPercentDropGuaranteed", "MaxAmountInChronosShopOffers",
        "NpcTraderRerollGemCost", "OriginalUpgradeMaterialCount", "OverflowCardPerShard", "OverflowPrestige",
        "PowerLevelMultiplier", "RefundGems", "TokenGoldValue", "TradeCardAmount", "UpgradeCost", "UpgradeExp",
        "UpgradeMaterialCount", "UpgradePrestige",
    ]),
    ("support_rarities", &[
        "BlingTokenConversionValue", "GemCostPerCard100000th", "GoldConversionValue", "OverflowPrestige",
        "TournamentLevelIndex", "UpgradeCost", "UpgradeExp", "UpgradeMaterialCount", "UpgradePrestige",
    ]),
]);

const UNREACHED: Group = ("read on a path no 17.456 reference reaches: npc_battle.rs, npc_deck.rs, draft_offers.rs, damage_type_records.rs, replay_scenario/location.rs", &[
    ("arenas", ARENA_LOCATIONS),
    ("arenas_alt", ARENA_LOCATIONS),
    ("damage_types", &["BaseDamage", "TowerDamage"]),
    ("npcs", &[
        "CanReplay", "ExpLevel", "FullDeckNotNeeded", "HighlightTargetsOnManaFull", "Location", "ManaRegenMs",
        "ManaRegenMsEnd", "ManaRegenMsOvertime", "PredefinedDeck", "PveWaveData", "Seed", "StartingMana",
        "TrainingMatchAllowed", "Trophies", "WizardHpMultiplier",
    ]),
    ("predefined_decks", &["CardForm", "RandomSpellSets", "SpellLevel", "Spells", "SupportAnySpellLevel", "SupportCardLevel", "SupportCards"]),
    ("spell_sets", &["CardForm"]),
]);

const CHAOS: Group = ("chaos and auto-chess forms, whose game modes mode_gate refuses (Components differs from Ladder)", &[
    ("spells_buildings", &["AutoChessForm"]),
    ("spells_characters", &["AutoChessForm"]),
]);

/// Unread, unchanged since 16.635.8 and conformance-covered there: battle-looking columns whose
/// values a newer version may only reuse (a 16.635.8 row's own value, or for a new row a value the
/// column takes in 16.635.8). Open: model one when a first diff points at it.
pub const INHERITED: &[(&str, &[&str])] = &[
    ("card_groups", &[
        "ActionDelay", "AffectInvisible", "ClassType", "ContinuosPushBack", "ForceStopIfTrue",
        "FullPushBackCollisionCheck", "GameObjectFilter", "PushBackDamage", "PushBackRadius", "PushBackStrength",
        "PushFilter", "PushRadiusDirectionalOffset", "PushToSide", "UpdatePhase",
    ]),
    ("spells_buildings", &["SpellAsDeploy"]),
    ("spells_characters", &["CustomDeployTime", "Height", "OnlyOwnTroops", "SummonCharacterLevelIndex"]),
    ("spells_evolved", &["OnlyEnemies", "SummonSpawnDelay"]),
    ("spells_hero_form", &["Height", "OnlyEnemies", "OnlyOwnTroops", "SummonCharacterLevelIndex"]),
    ("spells_other", &["OnlyEnemies", "OnlyOwnTroops"]),
    ("support_cards", &["AbilityActivationRule"]),
];

const AUGMENT_UI: Group = ("augment offer UI and an augment spell's card presentation", &[
    ("augments", &["Desc", "Icon", "TitleName"]),
    ("spells_augment", &[
        "CastSound", "Effect", "HideRadiusIndicator", "HighresImage", "HighresPlaceholderAsset", "IconFile", "IconSWF",
        "IndicatorEffect", "IndicatorFileName", "NotVisible", "PrestigeCount", "PveDefenseType", "Rarity", "TID",
        "TID_INFO", "Tribe", "TypeOfSpell", "UnlockArena", "UnlockLevel",
    ]),
]);

const AUGMENT_DRAFT: Group = ("pool and offer paths that skip it: Hidden (set only on Upgrade_Legendary rows, which no wave rarity draws), LegendaryUpgrade (only under LegendaryDraftEnabled, which augment/config.rs refuses)", &[
    ("augments", &["Hidden", "LegendaryUpgrade"]),
]);

/// Set columns crsim does not read, by reason.
pub const IGNORED: [Group; 8] = [ROW_KEY, PRESENTATION, CARD_UI, META, UNREACHED, CHAOS, AUGMENT_UI, AUGMENT_DRAFT];

/// New 17.456 tables whose columns behave as INHERITED, with their values checked against those columns in 16.635.8
/// tables: (table, 16.635.8 tables, columns).
pub const INHERITED_NEW: &[(&str, &[&str], &[&str])] = &[(
    "spells_augment",
    &["spells_characters", "spells_buildings", "spells_other"],
    // Height: craft MEI (DartBarrell3).
    &["Height", "OnlyEnemies", "OnlyOwnTroops"],
)];
