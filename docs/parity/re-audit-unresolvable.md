# RE audit 2026-12-21: what cannot be resolved without cthis

From the bottom-up audit ([`re-audit-2026-12-21.md`](re-audit-2026-12-21.md)). Each item either
cannot be done properly (lost data, a dead service, behaviour that could not be traced) or is a
choice only cthis can make. Each has the reason and a suggested option. Nothing here is worked
until cthis answers; answers go into the plan row named, or a new one.

30 items: 3 cannot be done, 5 about assets and screens the original itself does not use, 9 traces
that may never succeed, 13 decisions.

## A. Cannot be done (dead service or lost data)

| ID | Item | Why | Suggested option |
|---|---|---|---|
| U-01 | GameSpy internet lobby and public game list | GameSpy's servers are gone (exe-first-pass.md "Network layer"; manual-vs-game.md section 16). The port's `moo3-relay` (4.9) joins by room code only | Keep room codes. If public games are wanted, a game list on the relay is a new feature (a row of its own) |
| U-02 | The Humanoid victory track `Victory0_1.aif` | Missing from the GOG install, so the original plays nothing there either (music.md "A missing track") | Stay silent, as the original does. Alternative: play another race's victory track |
| U-03 | The text-draw sound `textdrawA` | `Moo3Sounds.txt` names it, the install has no such file (only `textdrawD`, which no code names) | Play nothing, as the original must. Alternative: use `textdrawD` |

## B. Assets and screens the original itself does not use

| ID | Item | Why | Suggested option |
|---|---|---|---|
| U-04 | Ground combat voices the tables misname (`RSEDWW01` to `03`, `RSTSDL01`, `02`, `RSTSDW01`, `02`, `RSUARMW3`, `RSUINFW3`) | Rechecked 2026-12-22 on cthis's note: these are not dead voices but `RadioShowTags.txt` naming errors, so the original never plays them. The repulse lines are tagged `RSEDWO01` to `03` (words, no voice file) where the files are `RSEDWW01` to `03`; Armor's third win is `ESUARMW3` for `RSUARMW3`; Infantry repeats `RSUINFW2` where `RSUINFW3` exists; Spread Defense copies Fortify's `RSTFR*` tags where `RSTSDW01`, `02`, `RSTSDL01`, `02` exist. Full list in ground-combat.md, "Tags the tables misname" | cthis to choose: keep the original's silence, or let the port map each misnamed tag to its file (a fix listed as an original bug) |
| U-05 | Placeholder pictures (`Junk/but_acdn2.png`, `button_default.png`, `FleetIcon_Extended.png`, `pic_bkgd.png`, `Space Combat/Undefined.png`, `Oops.vsx`) | Developer placeholders | Leave unused |
| U-06 | Cork screw beam frames 2 to 10 | `SCD_Effects` gives that beam one frame, so the original draws frame 1 only | Keep the original's one frame (a fix would be an original-bug choice, U-18) |
| U-07 | Pictures named by nothing: 89 of 96 frame tiles, 43 tech field icons (`TF*`, `Wonder-SM`; among them fields the shipped tree cut: `TFPsyHis` Psycho-History, `TFCrimin` Criminology, `TFPhycho` Psychology, named only by the Social Science school's blurb, and `TFCrimin` by a cut Prison area in `DEATables` `IconNames`), `Gree*` planet surfaces (`PopMap01` to `05`, `PopTestMap01` and `defaultPlanetDay`/`Night` moved out: cthis decided on 2026-12-22 they are an unfinished civilisation overlay, [original-bugs.md](../original-bugs.md) row 96, plan row 10.1 ("1.3 plans")), 22 leader skill icons (no exe reference), `pic_<race>2` portraits | No table, layout or exe string names them; they are art the shipped game never shows (as far as a string scan can tell: a name built at run time from pieces would be missed) | Leave unused. If cthis wants them, each would be the port's own addition, not parity. 9.31 and 9.20 check the leader icons and second portraits once more before dropping them |
| U-08 | Screens the original never opens: HallsOfPower, SocialRelations, StateSecurity, WarOffice, Personnel, Reserves, FiveStarScreen, E3DemoScreen, UITemplates, test, EditorPanels, ShipDesignTest (36 pictures), and probably Intelligence and Research | Their layouts are named nowhere in the exe; they are cut features or developer tools. Some read like whole designs (unrest by location, war office policies) that the shipped game dropped | cthis decided (2026-12-22): SocialRelations, WarOffice and Reserves are built as extras after parity, rows 11.1 to 11.3 in [project-plan.md](../project-plan.md) section 11 "2.0 plans", without the IFP system. The rest stay unbuilt. Mock-ups of all of them in `MOO3_RE\re_audit_2026-12-21\u08` |

## C. Behaviour that may never be traced

Each needs a Ghidra find that has failed so far. The port's current guess stays until one succeeds.

| ID | Item | Source | Suggested option |
|---|---|---|---|
| U-09 | Four empire values of untraced use (slots 98, 221, 330, 333) | plan 8.9; `function-verdicts.tsv` | One more xref pass in 8.9; if nothing reads them, mark N/A. cthis decided (2026-12-22): they stay with 8.9 |
| U-10 | Diplomacy: war losses where side `+0x30` == 3 (perhaps a holy war); two `0x6c0xxx` loss callers; the star sets `+0x35c` and `+0x39c` (`ShareSystem`, `OneJumpAway` add nothing to trade); slot 329 (war on the New Orions); what intelligence (27) and open-border (28) agreements exchange | diplomacy.md passes 47, 48, 69 | cthis decided (2026-12-22): the holy-war `+0x30` == 3 case, the star sets `+0x35c` / `+0x39c` (`ShareSystem`, `OneJumpAway`) and what agreements 27 and 28 exchange each get their own Ghidra search, handed to a separate thread; the two `0x6c0xxx` loss callers and slot 329 wait for the general search (rows 9.39 to 9.42) (slot 329 is most likely a general block against New Orion raids). Until then the port keeps them as now (no effect) |
| U-11 | Who marks a Senate law ignored, so the `IgnorLaw` casus belli never applies | senate.md "Laws in force" | Keep "never", as no setter was found. cthis decided (2026-12-22): leave it for now; it looks like a feature that shipped without its control (help text `HTFOLIGN`, `tIgnoreLawStatus`, `Icon_SenateIgnore.png`), so plan row 10.2 ("1.3 plans") traces it later and finishes it; [original-bugs.md](../original-bugs.md) row 97 |
| U-12 | Task force leaders (message `0x2f`) and the `LeaderStats`, `LeaderStatMults` and style tables: no reader found | leaders.md "Plain leaders", "Leader stats tables" | Probably dead code in the original; mark N/A unless 8.8 finds a reader |
| U-13 | When labourers survive (the caller of area slot 1, `0x6699d0`) | forced-labour.md "Losing them" | Keep the port's timing; recheck against a save with labourers |
| U-14 | Report posts whose name is passed at run time (`0x588630`, `0x8d9d80`) | `MOO3_RE/sitrep_callers.txt` | Leave; 8.6's QA will show if a report is missing |
| U-15 | The New Orions' punishment strike route (`0x6d3f40`, flags 4) | ai.md "The New Orions' punishment" | Keep the port's route |
| U-16 | A building's working flag (`+0x1d`) that nothing clears | economy-turn.md "Buildings" | Keep as now. cthis decided (2026-12-22): keep it for now; noted in plan row 10.3 ("1.3 plans") as a feature to design, [original-bugs.md](../original-bugs.md) row 100 |
| U-17 | 2,288 unclassified exe functions (392 KB) | coverage map | 9.42 triages them by caller; some will stay unclassified (shared code); accept that |

## D. Decisions for cthis

| ID | Decision | Why it is cthis's | Suggested option |
|---|---|---|---|
| U-18 | Which of the original's 91 bugs (in [`original-bugs.md`](../original-bugs.md)) to fix | The file keeps all 91 as the original has them, "for fixing later"; no row decides | Keep parity by default; cthis picks any to fix (crashes and plain typos first), each fix behind a setting so parity tests still pass |
| U-19 | Unrest errata (military under-spending reuses `UnrestPerExcess`, Societal Corruption zeroed, TechAdvance no handler) | manual-vs-game.md "Data quirks" item 7 proposes following the sheet for under-spending; pass 105 found kinds 13 to 17 never run | Drop the proposal and keep the original's behaviour. cthis decided (2026-12-22): keep the original for now; plan row 10.4 ("1.3 plans") adds military spending unrest as the sheet intends and tech advance unrest as "a small portion of the military spending"; Societal Corruption stays off |
| U-20 | The star mass bug (every star gets the lower bound mass) | original-bugs.md 2; kept behind `StarMass::LowerBound` | Keep it (it shapes every galaxy) |
| U-21 | Retreats in a battle the person leads: the port keeps the computer's retreat rule for that side until the person gives an order; the original sets it only for sides no player commands (`0x46b050`) | A deliberate port choice | Follow the original (no automatic retreat for a person's side) |
| U-22 | Per-planet battle reports (`SBAttackWon` and the rest) | The port fights whole systems; the original's reports are per planet attack | Keep whole-system battles and post the system's result under the original's report names where they fit |
| U-23 | Outposts: owned by the empire (port) or left unowned (original; so `OwnedOutpostExists` is never posted) | A change to the ownership model that touches the economy and AI | Follow the original in a row of its own after 7.8, with the compare tests guarding it |
| U-24 | Breakaway slots: the port keeps dead empires, so once 32 slots are used no breakaway can form; the original reuses a dead empire's slot | Keeping the dead helps the history screens and replays | Reuse the slot, keeping the dead empire's history in a separate list |
| U-25 | Small fidelity choices with no game effect: the tribute amount (`+0x50`), `FailMods` of a failed declare-war check, when diplomacy rolls are drawn, spy office item 1's price, the stale garrison list quirk | They change no outcome with the shipped rules but cost work and RNG churn | Leave as they are |
| U-26 | The original's developer prefs keys (`disableFogOfWar`, `TurnsPerTurn`, `AutoHitDone`, `enableSpaceCombat`, `LocalComputerPlayerAI`, `QSDEBUG.INI` and others) | Debug only, but useful for parity tests | Port the few that help tests (`disableFogOfWar`, `TurnsPerTurn`, `enableSpaceCombat`, `enableGroundCombat`) as command-line flags, not prefs |
| U-27 | Export to the original's `.gam` | Import is one way; export was never a goal (decisions/save-format.md) | No export |
| U-28 | Ambassador movies need FFmpeg (142 Bink clips, 9.19) | The port plays Bink only through a player's FFmpeg (6.7). Without it the diplomacy screen would have no ambassador | Show the still (`pic_dip_<race>00.png`) and portrait without FFmpeg, the clip with it |
| U-29 | Already decided "no", listed for completeness: wire compatibility with the original's network games (8.12, `turn-and-multiplayer.md`), and music picking its track by the clock (`0x9d8bf4`; the port uses no clock to stay deterministic, and every shipped count is 1 so the result is the same) | Decided earlier | Nothing to do |
| U-30 | The six `moo3-sim/tests/original.rs` tests read the install's `AutoSaveHistory`, which cthis's own play overwrote | Lost data in that folder; copies are in `MOO3_RE/longrun` | Point those tests at `MOO3_COMPARE_DIR` (`MOO3_RE\longrun`); cthis to confirm that folder stays as the reference |

Assets and licensing: the port reads every original file from the player's own install at run time
and the release zip carries none (`tools/package/package.ps1`), so using more of the original's
assets raises no new licensing question. Nothing to decide.
