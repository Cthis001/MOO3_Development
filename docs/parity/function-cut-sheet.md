# Verification cut sheet: original game-rule functions the port does not cite yet

Made by `tools/re/cut_sheet.py` on 2026-12-20 from the coverage map ([`function-coverage.md`](function-coverage.md)). One section per due-out row of [`project-plan.md`](../project-plan.md) (8.1 to 8.12).

**QA** rows are checked by playing the original and the port side by side (the visual QA on the Linux PC). **Direct** rows are checked against the code and the autosaves, then fixed.

For each function, tick it and write a verdict:

* **Covered**: the port does this. Add the address as a comment in the port module, so the next coverage run marks it cited.
* **Gap**: the port does not do this, or does it differently. Note what differs.
* **N/A**: not a game rule after all (drawing, a test screen, a debug tool).

"Status" is the coverage map's: **unseen** means nothing points at it yet, **traced** means a write-up explains it but no port code cites it. "Look in" names the port files that already cite other methods of the same class, or read the same data: the likeliest place for it.

Verdicts already given are kept in [`function-verdicts.tsv`](function-verdicts.tsv) and shown here ticked (☑). "Open" counts the listed functions without one.

| Row | Track | Area | Functions | Listed | Open | Bytes |
|---|---|---|---:|---:|---:|---:|
| 8.1 | QA | Space combat: the computer's battle tactics and the combat screens | 207 | 109 | 109 | 66,557 |
| 8.2 | QA | Ground combat and invasions | 54 | 14 | 14 | 10,850 |
| 8.3 | QA | Special stars and star systems (black holes, neutron stars, wormholes, system effects) | 157 | 47 | 47 | 22,006 |
| 8.4 | QA | Diplomacy: the exchange screen, treaties, punishments and their messages | 196 | 35 | 35 | 24,277 |
| 8.5 | QA | Orion Senate | 34 | 9 | 9 | 5,895 |
| 8.6 | QA | SitReps, Victory screen, Master's Notes and what each empire can see | 38 | 19 | 19 | 22,933 |
| 8.7 | QA | Ship designs and task forces | 57 | 9 | 9 | 8,485 |
| 8.8 | QA | Leaders, Antarans and random events | 56 | 20 | 20 | 10,560 |
| 8.9 | Direct | Economy: empire, sector, planet and DEA methods, colony requests | 233 | 33 | 0 | 26,343 |
| 8.10 | Direct | Computer players (AI ministries, planet governor, AI commands) | 177 | 67 | 67 | 37,727 |
| 8.11 | Direct | Research and espionage rolls (includes `SpeciesPrefs` and spy slot 48) | 65 | 29 | 29 | 12,819 |
| 8.12 | Direct | Turn order, orders, new game setup and rule tables | 52 | 23 | 23 | 16,333 |

## 8.1 (QA): Space combat: the computer's battle tactics and the combat screens

How to verify: Fight the same battle in both games (a loaded save, or `--battle` in the port). Watch targets, missile and fighter interception, retreats and the results panel.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x467680` | tCombatSchedulerActions_v11 | 4,448 | traced | tCombatSchedulerActions | combat-and-columns |  |  |
| ☐ | `0x470a30` | FUN_00470a30 | 2,648 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54aa60` | FUN_0054aa60 | 1,965 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5b0680` | FUN_005b0680 | 1,827 | traced |  | combat-and-columns |  |  |
| ☐ | `0x542a40` | tSCAI_ActionGoalBase_v8 | 1,659 | traced | tSCAI_ActionGoalBase, tSCAI_DestroyEverythingActionGoal | combat-and-columns | moo3-sim/battle.rs |  |
| ☐ | `0x5438c0` | tSCAI_DestroyEverythingActionGoal_v3 | 1,627 | unseen | tSCAI_DestroyEverythingActionGoal |  | moo3-sim/battle.rs |  |
| ☐ | `0x46c410` | FUN_0046c410 | 1,545 | traced |  | combat-and-columns |  |  |
| ☐ | `0x52c5d0` | tSCD_MissleAttacksEffect_v2 | 1,512 | traced | tSCD_MissleAttacksEffect | combat-and-columns |  |  |
| ☐ | `0x46fe40` | FUN_0046fe40 | 1,422 | traced |  | combat-and-columns |  |  |
| ☐ | `0x4d9f00` | tGameStateSpaceCombat_v5 | 1,384 | traced | tGameStateSpaceCombat | combat-and-columns | moo3-client/main.rs |  |
| ☐ | `0x5a8fa0` | FUN_005a8fa0 | 1,242 | traced |  | combat-and-columns |  |  |
| ☐ | `0x4dbb70` | tGameStateStarMapTest_v2 | 1,142 | traced | `GalaxyConfigurationTestKeys`, `GalaxyConfigurations.txt` | combat-and-columns, ui-layouts |  |  |
| ☐ | `0x4d9070` | tGameStateSpaceCombat_v2 | 1,126 | unseen | tGameStateSpaceCombat |  | moo3-client/main.rs |  |
| ☐ | `0x5434e0` | tSCAI_DestroyEverythingActionGoal_v2 | 977 | unseen | tSCAI_DestroyEverythingActionGoal |  | moo3-sim/battle.rs |  |
| ☐ | `0x591ea0` | FUN_00591ea0 | 877 | unseen | `GCUTMili` |  |  |  |
| ☐ | `0x543f30` | tSCAI_DestroyEverythingActionGoal_v4 | 850 | unseen | tSCAI_DestroyEverythingActionGoal |  | moo3-sim/battle.rs |  |
| ☐ | `0x551040` | tSCAI_MissileIntercept_v8 | 825 | unseen | tSCAI_MissileIntercept |  | moo3-sim/battle.rs, moo3-sim/combat.rs |  |
| ☐ | `0x546290` | tSCAI_GroupRetreat_v3 | 802 | traced | tSCAI_GroupRetreat | combat-and-columns |  |  |
| ☐ | `0x532700` | FUN_00532700 | 767 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5445d0` | tSCAI_DestroyEverythingActionGoal_v11 | 727 | traced | tSCAI_DestroyEverythingActionGoal | combat-and-columns | moo3-sim/battle.rs |  |
| ☐ | `0x54e730` | tSCAI_Shooting_v1 | 705 | traced | tSCAI_Shooting | combat-and-columns |  |  |
| ☐ | `0x544340` | tSCAI_DestroyEverythingActionGoal_v6 | 654 | traced | tSCAI_DestroyEverythingActionGoal | combat-and-columns | moo3-sim/battle.rs |  |
| ☐ | `0x54c2e0` | FUN_0054c2e0 | 632 | traced |  | combat-and-columns |  |  |
| ☐ | `0x532de0` | FUN_00532de0 | 620 | traced |  | combat-and-columns |  |  |
| ☐ | `0x552040` | tSCAI_FighterIntercept_v1 | 611 | unseen | tSCAI_FighterIntercept |  | moo3-sim/battle.rs |  |
| ☐ | `0x54d910` | FUN_0054d910 | 606 | traced |  | combat-and-columns |  |  |
| ☐ | `0x520000` | FUN_00520000 | 591 | traced |  | combat-and-columns |  |  |
| ☐ | `0x552740` | tSCAI_DetectionAI_v1 | 589 | traced | tSCAI_DetectionAI | combat-and-columns |  |  |
| ☐ | `0x472380` | FUN_00472380 | 570 | traced |  | combat-and-columns |  |  |
| ☐ | `0x51f960` | FUN_0051f960 | 567 | traced |  | combat-and-columns |  |  |
| ☐ | `0x475350` | FUN_00475350 | 509 | traced |  | combat-and-columns |  |  |
| ☐ | `0x46f2b0` | FUN_0046f2b0 | 508 | traced |  | combat-and-columns |  |  |
| ☐ | `0x546680` | FUN_00546680 | 491 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5ab040` | FUN_005ab040 | 480 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54e550` | FUN_0054e550 | 475 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54a5d0` | FUN_0054a5d0 | 470 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5256d0` | FUN_005256d0 | 464 | traced |  | combat-and-columns |  |  |
| ☐ | `0x551380` | tSCAI_MissileIntercept_v1 | 458 | unseen | tSCAI_MissileIntercept |  | moo3-sim/battle.rs, moo3-sim/combat.rs |  |
| ☐ | `0x592250` | FUN_00592250 | 453 | unseen | `GCUTMili` |  |  |  |
| ☐ | `0x54a400` | tSCAI_GroupAttack_v3 | 438 | unseen | tSCAI_GroupAttack |  |  |  |
| ☐ | `0x530c60` | FUN_00530c60 | 413 | traced |  | combat-and-columns |  |  |
| ☐ | `0x545710` | FUN_00545710 | 413 | traced |  | combat-and-columns |  |  |
| ☐ | `0x46ec80` | FUN_0046ec80 | 401 | traced |  | combat-and-columns |  |  |
| ☐ | `0x545cf0` | tSCAI_GroupRetreat_v6 | 401 | unseen | tSCAI_GroupMovement, tSCAI_GroupRetreat |  |  |  |
| ☐ | `0x46d700` | FUN_0046d700 | 390 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5aef10` | FUN_005aef10 | 389 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54f560` | FUN_0054f560 | 387 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54b9a0` | tSCAI_FireAtAnythingInRangeAttack_v3 | 372 | unseen | tSCAI_FireAtAnythingInRangeAttack |  |  |  |
| ☐ | `0x479a80` | FUN_00479a80 | 367 | traced |  | combat-and-columns |  |  |
| ☐ | `0x551650` | tSCAI_FighterIntercept_v2 | 362 | unseen | tSCAI_FighterIntercept |  | moo3-sim/battle.rs |  |
| ☐ | `0x5505d0` | tSCAI_Intercept_v1 | 359 | unseen | tSCAI_Intercept |  | moo3-sim/battle_map.rs |  |
| ☐ | `0x54e3e0` | FUN_0054e3e0 | 358 | traced |  | combat-and-columns |  |  |
| ☐ | `0x551890` | tSCAI_FighterIntercept_v5 | 357 | unseen | tSCAI_FighterIntercept |  | moo3-sim/battle.rs |  |
| ☐ | `0x524f00` | FUN_00524f00 | 354 | traced |  | combat-and-columns |  |  |
| ☐ | `0x548f80` | FUN_00548f80 | 338 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5b1100` | FUN_005b1100 | 338 | traced |  | combat-and-columns |  |  |
| ☐ | `0x53dba0` | tSCD_AddShipsEvent_v11 | 328 | unseen | tSCD_AddShipsEvent |  |  |  |
| ☐ | `0x548d00` | FUN_00548d00 | 327 | traced |  | combat-and-columns |  |  |
| ☐ | `0x545ba0` | tSCAI_GroupRetreat_v5 | 322 | unseen | tSCAI_GroupMovement, tSCAI_GroupRetreat |  |  |  |
| ☐ | `0x54ee30` | FUN_0054ee30 | 312 | traced |  | combat-and-columns |  |  |
| ☐ | `0x550850` | tSCAI_MissileIntercept_v2 | 310 | unseen | tSCAI_MissileIntercept |  | moo3-sim/battle.rs, moo3-sim/combat.rs |  |
| ☐ | `0x542120` | tSCAI_GroupTaskForceAIBase_v2 | 302 | unseen | tSCAI_GroupTaskForceAIBase |  |  |  |
| ☐ | `0x743940` | FUN_00743940 | 301 | traced |  | combat-and-columns, ui-layouts |  |  |
| ☐ | `0x551f10` | tSCAI_FighterIntercept_v7 | 289 | traced | tSCAI_FighterIntercept | combat-and-columns | moo3-sim/battle.rs |  |
| ☐ | `0x548e50` | FUN_00548e50 | 288 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5430d0` | tSCAI_ActionGoalBase_v9 | 285 | unseen | tSCAI_ActionGoalBase, tSCAI_DestroyEverythingActionGoal |  | moo3-sim/battle.rs |  |
| ☐ | `0x545f60` | tSCAI_GroupMovement_v3 | 279 | unseen | tSCAI_GroupMovement |  |  |  |
| ☐ | `0x534a40` | FUN_00534a40 | 270 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5431f0` | tSCAI_ActionGoalBase_v10 | 270 | unseen | tSCAI_ActionGoalBase, tSCAI_DestroyEverythingActionGoal |  | moo3-sim/battle.rs |  |
| ☐ | `0x5a7970` | FUN_005a7970 | 263 | traced |  | combat-and-columns |  |  |
| ☐ | `0x4e7770` | tGameStateTestFormation_v3 | 255 | traced | tGameStateTestFormation | combat-and-columns |  |  |
| ☐ | `0x54de80` | FUN_0054de80 | 252 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54fa20` | tSCAI_OrbitalMovement_v1 | 248 | unseen | tSCAI_OrbitalMovement |  |  |  |
| ☐ | `0x53e660` | tSCD_TaskForceRetreat_v11 | 246 | traced | tSCD_TaskForceRetreat | combat-and-columns |  |  |
| ☐ | `0x5522b0` | FUN_005522b0 | 245 | traced |  | combat-and-columns |  |  |
| ☐ | `0x526aa0` | tSC_FighterBay_v0 | 235 | unseen | tSC_FighterBay |  | moo3-sim/combat.rs |  |
| ☐ | `0x526c60` | tSC_MissileRack_v0 | 235 | unseen | tSC_MissileRack |  | moo3-sim/combat.rs |  |
| ☐ | `0x4ff890` | tFighterWeapon_v0 | 234 | unseen | tFighterWeapon |  | moo3-sim/designer.rs |  |
| ☐ | `0x4ffc80` | tMissileWarhead_v0 | 234 | unseen | tMissileWarhead |  | moo3-sim/designer.rs |  |
| ☐ | `0x47a520` | tShipWeapon_v0 | 232 | unseen | tShipWeapon |  | moo3-sim/designer.rs |  |
| ☐ | `0x53e1c0` | FUN_0053e1c0 | 231 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54c030` | FUN_0054c030 | 225 | traced |  | combat-and-columns |  |  |
| ☐ | `0x4ff980` | tFighterWeaponModification_v0 | 217 | unseen | tFighterWeaponModification |  | moo3-sim/designer.rs |  |
| ☐ | `0x4ffd70` | tMissileWarheadModification_v0 | 217 | unseen | tMissileWarheadModification |  | moo3-sim/designer.rs |  |
| ☐ | `0x4fff00` | tShipWeaponModification_v0 | 217 | unseen | tShipWeaponModification |  | moo3-sim/designer.rs |  |
| ☐ | `0x5ae730` | FUN_005ae730 | 205 | traced |  | combat-and-columns |  |  |
| ☐ | `0x545e90` | tSCAI_GroupMovement_v7 | 203 | unseen | tSCAI_GroupMovement |  |  |  |
| ☐ | `0x6f6610` | FUN_006f6610 | 203 | traced |  | combat-and-columns, exe-first-pass |  |  |
| ☐ | `0x4ffb10` | tMissileChassis_v0 | 197 | unseen | tMissileChassis |  | moo3-sim/designer.rs |  |
| ☐ | `0x46ce50` | FUN_0046ce50 | 196 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5461c0` | tSCAI_GroupRetreat_v7 | 195 | unseen | tSCAI_GroupRetreat |  |  |  |
| ☐ | `0x4da470` | tGameStateSpaceCombat_v6 | 192 | unseen | tGameStateSpaceCombat |  | moo3-client/main.rs |  |
| ☐ | `0x4ff720` | tFighterChassis_v0 | 189 | unseen | tFighterChassis |  | moo3-sim/designer.rs |  |
| ☐ | `0x47a300` | tQuery_FireWeapons_v0 | 186 | unseen | tQuery_FireWeapons |  |  |  |
| ☐ | `0x5a0250` | FUN_005a0250 | 181 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5fa240` | tShipWeaponMountOption_v6 | 174 | unseen | tShipWeaponMountOption |  | moo3-sim/designer.rs |  |
| ☐ | `0x53e350` | FUN_0053e350 | 170 | traced |  | combat-and-columns |  |  |
| ☐ | `0x46f1f0` | FUN_0046f1f0 | 169 | traced |  | combat-and-columns |  |  |
| ☐ | `0x5a0df0` | tBombardPlanetEvent_v11 | 169 | unseen | tBombardPlanetEvent |  |  |  |
| ☐ | `0x500090` | tShipWeaponMountOption_v0 | 167 | unseen | tShipWeaponMountOption |  | moo3-sim/designer.rs |  |
| ☐ | `0x544290` | tSCAI_DestroyEverythingActionGoal_v5 | 165 | unseen | tSCAI_DestroyEverythingActionGoal |  | moo3-sim/battle.rs |  |
| ☐ | `0x526e20` | tSC_Weapon_v0 | 164 | unseen | tSC_Weapon |  | moo3-sim/combat.rs |  |
| ☐ | `0x4da560` | tGameStateSpaceCombat_v8 | 161 | unseen | tGameStateSpaceCombat |  | moo3-client/main.rs |  |
| ☐ | `0x46ef50` | tSCAI_ActionGoalBase_v0 | 159 | unseen | tSCAI_ActionGoalBase |  | moo3-sim/battle.rs |  |
| ☐ | `0x5fb750` | tMissileChassisModification_v7 | 156 | traced | tMissileChassisModification | ship-designs | moo3-sim/designer.rs |  |
| ☐ | `0x5fbd80` | tFighterChassisModification_v7 | 156 | traced | tFighterChassisModification | ship-designs | moo3-sim/designer.rs |  |
| ☐ | `0x53e2b0` | FUN_0053e2b0 | 155 | traced |  | combat-and-columns |  |  |
| ☐ | `0x54ece0` | FUN_0054ece0 | 154 | traced |  | combat-and-columns |  |  |
| ☐ | `0x53dd20` | tSCD_SetTaskForceLayerFormation_v11 | 151 | traced | tSCD_SetTaskForceLayerFormation | combat-and-columns |  |  |

Plus 98 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.2 (QA): Ground combat and invasions

How to verify: Invade the same planet in both games; compare the ground combat panels, phases and losses.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x4e9730` | FUN_004e9730 | 2,992 | traced |  | ground-combat |  |  |
| ☐ | `0x596480` | FUN_00596480 | 902 | traced |  | ground-combat |  |  |
| ☐ | `0x4e8f80` | FUN_004e8f80 | 852 | traced |  | ground-combat |  |  |
| ☐ | `0x59acf0` | FUN_0059acf0 | 732 | traced |  | ground-combat |  |  |
| ☐ | `0x499fc0` | FUN_00499fc0 | 444 | traced |  | ground-combat |  |  |
| ☐ | `0x59c8d0` | FUN_0059c8d0 | 412 | traced |  | ground-combat |  |  |
| ☐ | `0x595a50` | FUN_00595a50 | 329 | traced |  | ground-combat |  |  |
| ☐ | `0x666d00` | FUN_00666d00 | 314 | traced |  | ground-combat, ships-and-task-forces |  |  |
| ☐ | `0x596930` | FUN_00596930 | 259 | traced |  | ground-combat |  |  |
| ☐ | `0x680a10` | tSendActiveGruntsToDelayBox_v4 | 239 | unseen | tSendActiveGruntsToDelayBox |  |  |  |
| ☐ | `0x680bf0` | tDestroyActiveGrunts_v4 | 239 | unseen | tDestroyActiveGrunts |  |  |  |
| ☐ | `0x680ce0` | tDestroyReserveGrunts_v4 | 239 | unseen | tDestroyReserveGrunts |  |  |  |
| ☐ | `0x599ba0` | FUN_00599ba0 | 158 | traced |  | ground-combat |  |  |
| ☐ | `0x49b7e0` | FUN_0049b7e0 | 156 | traced |  | ground-combat |  |  |

Plus 40 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.3 (QA): Special stars and star systems (black holes, neutron stars, wormholes, system effects)

How to verify: Open systems with a black hole, neutron star or wormhole in both games; compare the system screen, travel past them and what ships in them suffer.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x46bf70` | FUN_0046bf70 | 892 | traced |  | combat-and-columns, galaxy-generation |  |  |
| ☐ | `0x6d9700` | FUN_006d9700 | 721 | traced |  | galaxy-generation, planet-governor |  |  |
| ☐ | `0x6d69d0` | tNeutronStar_v48 | 644 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d4840` | FUN_006d4840 | 515 | traced |  | galaxy-generation |  |  |
| ☐ | `0x6d6e50` | tNeutronStar_v50 | 515 | traced | tBlackHole, tNeutronStar | ai | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d5860` | tNeutronStar_v38 | 468 | traced | tBlackHole, tNeutronStar | ai | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d6c70` | tNeutronStar_v49 | 462 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d65c0` | tNeutronStar_v45 | 460 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d5be0` | tNeutronStar_v47 | 402 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d5a40` | tNeutronStar_v39 | 398 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d5d80` | tNeutronStar_v40 | 369 | traced | tBlackHole, tNeutronStar | fog-of-war | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d5250` | tNeutronStar_v33 | 359 | traced | tBlackHole, tNeutronStar | economy-turn | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x778d10` | FUN_00778d10 | 294 | traced |  | galaxy-generation |  |  |
| ☐ | `0x6da280` | tSystemImp_v44 | 284 | traced | tSystemImp | diplomacy | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6db100` | tSystemImp_v31 | 275 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6da4c0` | tSystemImp_v96 | 270 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6d7560` | tStar_v11 | 259 | unseen | tStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6dac60` | tSystemImp_v107 | 247 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x402f20` | tUndiscoveredLanePosition_v12 | 243 | unseen | tDeepSpacePosition, tUndiscoveredLanePosition |  | moo3-sim/travel.rs |  |
| ☐ | `0x6db340` | tSystemImp_v119 | 239 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6db670` | tSystemImp_v88 | 238 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6db760` | tSystemImp_v89 | 238 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6db450` | tSystemImp_v82 | 234 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6ea130` | FUN_006ea130 | 232 | traced |  | galaxy-generation, planet-specials |  |  |
| ☐ | `0x6dbc50` | tSystemImp_v126 | 230 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6daf80` | tSystemImp_v1 | 228 | traced | tSystemImp | government-unrest-research | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6dbd40` | tSystemImp_v128 | 226 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6d7960` | tNeutronStar_v30 | 213 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x4033c0` | tUndiscoveredLanePosition_v1 | 197 | unseen | tUndiscoveredLanePosition |  | moo3-sim/travel.rs |  |
| ☐ | `0x6db850` | tSystemImp_v91 | 195 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x403580` | tDeepSpacePosition_v1 | 191 | unseen | tDeepSpacePosition |  | moo3-sim/travel.rs |  |
| ☐ | `0x6d5560` | tNeutronStar_v31 | 185 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d7230` | tNeutronStar_v53 | 185 | traced | tBlackHole, tNeutronStar | fog-of-war | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6da0e0` | tSystemImp_v72 | 185 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6dab20` | tSystemImp_v105 | 185 | traced | tSystemImp | government-unrest-research | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6d53c0` | tNeutronStar_v34 | 183 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d7410` | tStar_v66 | 181 | unseen | tStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6d54a0` | tNeutronStar_v32 | 180 | traced | tBlackHole, tNeutronStar | diplomacy | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x4031b0` | tUndiscoveredLanePosition_v6 | 178 | unseen | tDeepSpacePosition, tUndiscoveredLanePosition |  | moo3-sim/travel.rs |  |
| ☐ | `0x6d7df0` | tNeutronStar_v59 | 178 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |
| ☐ | `0x6c8ec0` | FUN_006c8ec0 | 171 | traced |  | galaxy-generation |  |  |
| ☐ | `0x6c8ff0` | FUN_006c8ff0 | 171 | traced |  | galaxy-generation |  |  |
| ☐ | `0x6d4790` | FUN_006d4790 | 170 | traced |  | galaxy-generation |  |  |
| ☐ | `0x6d9c50` | tSystemImp_v9 | 166 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6dc3d0` | tSystemImp_v134 | 163 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6da680` | tSystemImp_v101 | 162 | unseen | tSystemImp |  | moo3-sim/piracy.rs, moo3-sim/government.rs |  |
| ☐ | `0x6d7d40` | tNeutronStar_v58 | 158 | unseen | tBlackHole, tNeutronStar |  | moo3-sim/settling.rs, moo3-sim/fog.rs |  |

Plus 110 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.4 (QA): Diplomacy: the exchange screen, treaties, punishments and their messages

How to verify: Make and answer offers (trade, peace, war, tribute, punishment) in both games; compare the replies, wording and what changes afterwards.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x5c7e10` | FUN_005c7e10 | 1,064 | traced |  | diplomacy |  |  |
| ☐ | `0x5cb680` | tDiploMatic_v9 | 772 | unseen | tDiploMatic |  |  |  |
| ☐ | `0x5b3170` | tCivRelationship_v1 | 621 | traced | tCivRelationship | diplomacy, government-unrest-research |  |  |
| ☐ | `0x5cb1e0` | FUN_005cb1e0 | 619 | traced | `Diplo`, `DiploExcuses.txt`, `DiploFormatLists.txt`, `DiploOffers.txt` | combat-and-columns |  |  |
| ☐ | `0x5caf90` | tDiploMatic_v3 | 580 | unseen | tDiploMatic |  |  |  |
| ☐ | `0x5ccda0` | tDiploMatic_v5 | 525 | unseen | tDiploMatic, tSitrepReporter |  | moo3-data/rules/sitrep.rs |  |
| ☐ | `0x5b3850` | FUN_005b3850 | 461 | traced |  | diplomacy |  |  |
| ☐ | `0x5be560` | FUN_005be560 | 416 | traced |  | diplomacy |  |  |
| ☐ | `0x5b5320` | FUN_005b5320 | 357 | traced |  | diplomacy |  |  |
| ☐ | `0x5be400` | FUN_005be400 | 338 | traced |  | diplomacy |  |  |
| ☐ | `0x5be2b0` | FUN_005be2b0 | 323 | traced |  | diplomacy |  |  |
| ☐ | `0x5cd5b0` | tStatementGenerator_v9 | 318 | unseen | `Define`, `Type` |  |  |  |
| ☐ | `0x5c43e0` | tOrionSenateBill_v4 | 304 | unseen | tCeasePunishment, tCommendation |  |  |  |
| ☐ | `0x5c4510` | tOrionSenateBill_v5 | 304 | unseen | tCeasePunishment, tCommendation |  |  |  |
| ☐ | `0x5c4640` | tOrionSenateBill_v6 | 304 | unseen | tCeasePunishment, tCommendation |  |  |  |
| ☐ | `0x5cb450` | tDiploMatic_v10 | 303 | unseen | tDiploMatic |  |  |  |
| ☐ | `0x5c4f90` | tCeasePunishment_v3 | 299 | unseen | tCeasePunishment |  |  |  |
| ☐ | `0x5cc940` | tDiploMatic_v2 | 298 | unseen | tDiploMatic, tSitrepReporter |  | moo3-data/rules/sitrep.rs |  |
| ☐ | `0x5cd100` | tStatementGenerator_v21 | 292 | unseen | `Format` |  |  |  |
| ☐ | `0x5b5200` | FUN_005b5200 | 280 | traced |  | diplomacy |  |  |
| ☐ | `0x5cbcb0` | FUN_005cbcb0 | 280 | unseen | `Attaboy`, `Embassy`, `Reason`, `State` |  |  |  |
| ☐ | `0x5ccb90` | tDiploMatic_v13 | 245 | unseen | tDiploMatic, tSitrepReporter |  | moo3-data/rules/sitrep.rs |  |
| ☐ | `0x5cad50` | tDiploMatic_v1 | 237 | unseen | tDiploMatic |  |  |  |
| ☐ | `0x5c92e0` | tPayTributeToYouMessage_v1 | 224 | unseen | tPayTributeToYouMessage |  | moo3-sim/exchange.rs, moo3-sim/diplomacy.rs |  |
| ☐ | `0x5c9200` | tPayTributeToYouMessage_v2 | 217 | unseen | tPayTributeToYouMessage |  | moo3-sim/exchange.rs, moo3-sim/diplomacy.rs |  |
| ☐ | `0x5caeb0` | tDiploMatic_v15 | 217 | unseen | tDiploMatic |  |  |  |
| ☐ | `0x5b9be0` | tTechnologyExchangeItem_v10 | 204 | unseen | tTechnologyExchangeItem |  |  |  |
| ☐ | `0x5cd390` | tDiploMatic_v14 | 200 | unseen | tDiploMatic, tSitrepReporter |  | moo3-data/rules/sitrep.rs |  |
| ☐ | `0x5c9630` | tConditionalSurrenderMessage_v4 | 197 | unseen | tConditionalSurrenderMessage |  | moo3-sim/foreign_ai.rs, moo3-sim/exchange.rs |  |
| ☐ | `0x5c97d0` | tUnconditionalSurrenderMessage_v4 | 197 | unseen | tUnconditionalSurrenderMessage |  | moo3-sim/foreign_ai.rs, moo3-sim/exchange.rs |  |
| ☐ | `0x403730` | tWarpLanePosition_v1 | 191 | unseen | tWarpLanePosition |  | moo3-sim/travel.rs |  |
| ☐ | `0x5bd0c0` | tDemandGiftMessage_v26 | 187 | unseen | tDemandGiftMessage |  | moo3-sim/exchange.rs, moo3-sim/diplomacy.rs |  |
| ☐ | `0x5bd180` | tDemandGiftMessage_v1 | 179 | unseen | tDemandGiftMessage |  | moo3-sim/exchange.rs, moo3-sim/diplomacy.rs |  |
| ☐ | `0x402860` | tWarpLanePosition_v6 | 178 | unseen | tWarpLanePosition |  | moo3-sim/travel.rs |  |
| ☐ | `0x5cacb0` | tDiploMatic_v0 | 155 | unseen | tDiploMatic |  |  |  |

Plus 161 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.5 (QA): Orion Senate

How to verify: Play to a Senate vote in both games; compare bills, votes, elections and sanctions.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x5c6500` | FUN_005c6500 | 2,435 | traced |  | senate |  |  |
| ☐ | `0x5c1430` | FUN_005c1430 | 267 | traced |  | senate |  |  |
| ☐ | `0x5c1e80` | FUN_005c1e80 | 246 | traced |  | senate |  |  |
| ☐ | `0x621cf0` | FUN_00621cf0 | 235 | traced |  | senate |  |  |
| ☐ | `0x5c4240` | tOrionSenateBill_v3 | 223 | unseen | tOrionLaw, tOrionSenateBill |  |  |  |
| ☐ | `0x5c1670` | FUN_005c1670 | 222 | traced |  | senate |  |  |
| ☐ | `0x6220a0` | FUN_006220a0 | 220 | traced |  | senate |  |  |
| ☐ | `0x621c20` | FUN_00621c20 | 199 | traced |  | senate |  |  |
| ☐ | `0x5c3aa0` | FUN_005c3aa0 | 170 | traced |  | senate |  |  |

Plus 25 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.6 (QA): SitReps, Victory screen, Master's Notes and what each empire can see

How to verify: Compare the SitRep lines, Victory tabs, Master's Notes and hidden or shown map items after the same turns.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x572b30` | FUN_00572b30 | 5,445 | traced |  | masters-notes |  |  |
| ☐ | `0x442050` | FUN_00442050 | 3,269 | traced |  | masters-notes |  |  |
| ☐ | `0x55d730` | FUN_0055d730 | 1,616 | traced |  | fog-of-war |  |  |
| ☐ | `0x627e30` | FUN_00627e30 | 1,514 | traced | `OutpostTFChristened` | ai |  |  |
| ☐ | `0x4deef0` | FUN_004deef0 | 1,433 | traced |  | masters-notes |  |  |
| ☐ | `0x4acc40` | FUN_004acc40 | 1,403 | traced |  | masters-notes, movies |  |  |
| ☐ | `0x486a30` | FUN_00486a30 | 1,333 | traced |  | combat-and-columns, masters-notes, music |  |  |
| ☐ | `0x484dd0` | FUN_00484dd0 | 1,329 | traced |  | combat-and-columns, masters-notes, music |  |  |
| ☐ | `0x591970` | FUN_00591970 | 1,211 | traced | `GroundForceFormed` | ai, ui-layouts |  |  |
| ☐ | `0x5cc000` | tSitrepReporter_v3 | 475 | unseen | tSitrepReporter |  | moo3-data/rules/sitrep.rs |  |
| ☐ | `0x665980` | FUN_00665980 | 470 | unseen | `ConstructionComplete`, `MiltConstructionComplete` |  |  |  |
| ☐ | `0x5cc1f0` | tSitrepReporter_v10 | 360 | unseen | tSitrepReporter |  | moo3-data/rules/sitrep.rs |  |
| ☐ | `0x5879a0` | FUN_005879a0 | 346 | traced |  | sitreps |  |  |
| ☐ | `0x6574c0` | FUN_006574c0 | 260 | traced | `TechStartProject` | ai |  |  |
| ☐ | `0x4b9a20` | tGameStateEndGame_v5 | 257 | unseen | tGameStateEndGame |  |  |  |
| ☐ | `0x5cc4c0` | tSitrepReporter_v8 | 250 | unseen | tSitrepReporter |  | moo3-data/rules/sitrep.rs |  |
| ☐ | `0x5cc760` | tStatementGenerator_v19 | 231 | unseen | tStatementGenerator |  |  |  |
| ☐ | `0x4b9bb0` | tGameStateEndGame_v8 | 228 | unseen | tGameStateEndGame |  |  |  |
| ☐ | `0x61d170` | tAICommandWithBuffer_v10 | 215 | traced | `TaskForceFormed` | sitreps |  |  |

Plus 19 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.7 (QA): Ship designs and task forces

How to verify: Design, build and form the same ships in both games; compare the designer's figures and task force screens.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x4fa270` | FUN_004fa270 | 2,367 | traced |  | ship-designer |  |  |
| ☐ | `0x49e0c0` | tFlotilla_v1 | 446 | traced | tFlotilla | government-unrest-research, leaders |  |  |
| ☐ | `0x49e830` | FUN_0049e830 | 391 | traced |  | ship-designs |  |  |
| ☐ | `0x49ee70` | FUN_0049ee70 | 360 | traced |  | ship-designer, ships-and-task-forces |  |  |
| ☐ | `0x49a890` | FUN_0049a890 | 255 | traced |  | ships-and-task-forces |  |  |
| ☐ | `0x673140` | FUN_00673140 | 248 | traced |  | ships-and-task-forces |  |  |
| ☐ | `0x680650` | tSendActiveShipsToDelayBox_v4 | 239 | unseen | tSendActiveShipsToDelayBox |  |  |  |
| ☐ | `0x680920` | tDestroyReserveShips_v4 | 239 | unseen | tDestroyReserveShips |  |  |  |
| ☐ | `0x638020` | FUN_00638020 | 171 | traced |  | ship-designer |  |  |

Plus 48 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.8 (QA): Leaders, Antarans and random events

How to verify: Hire leaders and play until an Antaran raid or event; compare Personnel, SitRep lines and effects.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x6d3520` | FUN_006d3520 | 1,524 | traced |  | antarans |  |  |
| ☐ | `0x525970` | FUN_00525970 | 757 | traced |  | new-orions, planet-specials |  |  |
| ☐ | `0x691710` | FUN_00691710 | 657 | traced | `LeaderBonus.txt`, `LeaderStatMults`, `LeaderStats`, `StyleChangeDown` | combat-and-columns, leaders |  |  |
| ☐ | `0x691b40` | FUN_00691b40 | 605 | traced |  | leaders |  |  |
| ☐ | `0x4af090` | FUN_004af090 | 451 | traced |  | breakaway |  |  |
| ☐ | `0x67efd0` | tLeaderModifiersEffect_v4 | 380 | unseen | tLeaderModifiersEffect |  | moo3-sim/events.rs |  |
| ☐ | `0x68f0d0` | tLeaderMain_v25 | 364 | traced | tLeaderMain | leaders | moo3-data/gam/small.rs, moo3-sim/research_requests.rs |  |
| ☐ | `0x463ea0` | FUN_00463ea0 | 340 | traced |  | antarans |  |  |
| ☐ | `0x68f9b0` | tLeaderJob_v5 | 318 | traced | tLeaderJob | leaders | moo3-sim/leaders.rs |  |
| ☐ | `0x464020` | FUN_00464020 | 314 | traced |  | antarans |  |  |
| ☐ | `0x68ebb0` | FUN_0068ebb0 | 305 | traced |  | leaders |  |  |
| ☐ | `0x68ed50` | tLeaderMain_v23 | 259 | unseen | tLeaderMain |  | moo3-data/gam/small.rs, moo3-sim/research_requests.rs |  |
| ☐ | `0x68e8e0` | tLeaderEntourage_v23 | 254 | unseen | tLeaderEntourage |  | moo3-sim/leaders.rs, moo3-data/gam/small.rs |  |
| ☐ | `0x6919b0` | FUN_006919b0 | 247 | traced |  | leaders |  |  |
| ☐ | `0x6b3b10` | FUN_006b3b10 | 242 | traced |  | breakaway |  |  |
| ☐ | `0x6d4340` | FUN_006d4340 | 233 | traced |  | antarans |  |  |
| ☐ | `0x68ee60` | tLeaderMain_v24 | 231 | traced | tLeaderMain | leaders | moo3-data/gam/small.rs, moo3-sim/research_requests.rs |  |
| ☐ | `0x465060` | FUN_00465060 | 197 | traced |  | antarans |  |  |
| ☐ | `0x68f250` | tLeaderMain_v1 | 159 | unseen | tLeaderMain |  | moo3-data/gam/small.rs, moo3-sim/research_requests.rs |  |
| ☐ | `0x68f3c0` | tLeaderFB_v25 | 152 | unseen | tLeaderEntourage, tLeaderFB |  | moo3-data/gam/small.rs, moo3-sim/leaders.rs |  |

Plus 36 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.9 (Direct): Economy: empire, sector, planet and DEA methods, colony requests

How to verify: Read the function, find the port's matching code (hint column), and check one turn against the autosaves with the run-moo3 skill's compare.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☑ | `0x578540` | FUN_00578540 | 1,572 | traced |  | economy-turn |  | **N/A**: Planet economics screen (DEA panel, tax and gift buttons): drawing and controls only. |
| ☑ | `0x678400` | tEmpire_v234 | 527 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 234: order 84 for each pool ground unit with a mark, order 56 for each marked reserve ship, then every sector's slot 91. Orders 56, 84 not traced or ported. |
| ☑ | `0x58c890` | FUN_0058c890 | 508 | traced | `File_Name`, `Group_Label`, `PlanetImages` | combat-and-columns |  | **N/A**: Reads PlanetImages (file name and group label): pictures for the screens. |
| ☑ | `0x67b700` | tEmpire_v149 | 435 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Slot 149 (tSendActiveShipsToDelayBox): no spy mission or event table uses it (spies.md). |
| ☑ | `0x674300` | tEmpire_v331 | 402 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 331: sets the research share (+0x678) from three budget sums at +0x5a0..0x5b0 (100 - (100 - s)^2/100). The port has no research share (economy-turn.md). |
| ☑ | `0x66f3a0` | FUN_0066f3a0 | 377 | traced |  | economy-turn |  | **N/A**: Each spaceport's share of the planet's trade: only shown (economy-turn.md). |
| ☑ | `0x6b1200` | tMoon_v17 | 354 | unseen | tMoon |  | moo3-sim/population.rs, moo3-data/rules/mod.rs | **N/A**: Moon slot 17: the moon's display name (star name, Roman numeral, letter). |
| ☑ | `0x6959b0` | tPlanet_v20 | 338 | unseen | tPlanet |  | moo3-sim/economy.rs, moo3-sim/military_ai.rs | **N/A**: Planet slot 20: adds the planet to a report tally (counts, people, a share): the empire report screen. |
| ☑ | `0x67bba0` | tEmpire_v153 | 302 | traced | tEmpire | ground-combat | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Empire slot 153 (delay active ground units): no table uses it (spies.md). |
| ☑ | `0x682d90` | FUN_00682d90 | 298 | traced |  | forced-labour |  | **N/A**: Robotic labourers' survival; robots never exist in a shipped game (forced-labour.md). |
| ☑ | `0x678660` | tEmpire_v333 | 272 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 333: 15 plus a leader's skill (job 2), times 1.2 under government 3 and 1.5 under 4. Use not traced. |
| ☑ | `0x667e80` | tResearchDEA_v36 | 269 | unseen | tFarmDEA, tGovDEA |  | moo3-sim/economy.rs, moo3-sim/labour.rs | **N/A**: Area slot 36: builds the area's tooltip text. |
| ☑ | `0x67bd70` | tEmpire_v155 | 260 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Slot 155 (destroy active ground units): no table uses it (spies.md). |
| ☑ | `0x6744a0` | tEmpire_v330 | 251 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 330: sqrt(planets / 5) / 10 with more than 5 planets, kept at +0x658. Use not traced. |
| ☑ | `0x675840` | tEmpire_v19 | 249 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 19: sector value by kind; kind 8 adds labourers (PopulationPerFLU). Not matched in the port. |
| ☑ | `0x6c2d60` | tSector_v72 | 246 | unseen | tSector |  | moo3-sim/command.rs, moo3-sim/government.rs | **N/A**: Sector slot 72: writes the sector's planets to a byte buffer (save/network). |
| ☑ | `0x676a60` | tEmpire_v239 | 238 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 239: order 76 with 1 on a reserve ship. The sim has no orders for reserve ships (the FLEETS tab's reserve buttons, 7.14 G). |
| ☑ | `0x676b50` | tEmpire_v240 | 238 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 240: order 76 with 0 on a reserve ship (see slot 239). |
| ☑ | `0x678ff0` | tEmpire_v67 | 223 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Empire slot 67: sets a per-turn flag on every reserve and task force ship; the port keeps no such flag. |
| ☑ | `0x678a70` | tEmpire_v254 | 209 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Empire slot 254: the robotic labourers' level (RoboTech); robots never exist in a shipped game (forced-labour.md). |
| ☑ | `0x6a9430` | tPlanet_v69 | 197 | unseen | tPlanet |  | moo3-sim/economy.rs, moo3-sim/military_ai.rs | **Gap**: Planet slot 69: takes queue items of a deleted ship design off the planet's three queues (order 61 to clear). Check the port's DeleteDesign leaves no queued ships of it. |
| ☑ | `0x675940` | tEmpire_v20 | 195 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 20: adds labourers to the population tallies (PopulationPerFLU, 1 each). Not matched in the port. |
| ☑ | `0x679880` | tEmpire_v98 | 195 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 98: average of a planet value (planet slot 178) over its planets. Use not traced. |
| ☑ | `0x6a9510` | tPlanet_v68 | 185 | unseen | tPlanet |  | moo3-sim/economy.rs, moo3-sim/military_ai.rs | **Gap**: Planet slot 68: takes queue items of obsolete designs (+0xba) off the queues. Not seen in the port. |
| ☑ | `0x679650` | tEmpire_v158 | 181 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 158: order 12 to the spy office (per-empire risk); not in the sim. Screen-only in the original. |
| ☑ | `0x677080` | tEmpire_v72 | 180 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Empire slot 72: writes its sectors to a byte buffer (save/network). |
| ☑ | `0x67baf0` | tEmpire_v152 | 175 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Empire slot 152 (destroy reserve ships): no table uses it (spies.md). |
| ☑ | `0x67be80` | tEmpire_v156 | 168 | traced | tEmpire | ground-combat | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Empire slot 156 (destroy reserve ground units): no table uses it (spies.md). |
| ☑ | `0x6c3250` | tSector_v67 | 159 | unseen | tSector |  | moo3-sim/command.rs, moo3-sim/government.rs | **N/A**: Sector slot 67: sets a per-turn flag on its ships (as empire slot 67); the port keeps no such flag. |
| ☑ | `0x67edd0` | tSectorModifiersEffect_v9 | 158 | unseen | tSectorModifiersEffect |  | moo3-sim/events.rs | **N/A**: Sector modifiers effect slot 9: picks a planet of the target sector; EvSctMod is in no shipped event table (events.rs, Other). |
| ☑ | `0x6788e0` | tEmpire_v336 | 154 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **N/A**: Empire slot 336: robots' upkeep (Maintenance per robotic labourer); robots never exist in a shipped game. |
| ☑ | `0x67ca10` | tEmpire_v221 | 154 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 221: removes an entry from its three-byte list at +0x300. Use not traced. |
| ☑ | `0x67d500` | tEmpire_v163 | 153 | unseen | tEmpire |  | moo3-sim/ground.rs, moo3-sim/command.rs | **Gap**: Empire slot 163: order 11 to the spy office (its items); the sim has orders 9 and 10 only. Screen-only in the original. |

Plus 200 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.10 (Direct): Computer players (AI ministries, planet governor, AI commands)

How to verify: Read the function and the AI write-up; compare a computer empire's orders against the autosaves.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x643e30` | FUN_00643e30 | 3,572 | traced |  | planet-governor |  |  |
| ☐ | `0x65b7d0` | FUN_0065b7d0 | 1,635 | traced |  | ai |  |  |
| ☐ | `0x665b60` | FUN_00665b60 | 1,206 | traced |  | planet-governor, ships-and-task-forces |  |  |
| ☐ | `0x626ad0` | FUN_00626ad0 | 1,195 | traced |  | ai |  |  |
| ☐ | `0x625a70` | FUN_00625a70 | 913 | traced |  | ai |  |  |
| ☐ | `0x626210` | FUN_00626210 | 913 | traced |  | ai |  |  |
| ☐ | `0x6552c0` | FUN_006552c0 | 845 | traced |  | ai |  |  |
| ☐ | `0x626fa0` | FUN_00626fa0 | 826 | traced |  | ai |  |  |
| ☐ | `0x4cb270` | FUN_004cb270 | 825 | traced |  | planet-governor |  |  |
| ☐ | `0x61ce10` | tAICommandOneArg_v11 | 725 | unseen | tAICommand, tAICommandFiveArg |  |  |  |
| ☐ | `0x6427e0` | FUN_006427e0 | 528 | traced |  | planet-governor |  |  |
| ☐ | `0x623980` | FUN_00623980 | 521 | traced |  | ai |  |  |
| ☐ | `0x61cb90` | tAICommandOneArg_v13 | 461 | unseen | tAICommand, tAICommandFiveArg |  |  |  |
| ☐ | `0x62b670` | FUN_0062b670 | 458 | traced |  | ai |  |  |
| ☐ | `0x58d400` | FUN_0058d400 | 456 | traced |  | ai |  |  |
| ☐ | `0x6575d0` | FUN_006575d0 | 447 | traced |  | ai |  |  |
| ☐ | `0x692ba0` | FUN_00692ba0 | 443 | traced |  | planet-governor, star-system-generation |  |  |
| ☐ | `0x6583e0` | FUN_006583e0 | 437 | traced |  | ai |  |  |
| ☐ | `0x46ea70` | FUN_0046ea70 | 427 | traced |  | ai, combat-and-columns |  |  |
| ☐ | `0x5b5500` | FUN_005b5500 | 421 | traced |  | ai |  |  |
| ☐ | `0x55bfe0` | FUN_0055bfe0 | 404 | traced |  | ai |  |  |
| ☐ | `0x696c30` | FUN_00696c30 | 402 | traced |  | ai |  |  |
| ☐ | `0x643af0` | FUN_00643af0 | 388 | traced |  | planet-governor |  |  |
| ☐ | `0x6901b0` | FUN_006901b0 | 387 | traced |  | ai |  |  |
| ☐ | `0x692e80` | FUN_00692e80 | 385 | traced |  | planet-governor |  |  |
| ☐ | `0x624120` | tAIMilitary_v1 | 365 | unseen | tAIMilitary |  | moo3-data/gam/players.rs, moo3-sim/state.rs |  |
| ☐ | `0x4cc0f0` | FUN_004cc0f0 | 342 | traced |  | ai |  |  |
| ☐ | `0x61ca30` | tAICommandOneArg_v3 | 339 | unseen | tAICommand, tAICommandFiveArg |  |  |  |
| ☐ | `0x626980` | FUN_00626980 | 335 | traced |  | ai |  |  |
| ☐ | `0x65e330` | FUN_0065e330 | 321 | traced |  | ai |  |  |
| ☐ | `0x643050` | FUN_00643050 | 316 | traced |  | planet-governor |  |  |
| ☐ | `0x629e90` | FUN_00629e90 | 305 | traced |  | ai |  |  |
| ☐ | `0x59d4d0` | FUN_0059d4d0 | 304 | traced |  | ai, ground-combat |  |  |
| ☐ | `0x61b7e0` | FUN_0061b7e0 | 298 | traced | `AITables.txt` | combat-and-columns |  |  |
| ☐ | `0x6a3790` | FUN_006a3790 | 283 | traced |  | ai, planet-governor |  |  |
| ☐ | `0x659eb0` | FUN_00659eb0 | 281 | traced |  | ai |  |  |
| ☐ | `0x639640` | FUN_00639640 | 279 | traced |  | ai, new-orions |  |  |
| ☐ | `0x651c10` | tAIPlanet_v21 | 275 | traced | tAIPlanet | forced-labour, ground-combat | moo3-sim/homeworld.rs, moo3-data/gam/players.rs |  |
| ☐ | `0x651af0` | tAIPlanet_v19 | 274 | unseen | tAIPlanet |  | moo3-sim/homeworld.rs, moo3-data/gam/players.rs |  |
| ☐ | `0x61afc0` | FUN_0061afc0 | 264 | traced |  | ai |  |  |
| ☐ | `0x6d3b40` | FUN_006d3b40 | 258 | traced |  | ai |  |  |
| ☐ | `0x61da10` | FUN_0061da10 | 252 | traced |  | ai |  |  |
| ☐ | `0x49be50` | FUN_0049be50 | 248 | traced |  | ai |  |  |
| ☐ | `0x61b190` | tAICommerce_v2 | 245 | traced | tAIBudget, tAICensor | ai, leaders | moo3-data/gam/players.rs, moo3-sim/sharing.rs |  |
| ☐ | `0x643190` | FUN_00643190 | 235 | traced |  | planet-governor |  |  |
| ☐ | `0x658040` | FUN_00658040 | 231 | traced |  | ai |  |  |
| ☐ | `0x4ac3c0` | FUN_004ac3c0 | 230 | traced |  | ai, turn-and-multiplayer |  |  |
| ☐ | `0x559f20` | FUN_00559f20 | 217 | traced |  | ai |  |  |
| ☐ | `0x632470` | FUN_00632470 | 217 | traced |  | ai |  |  |
| ☐ | `0x659fd0` | FUN_00659fd0 | 213 | traced |  | ai |  |  |
| ☐ | `0x654ac0` | FUN_00654ac0 | 208 | traced |  | ai |  |  |
| ☐ | `0x624380` | tAIMilitary_v10 | 204 | traced | tAIMilitary | ai | moo3-data/gam/players.rs, moo3-sim/state.rs |  |
| ☐ | `0x620530` | tAIForeignOffice_v1 | 203 | unseen | tAIForeignOffice |  | moo3-data/gam/players.rs |  |
| ☐ | `0x678050` | FUN_00678050 | 202 | traced |  | ai, economy-turn |  |  |
| ☐ | `0x61b310` | tAICommerce_v14 | 200 | traced | tAIBudget, tAICensor | ai | moo3-data/gam/players.rs, moo3-sim/sharing.rs |  |
| ☐ | `0x4c4ce0` | tGameStateGenericWait_v10 | 199 | traced | tGameStateGenericWait | ai |  |  |
| ☐ | `0x678120` | FUN_00678120 | 194 | traced |  | ai, economy-turn |  |  |
| ☐ | `0x65bea0` | FUN_0065bea0 | 190 | traced |  | ai |  |  |
| ☐ | `0x5b30b0` | FUN_005b30b0 | 189 | traced |  | ai |  |  |
| ☐ | `0x654ca0` | FUN_00654ca0 | 187 | traced |  | ai |  |  |
| ☐ | `0x624e90` | FUN_00624e90 | 178 | traced |  | ai |  |  |
| ☐ | `0x55bc50` | FUN_0055bc50 | 177 | traced |  | ai |  |  |
| ☐ | `0x624670` | FUN_00624670 | 177 | traced |  | ai |  |  |
| ☐ | `0x620010` | tAIEmpire_v12 | 173 | traced | tAIEmpire | ai | moo3-data/gam/players.rs, moo3-sim/sharing.rs |  |
| ☐ | `0x61e230` | tAIEmpire_v9 | 171 | traced | tAIEmpire | ai | moo3-data/gam/players.rs, moo3-sim/sharing.rs |  |
| ☐ | `0x6562e0` | FUN_006562e0 | 169 | traced |  | ai |  |  |
| ☐ | `0x61c3c0` | FUN_0061c3c0 | 158 | traced |  | ai |  |  |

Plus 110 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.11 (Direct): Research and espionage rolls (includes `SpeciesPrefs` and spy slot 48)

How to verify: Read the function; check the port reads the same tables and rolls the same dice in the same order (the RNG must stay in step).

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x556500` | FUN_00556500 | 1,260 | unseen | `School_ID`, `SpeciesPrefs` |  |  |  |
| ☐ | `0x67f5e0` | tResearchFieldEffect_v4 | 937 | unseen | tResearchFieldEffect |  |  |  |
| ☐ | `0x688d00` | tFunnelTables_v1 | 701 | traced | `CovertOpsCentralizationPenalty`, `CovertOpsCostPerPoint`, `DisinfoCentralizationPenalty`, `DisinfoCostPerPoint` | combat-and-columns, spies |  |  |
| ☐ | `0x68acd0` | tIntelligenceOffices_v48 | 674 | unseen | tIntelligenceOffices |  | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x4be430` | FUN_004be430 | 584 | traced |  | government-unrest-research |  |  |
| ☐ | `0x68d5d0` | tIntelligenceOffices_v36 | 558 | traced | tIntelligenceOffices | spies | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x68d3f0` | tIntelligenceOffices_v17 | 471 | traced | tIntelligenceOffices | spies | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x560c50` | FUN_00560c50 | 458 | traced |  | research |  |  |
| ☐ | `0x68e0a0` | tIntelligenceOffices_v27 | 449 | traced | tIntelligenceOffices | spies | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x5ad010` | FUN_005ad010 | 295 | traced |  | spies |  |  |
| ☐ | `0x5c1d30` | FUN_005c1d30 | 277 | traced |  | government-unrest-research, senate |  |  |
| ☐ | `0x5c1f80` | FUN_005c1f80 | 274 | traced |  | government-unrest-research, senate |  |  |
| ☐ | `0x6d28a0` | FUN_006d28a0 | 272 | traced |  | spies |  |  |
| ☐ | `0x66ece0` | tResearchDEA_v29 | 252 | traced | tResearchDEA | economy-formulas, economy-turn | moo3-sim/economy.rs, moo3-sim/labour.rs |  |
| ☐ | `0x66eb80` | tResearchDEA_v18 | 242 | traced | tResearchDEA | economy-formulas | moo3-sim/economy.rs, moo3-sim/labour.rs |  |
| ☐ | `0x68c7c0` | tIntelligenceOffices_v55 | 226 | unseen | tIntelligenceOffices |  | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x55b580` | FUN_0055b580 | 211 | traced |  | research |  |  |
| ☐ | `0x55d250` | FUN_0055d250 | 186 | traced |  | research |  |  |
| ☐ | `0x68c700` | tIntelligenceOffices_v54 | 180 | unseen | tIntelligenceOffices |  | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x68d310` | tIntelligenceOffices_v18 | 176 | unseen | tIntelligenceOffices |  | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x59d7c0` | FUN_0059d7c0 | 175 | traced |  | government-unrest-research |  |  |
| ☐ | `0x59deb0` | FUN_0059deb0 | 170 | traced |  | government-unrest-research |  |  |
| ☐ | `0x6ccd10` | FUN_006ccd10 | 168 | traced |  | spies |  |  |
| ☐ | `0x6cce70` | FUN_006cce70 | 168 | traced |  | spies |  |  |
| ☐ | `0x68d970` | tIntelligenceOffices_v8 | 166 | unseen | tIntelligenceOffices |  | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x68cf70` | tIntelligenceOffices_v22 | 165 | unseen | tIntelligenceOffices |  | moo3-sim/spies.rs, moo3-sim/state.rs |  |
| ☐ | `0x6ccba0` | FUN_006ccba0 | 163 | traced |  | spies |  |  |
| ☐ | `0x6ccdc0` | FUN_006ccdc0 | 163 | traced |  | spies |  |  |
| ☐ | `0x6ccb00` | FUN_006ccb00 | 158 | traced |  | spies |  |  |

Plus 36 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.

## 8.12 (Direct): Turn order, orders, new game setup and rule tables

How to verify: Read the function; check the port runs the same step in the same place in the turn.

| ☐ | Address | Label | Bytes | Status | Reads / class | Write-ups | Look in | Verdict |
|---|---|---|---:|---|---|---|---|---|
| ☐ | `0x6004b0` | FUN_006004b0 | 3,728 | traced |  | turn-and-multiplayer |  |  |
| ☐ | `0x417070` | FUN_00417070 | 1,802 | traced |  | turn-and-multiplayer |  |  |
| ☐ | `0x61d270` | FUN_0061d270 | 1,529 | traced |  | orders-espionage-aging |  |  |
| ☐ | `0x6fb020` | FUN_006fb020 | 932 | traced |  | turn-and-multiplayer |  |  |
| ☐ | `0x4d2390` | tGameStateProcessGameTurn_v5 | 789 | traced | tGameStateProcessGameTurn | movies, turn-and-multiplayer | moo3-sim/battle.rs, moo3-sim/battle_missions.rs |  |
| ☐ | `0x68fea0` | FUN_0068fea0 | 737 | traced |  | orders-espionage-aging |  |  |
| ☐ | `0x4c6ac0` | tGameStateMooBase_v9 | 488 | unseen | tGameStateGenericWait, tGameStateMooBase |  | moo3-client/main.rs, moo3-sim/battle.rs |  |
| ☐ | `0x4a6190` | FUN_004a6190 | 434 | traced |  | orders-espionage-aging |  |  |
| ☐ | `0x4aab60` | tPlayerConfigChoices_v11 | 430 | unseen | tPlayerConfigChoices |  |  |  |
| ☐ | `0x4aa9a0` | tGalaxyConfigChoices_v11 | 397 | unseen | tGalaxyConfigChoices |  |  |  |
| ☐ | `0x4a6350` | FUN_004a6350 | 297 | traced |  | turn-and-multiplayer |  |  |
| ☐ | `0x4b1390` | FUN_004b1390 | 285 | traced |  | save-files, turn-and-multiplayer |  |  |
| ☐ | `0x4d0020` | tGameStatePlayingGame_v2 | 280 | unseen | tGameStatePlayingGame |  | moo3-client/main.rs |  |
| ☐ | `0x4d21f0` | tGameStateProcessGameTurn_v13 | 238 | traced | tGameStateProcessGameTurn | spies, turn-and-multiplayer | moo3-sim/battle.rs, moo3-sim/battle_missions.rs |  |
| ☐ | `0x4d2100` | tGameStateProcessGameTurn_v18 | 229 | traced | tGameStateProcessGameTurn | ground-combat, turn-and-multiplayer | moo3-sim/battle.rs, moo3-sim/battle_missions.rs |  |
| ☐ | `0x4d0880` | tGameStatePlayingGame_v8 | 228 | unseen | tGameStatePlayingGame |  | moo3-client/main.rs |  |
| ☐ | `0x6eb550` | FUN_006eb550 | 195 | traced |  | save-files, turn-and-multiplayer, ui-layouts |  |  |
| ☐ | `0x4c6920` | tGameStateMakeGame_v5 | 191 | unseen | tGameStateMakeGame |  | moo3-sim/state.rs |  |
| ☐ | `0x4d0760` | tGameStatePlayingGame_v6 | 168 | unseen | tGameStatePlayingGame |  | moo3-client/main.rs |  |
| ☐ | `0x4c6a10` | tGameStateMakeGame_v8 | 161 | unseen | tGameStateMakeGame |  | moo3-sim/state.rs |  |
| ☐ | `0x688fd0` | tFunnelTables_v2 | 160 | unseen | tFunnelTables |  |  |  |
| ☐ | `0x4ae660` | FUN_004ae660 | 153 | traced |  | turn-and-multiplayer |  |  |
| ☐ | `0x4eb150` | tPlayerConfigChoices_v0 | 152 | unseen | tPlayerConfigChoices |  |  |  |

Plus 29 smaller functions (under 150 bytes) in `MOO3_RE/out/function_coverage.tsv`; check them with their callers above.
