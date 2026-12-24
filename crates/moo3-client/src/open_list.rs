//! The drop-down boxes of the game's own screens: which one's list is open,
//! what it holds, and what a line picked does. One list is open at a time,
//! it is drawn over everything, and any click closes it
//! (`moo3_client::dropdown`).

use super::*;
use moo3_client::dropdown::{self, Dropdown, Item};
use moo3_client::screen::Area;
use moo3_client::{chat, dev_plans};

/// A drop-down box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListBox {
    /// The victory screen's: the empire analysed, the Rules of Engagement
    /// with it, and the size of an Antaran expedition.
    Analysed,
    Engagement,
    Expedition,
    /// What the HISTORY graph plots.
    GraphBy,
    /// The technology matrix's empire.
    Matrix,
    /// The FLEETS tab's sorts.
    Fleets(main_screen::FleetMenu),
    /// NEW DESIGN's, by their places in `DESIGN_BOXES`.
    Design(usize),
    /// CURRENT DESIGNS', by their places in `DESIGN_FILTER_BOXES`.
    Filter(usize),
    /// The planets screen's sorts, and its VIEW BY and DETAILS.
    PlanetSort(usize),
    PlanetView,
    PlanetDetails,
    Government,
    /// DEVELOPMENT PLANS', by their rects.
    Plan(&'static str),
    /// The empire the chat goes to.
    ChatEmpire,
    /// The empire PROPOSE NEW BILL is about.
    Propose,
    /// The plan of the ground battle that waits for its orders.
    BattlePlan,
    /// The saved empire of the hosted game's player with this place.
    Seat(usize),
}

/// The box whose list is open, where it is, and the screen it is on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OpenList {
    of: ListBox,
    at: [f32; 2],
    size: [f32; 2],
    on: Option<String>,
    /// Where the chat panel was, which moves as a turn ends.
    chat: Option<[f32; 2]>,
}

impl Hud {
    /// Opens the list of the box at `area`.
    pub(crate) fn open_list(&mut self, of: ListBox, area: &Area) {
        self.list_open = Some(OpenList {
            of,
            at: area.at,
            size: area.size,
            on: self.open.clone(),
            chat: self.chat_at(),
        });
    }

    /// The open list's box, while its screen is up with nothing over it.
    fn list_up(&self) -> Option<&OpenList> {
        let list = self.list_open.as_ref()?;
        let asked = self.confirm_exit || self.confirm_new || self.net_lost || self.menu;
        let panels = self.saves.is_some() || self.options.is_some();
        let notes = self.notes.showing().is_some() || self.alarm_box.is_some();
        let up = match (&self.front, list.of) {
            (Some(Front::End(s)), ListBox::GraphBy) => s.history,
            (Some(_), _) => false,
            (None, ListBox::Seat(_)) => self.setup.is_some(),
            (None, ListBox::ChatEmpire) => list.chat.is_some() && list.chat == self.chat_at(),
            (None, ListBox::BattlePlan) => self.ground.is_some(),
            (None, _) => {
                let busy = self.scheduling || self.orbital.up || self.invasion.up || self.hot_list;
                list.on == self.open && !busy && self.encyclopedia.is_none() && !self.keys_wait()
            }
        };
        (up && !asked && !panels && !notes).then_some(list)
    }

    /// Closes the open list, those that PERSONNEL, the planet window and the
    /// foreign office keep themselves too; whether one was up.
    pub(crate) fn close_list(&mut self) -> bool {
        let up = self.list_up().is_some();
        self.list_open = None;
        let circles = std::mem::take(&mut self.personnel.menu);
        up || (circles && self.open.is_some()) || self.close_own_list()
    }

    /// Closes the list of the planet window, the foreign matrix or the
    /// diplomacy exchange, when that screen is up with nothing over it.
    fn close_own_list(&mut self) -> bool {
        let covered = self.menu
            || self.hot_list
            || self.scheduling
            || self.encyclopedia.is_some()
            || self.notes.showing().is_some()
            || self.alarm_box.is_some()
            || self.keys_wait();
        if covered {
            return false;
        }
        if self.open.as_deref() == Some(main_screen::PLANET_INFO) {
            self.planet.close_list()
        } else if !self.foreign_office_open() || self.fo_senate {
            false
        } else if self.fo_diplomacy {
            self.fo_exchange.close_list()
        } else {
            self.fo_matrix.close_list()
        }
    }

    /// The empire the victory screen analyses.
    fn analysed_now(&self, state: &GameState, me: EmpireId) -> EmpireId {
        self.analysed
            .unwrap_or_else(|| main_screen::analysed_empire(state, me))
    }

    /// The open list.
    pub(crate) fn list(
        &self,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Dropdown> {
        let list = self.list_up()?;
        let (lines, picked) = self.list_lines(list.of, state, player, queued)?;
        let items = lines.into_iter().map(Item::from).collect();
        Some(Dropdown::open(list.at, list.size, items, picked))
    }

    /// What the list of `of` holds, and the line its box shows.
    fn list_lines(
        &self,
        of: ListBox,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(Vec<String>, usize)> {
        let me = || main_screen::shown_empire(state, player);
        let empires = |all: Vec<EmpireId>, now: Option<EmpireId>| {
            let picked = all.iter().position(|e| Some(*e) == now).unwrap_or(0);
            let name = |e| state.empire(e).map(|e| e.name.clone()).unwrap_or_default();
            (all.into_iter().map(name).collect(), picked)
        };
        let words = |all: &[&str]| all.iter().map(|w| (*w).to_owned()).collect::<Vec<_>>();
        Some(match of {
            ListBox::Analysed => {
                let me = me()?;
                let all = main_screen::analysable_empires(state, me);
                empires(all, Some(self.analysed_now(state, me)))
            }
            ListBox::Engagement => {
                let me = me()?;
                let them = self.analysed_now(state, me);
                let now = main_screen::engagement(state, me, them, queued)?;
                let lines = main_screen::engagement_lines(&self.names);
                let picked = usize::from(now).min(lines.len().saturating_sub(1));
                (lines, picked)
            }
            ListBox::Expedition => (
                main_screen::expedition_sizes(&self.names)
                    .into_iter()
                    .collect(),
                self.expedition_size,
            ),
            ListBox::GraphBy => (words(&main_screen::HISTORY_BY), self.history.by),
            ListBox::Matrix => {
                let all = main_screen::matrix_empires(state, me()?);
                empires(all, self.matrix_viewed(state, player))
            }
            ListBox::Fleets(menu) => {
                let sort = match menu {
                    main_screen::FleetMenu::Forces => self.fleet_picks.sort,
                    main_screen::FleetMenu::Ships => self.fleet_picks.ship_sort,
                };
                let lines = main_screen::fleet_menu_words(&self.names, menu);
                (lines, usize::from(sort))
            }
            ListBox::Design(which) => {
                main_screen::design_box_list(state, player, &self.names, &self.new_design, which)?
            }
            ListBox::Filter(which) => {
                let picks = self.current_picks;
                main_screen::filter_box_list(state, player, &self.names, picks, which)?
            }
            ListBox::PlanetSort(i) => (words(&main_screen::PLANET_SORTS), self.planet_sort[i]),
            ListBox::PlanetView => (words(&main_screen::PLANET_VIEWS), 0),
            ListBox::PlanetDetails => (words(&main_screen::PLANET_DETAILS), self.planet_details),
            ListBox::Government => {
                let pick = self.government_pick;
                let (all, picked) = main_screen::government_list(state, player, queued, pick)?;
                let name = |g: &u8| {
                    let name = moo3_sim::government::NAMES.get(usize::from(*g));
                    name.copied().unwrap_or_default().to_owned()
                };
                (all.iter().map(name).collect(), picked)
            }
            ListBox::Plan(rect) => {
                dev_plans::list(rect, state, self.strings.as_ref(), &self.plan_picks)?
            }
            ListBox::ChatEmpire => {
                let (_, others) = chat_people(state, player);
                let lines = others.into_iter().map(|(_, name)| name).collect();
                (lines, self.chat.empire)
            }
            ListBox::Propose => empires(main_screen::propose_targets(state, me()?), self.fo_target),
            ListBox::BattlePlan => {
                let window = self.ground.as_ref()?;
                window.plan_list(state, &self.names.strings)?
            }
            ListBox::Seat(i) => {
                let seat = self.setup.as_ref()?.players.get(i)?;
                (seat.empires.clone(), seat.person)
            }
        })
    }

    /// A click at `q` while a list is open: a line is picked, and the list
    /// closes wherever it was. `None` when no list is up; else the order it
    /// gives, if any.
    pub(crate) fn list_click(
        &mut self,
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Option<Command>> {
        let list = self.list(state, player, queued);
        let (open, list) = self.list_open.take().zip(list)?;
        moo3_client::screen::set_pressed(dropdown::CLOSE);
        let line = list.line_at(q);
        Some(line.and_then(|line| self.list_pick(open.of, line, state, player, queued)))
    }

    /// Line `line` of the list of `of` was picked.
    fn list_pick(
        &mut self,
        of: ListBox,
        line: usize,
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Command> {
        let me = main_screen::shown_empire(state, player);
        match of {
            ListBox::Analysed => {
                let all = main_screen::analysable_empires(state, me?);
                self.analysed = all.get(line).copied();
            }
            ListBox::Engagement => {
                let me = me?;
                let empire = self.analysed_now(state, me);
                let now = main_screen::engagement(state, me, empire, queued)?;
                let policy = u8::try_from(line).ok()?;
                return (policy != now).then_some(Command::SetBorderPolicy { empire, policy });
            }
            ListBox::Expedition => self.expedition_size = line,
            ListBox::GraphBy => self.history.by = line,
            ListBox::Matrix => {
                // Its school's button is pressed again (`0x45ad40`).
                self.matrix_empire = main_screen::matrix_empires(state, me?).get(line).copied();
                self.matrix_pick = None;
                self.matrix_scroll = None;
                self.matrix_info_scroll = 0;
            }
            ListBox::Fleets(menu) => {
                let mut picks = self.fleet_picks_now(state, player);
                let sort = u8::try_from(line).unwrap_or(0);
                match menu {
                    main_screen::FleetMenu::Forces => picks.sort = sort,
                    main_screen::FleetMenu::Ships => picks.ship_sort = sort,
                }
                self.fleet_picks = picks;
            }
            ListBox::Design(which) => {
                main_screen::pick_design_box(which, line, state, player, &mut self.new_design);
            }
            ListBox::Filter(which) => {
                main_screen::pick_filter(which, line, &mut self.current_picks);
            }
            ListBox::PlanetSort(i) => self.planet_sort[i] = line,
            ListBox::PlanetView => {}
            ListBox::PlanetDetails => self.planet_details = line,
            ListBox::Government => {
                let pick = self.government_pick;
                let (all, _) = main_screen::government_list(state, player, queued, pick)?;
                self.government_pick = all.get(line).copied();
            }
            ListBox::Plan(rect) => dev_plans::pick(rect, line, &mut self.plan_picks),
            ListBox::ChatEmpire => self.chat.pick_empire(line),
            ListBox::Propose => {
                let all = main_screen::propose_targets(state, me?);
                self.fo_target = all.get(line).copied();
            }
            ListBox::BattlePlan => self.ground.as_mut()?.pick_plan(state, line),
            ListBox::Seat(player) => {
                let person = line;
                self.setup_actions
                    .push(moo3_client::setup::Action::Empire { player, person });
            }
        }
        None
    }

    /// The FLEETS tab's sort box at `q`.
    pub(crate) fn fleet_sort_box(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<(ListBox, Area)> {
        use main_screen::FleetMenu;
        let ((layout, at, content), _) =
            self.fleets_panels(screen, origin, state, player, queued)?;
        moo3_client::screen::areas(layout, at, &content.view)
            .into_iter()
            .filter(|a| a.size == main_screen::SORT_BOX_SIZE && a.contains(q))
            .find_map(|a| {
                let menu = match a.name.as_str() {
                    "EUINRect" => FleetMenu::Forces,
                    main_screen::SHIP_SORT_BOX => FleetMenu::Ships,
                    _ => return None,
                };
                Some((ListBox::Fleets(menu), a))
            })
    }

    /// PROPOSE NEW BILL's empire box at `q`.
    pub(crate) fn propose_box(
        &self,
        screen: &moo3_data::layout::Layout,
        origin: [f32; 2],
        q: [f32; 2],
        state: &GameState,
        player: Option<EmpireId>,
        queued: &[Command],
    ) -> Option<Area> {
        let extras = self.senate_extras(screen, origin, state, player, queued);
        let (panel, at, content) = extras
            .iter()
            .find(|e| e.0.name == main_screen::PROPOSE_PANEL)?;
        let parts = moo3_client::screen::areas(panel, *at, &content.view);
        moo3_client::screen::hit(&parts, q)
            .filter(|a| a.name == main_screen::PROPOSE_EMPIRE)
            .cloned()
    }

    /// The empire box at `q` on a player's row of the hosted game, and
    /// that player's place.
    pub(crate) fn seat_box(&self, q: [f32; 2]) -> Option<(usize, Area)> {
        use moo3_client::{screen::areas, setup};
        let s = self.setup.as_ref().filter(|s| s.hosting)?;
        let (screen, ..) = self.setup_layouts()?;
        let list = areas(&screen, [0.0, 0.0], &s.content().view)
            .into_iter()
            .find(|a| a.name == setup::GAMES && a.contains(q))?;
        let rows = s.rows();
        let row = ((q[1] - list.at[1]) / setup::GAME_ROW) as usize;
        let i = s
            .games_first
            .min(rows.len().saturating_sub(setup::GAME_ROWS))
            + row;
        let (name, view) = rows.get(i)?;
        let l = self.all.get(&name.to_ascii_lowercase())?;
        let pos = l.roots().next()?.position().unwrap_or_default();
        let y = list.at[1] + row as f32 * setup::GAME_ROW;
        areas(l, [list.at[0] - pos[0], y - pos[1]], view)
            .into_iter()
            .find(|a| a.name == setup::PLAYER_EMPIRE && a.contains(q))
            .map(|a| (i, a))
    }

    /// The chat panel's empire box, when there is anyone to pick.
    pub(crate) fn chat_box(others: &[(u8, String)], a: &Area) -> Option<ListBox> {
        (a.name == chat::TO_EMPIRE && !others.is_empty()).then_some(ListBox::ChatEmpire)
    }
}
