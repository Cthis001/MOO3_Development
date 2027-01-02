//! Multiplayer transport (plan 4.3): framed, versioned messages over TCP,
//! the handshake that refuses a different build or different rule files,
//! and the commit hashes that bind each player's orders before anyone sees
//! them.
//!
//! The design is `docs/design/multiplayer-protocol.md`. Nothing here
//! touches game rules: the host relays and checks, and every machine runs
//! the same `moo3_sim` turn.

pub mod battles;
pub mod commit;
pub mod conn;
pub mod discovery;
pub mod frame;
pub mod lobby;
pub mod message;
pub mod relay;
pub mod save;
pub mod session;
pub mod sha256;
pub mod soak;
pub mod turn;
mod wait;
pub mod wire;

pub use battles::{
    BattleMove, BattleNews, BattleSide, BattleStep, Landing, Meeting, NoBattles, TakesPart, PHASES,
};
pub use commit::{build_id, commit_hash, data_id, new_salt, reveal_matches};
pub use conn::{Awake, Caller, Connection, Host, NetError, Versions};
pub use discovery::{discover, parse_address, Beacon, Found, GameInfo, Listing, LISTED_AT};
pub use lobby::{Lobby, LobbyChoice, LobbyState, Seat, Settings, Slot, StartGame};
pub use message::{Digest, Message, Recipients};
pub use relay::{Relay, RelayRoom, Ticket, RELAY_PORT};
pub use save::{LastTurn, LoadError, SaveGame, SavedTurn, Stored, NEWER};
pub use session::{Liveness, Person, Quiet, Roster, DROP_AFTER, HEARTBEAT_EVERY, LOBBY_SILENCE};
pub use turn::{
    client_listen, client_listen_news, client_say, client_turn, client_turn_fought,
    client_turn_heard, client_turn_played, dropped, fallen, host_listen, host_listen_news,
    host_say, host_turn, host_turn_fought, host_turn_heard, host_turn_played, Heard, News, Played,
    TurnError, HOST_QUIET, HOST_SILENCE,
};

/// Wire format version; both ends must match. It also goes up when the turn's
/// rules change, as [`build_id`] does not tell builds apart: see "When a rule
/// changes" in `docs/decisions/save-format.md`. 2 added the events,
/// victories and combat timer to the game settings; 3 each empire's flag
/// and colour to the game start; 4 to the lobby's seats and choices; 5
/// each empire's race picks to the game start; 6 to the lobby's seats
/// and choices; 7 the specials setting to the settings; 8 the turn timer;
/// 9 the battle messages (plan 4.8); 10 the battle mission order; 11 the
/// combats per turn to the settings; 12 the order that says how a person
/// takes part in a battle; 13 the order that names a planet; 14 the
/// bombardment phase's order; 15 the order for a task force put together
/// by hand; 16 the order that scraps single ships;
/// 17 the order to ignore a senate law; 18 commits passed on as they come,
/// the news of who left or came back, the last turn's orders to a new host,
/// and the order that dismisses a leader; 19 the order that sets the
/// regional zoning; 20 the orders for colony and outpost targets; 21 the
/// order that takes a design's ships out of the build queues and the one that
/// forbids forced labour; 22 a person's viceroys set the tax rates as the turn
/// opens, so an older build falls out of step; 23 migrants leave an
/// empire's systems in the order it gained them, the same way; 24 orders may
/// name a task force the same orders form, which an older build refuses; 25
/// the orders that lock a school's research slider and that call back a task
/// force sent to settle; 26 lost regions lose their seats of government, and
/// the other rules of `moo3_sim::PastRules::before_lost_seats`; 27 a senate
/// bill no one seconded outlives an election's count; 29 a planet that leaves
/// its owner has the places of its queued areas opened; 30 the orders waiting
/// for the turn in a save, which `Resync` sends (28 was never on main); 31 a
/// planet that leaves its owner loses its orbitals, and one taken in a ground
/// battle its queues; 32 the order that hands an empire over as the turn ends;
/// 33 the order that ends the computer's duties of the player's task forces;
/// 34 the advisers of a person who has their empire back give orders that turn;
/// 35 a person's kept tax and spending orders age as the original's do, and the
/// order for a share another slider pushed; 36 people on a planet nobody owns
/// grow and move by a limit that counts their empire's technologies on its
/// moons alone; 37 a battle starts when everyone in it has committed, the
/// phases end for everyone together, and the host's scheduler time; 38 empires
/// meet through wormholes too, by who owned what before the turn's migration, and
/// lose touch when no longer near; 39 a governor judges a farm or mine it may
/// scrap by what it made; 40 a turn stops for its people's battles also when the
/// computer's missions would call them off (no rule of the turn changed); 41 a gift
/// stays open once read, and takes answers; 42 a battle keeps the war it is
/// part of from lapsing; 43 a planet taken on the ground keeps Unrest2 until
/// the turn after; 44 the state a save may hold, which `Resync` sends too; 45
/// two empires of one race are two peoples, and a planet that breaks away goes
/// by who lives there; 46 a border policy relaxes and hardens by the smallest
/// chances too, sanctions raised to an embargo weigh as an embargo, and the New
/// Orions answer peace offers only, and a new contact has its spying risk at once;
/// 47 a new game forms the people's starting task forces once their first turn's
/// costs are kept; 48 moons are worked by the people most of a planet is, and
/// the upkeep a planet keeps for clearing its specials leaves out its taxes, and
/// the finance adviser's military band counts last turn's spy money, and
/// a computer empire's war footing goes by this turn's border policies; 49
/// troops aboard ships lost in a space battle are lost as the turn ends, after the
/// landings; 50 a computer empire calls back task forces under way to defend
/// its systems, the planet an assault aims at is drawn with the original's own
/// dice, and a ground battle's collateral damage goes by the shots a side fired; 51
/// a region is judged for a farm or a mine by the people who live there; 52 a ground battle is over
/// once everyone in it has committed, and the news of it; 53 a planet given to
/// another empire keeps the turn it was settled and is not marked conquered, nor is
/// one that breaks away; 54 a planet's militia fight with the attacker's equipment,
/// as in the original; 55 the order for the planet a side assaults in a space
/// battle; 56 a task force with an order ends once its last colony or outpost
/// ship, or its last transport, is lost, its other ships and its troops going to
/// the reserves; 57 task forces fire at the original's moments, at the
/// target it would choose, and planets, orbitals and system ships fight as
/// there; 58 a new game's homeworlds are staffed before their first turn, and the
/// New Orions' home has only the buildings they could build before they were given
/// their technologies; 59 missiles and fighters are sent at incoming ones too, and
/// go on from there at the nearest enemy; 60 a war that lapses takes its declaration
/// with it, so the two empires can sign treaties and trade agreements again; 61 a
/// game begun from one of the original's saves plays its first turn with what its
/// empires' governments and entourages do; 62 random events are rolled for the
/// empires still in the game, not for dead ones; 63 scouts, transports,
/// colony and outpost ships hide in a space battle, and in one somebody plays or
/// watches ships can be out of the enemy's sight; 64 a region works a turn in the unrest it had and
/// comes to its new unrest after, and a planet that breaks away or is given to
/// another empire settles at Unrest2; 65 a hit in a space battle does a random share
/// of its weapon's damage, fighters go for the nearest ship or planet at once and
/// fire together, and a battle ends when a side next looks at who is left; 66 growth
/// empties a region left with under 0.0008 people, an empty region weighed for
/// settlers leaves its planet's moons out, and one settled that turn is still
/// weighed as it was when empty; 67 a planet's system ships line up after the task
/// forces in a space battle; 68 a space battle's fleets, bases and planets pick
/// nothing to fire at on their first look, nor on the first after an order, so
/// fighters leave a little into it;
/// 69 planets spend their budgets and finish what they build before the turn's battles,
/// not after, so a ship finished this turn is in them; 70 a volley in a space battle
/// picks all its targets before any of it lands, and a ship two or more enemies are
/// after hits less often, one that nobody is after from further away; 71 forces marked
/// to disband, be scrapped or break up go before the turn's battles, not after; 72 the
/// fighters of a battle somebody watches or leads go round planets, and the computer's
/// turn to the nearest enemy in sight; 73 carriers and others that hide in a space battle
/// no longer do so behind an enemy's planet, a gun fires only as far as
/// it can hit, and as often as its mount and modifications let it, those with missiles or
/// fighters turn to far ones too, and enemies can be out of sight from the first moment;
/// 74 migrants go through wormholes, and through systems where their empire has only
/// people on a planet nobody owns or once had a planet;
/// 75 the New Orions scrap the ships they have in reserve past the most their
/// difficulty allows, their oldest designs first;
/// 77 a space battle goes on for ten seconds once it is decided or its time is up;
/// 78 a planet's moons keep a lookout in a space battle and stand as far out as their
/// own slots say, and what is launched looks for the enemy's launches too;
/// 79 the planets of a space battle face the way everyone starts out facing;
/// 80 task forces in a space battle are given places at their targets anew every
/// few seconds, go round each other, and turn at once as it starts;
/// 81 a game begun from one of the original's saves keeps the picks a player's race
/// was changed with;
/// 82 a region the growth spill settles goes by what it held while empty until the
/// next turn starts;
/// 84 a game begun from one of the original's saves knows which computer empires
/// found its ruins (83 was never used);
/// 85 in a watched space battle a fighters' way whose end is a cell off starts with
/// what its list held before, and ways go round the ships, not their task force;
/// 86 a task force that gets away from a space battle leaves the fighters it has out
/// behind, which can still win it, and it bombards and lands with the rest of its side
/// after a battle that side won;
/// 87 in a space battle those on cover orders fly round what is in their way and hide
/// where the original has them, and ways go round where a task force's ships are, which
/// nobody knows when the first ones are planned;
/// 88 what an empire sees of others' task forces is worked out once, as the turn ends,
/// along lanes explored at both ends, and at a star only where it can see on from there;
/// 89 a planet won in a ground battle works for its old owner to the turn's end, when the
/// ownership check hands it over, and a lost capital is replaced as the next turn opens;
/// 90 an auto-run game starts with the player's empire as the computer's, whose orders
/// come before the player's own on turn 1 and on the auto-run turn;
/// 91 the start message and the saves tell the network game's name;
/// 92 a new galaxy's black holes, neutron stars and wormholes are counted by rounding up,
/// as the original does;
/// 93 a person's empire under auto-run gets none of the computer players' modifiers for the
/// difficulty;
/// 94 what is on a planet itself, such as caves, adds no room to its moons' shares of the
/// limit, the New Orions' strike bombards once with all it has, and missile racks fired
/// empty in the battle add nothing to a bombardment;
/// 96 a splinter colony of its finder's own people is the finder's from the next
/// ownership check, which tells of the new colony (95 was given to other work);
/// 97 allies at a star with an enemy fight it in one battle together, not in one each;
/// 98 a planet nobody owns stays struck, so migrants keep away from one a bombardment
/// emptied, and a task force that got away from a battle keeps no colony ship from
/// landing there;
/// 99 the battles of a star are planned before the first is fought, and a task force
/// that got away from one is not in the next;
/// 101 a computer that chooses a planet to assault counts orbitals only for their own
/// planet, goes by the planets' worth as their last turn left it and draws with the
/// original's 32 bit squares (100 was given to other work);
/// 106 the clean-up of what a person's kept spending shares build comes out of their
/// own money when the viceroy splits the rest (102 to 105 were given to other work);
/// 107 a battle needs a fleet: planets alone, with their orbital ships, fight nobody,
/// and ships away on an Antaran expedition fight nowhere; orbital ships count for the
/// defences of their planet wherever those are weighed; a computer that meets an empire
/// for the first time in battle holds back by a draw with squared weights; and a game
/// loaded from one of the original's saves leaves out the buildings and areas destroyed
/// in the turn before;
/// 108 an empire's system ships bombard the planet its side won with the rest;
/// 109 an order given in one of a star's battles counts in that one alone;
/// 111 warships away on an Antaran expedition do not guard the system they left
/// against piracy (110 was given to other work);
/// 112 the New Orions' strike bombards the planet of any battle it won, on its
/// way too, and goes for the planet it was sent to;
/// 114 an order in a battle counts for an ally's ships on the giver's side as for
/// their own;
/// 115 a new game's homes count as border and threatened stars from the start, so
/// computer empires attack them, and computer empires trade planets and
/// promises in their exchanges, not technologies only (113 was given to
/// other work);
/// 117 what was destroyed on a planet still counts for its governor until the
/// planet's next turn, so it is not ordered again a turn too soon, and a side
/// in a battle decides about breaking off from its start on, by the fighters in
/// flight too (116 was given to other work);
/// 118 the New Orions stay at home: they send no scouts, settlers or Antaran
/// expeditions; and computer empires' scouts go through wormholes too;
/// 119 an empire's budget, and what others offer it, go by the gross product its
/// planets made on its last turn, those it has lost since among them;
/// 121 under auto-run the player's empire is a person's in its battles, which may
/// be called off, and to the computer empires that choose whom to attack (120
/// was given to other work).
/// 123 a task force wiped out in this turn's battle no longer keeps colony ships
/// from landing at its star that turn; farms go where the climate suits those who live in
/// the region; a colony ship that has landed no longer blockades the
/// empires after its owner; and to a colony ship's choice of planet a star is
/// inside its empire only when its lanes lead to the empire's own systems (122
/// is unused).
/// 125 a person's border policy follows a change of stance, as a computer
/// empire's starts to: a quiet front with a treaty or trade partner, total war
/// in a war (124 was given to other work);
/// 126 an empire may settle from the turn after it has found its neighbours
/// explored, not the same turn; its colony ships shun a planet beside a star it
/// has not explored where another empire lives, when it has met the empire of
/// that place's number; and they weigh planets for the people aboard;
/// 127 assassins and the random event strike a leader of the entourage, who is
/// gone the next turn, and spies no longer hold up or destroy ships and ground
/// units, as the original's never do;
/// 130 a game begun from a save of the original keeps what the diplomatic
/// messages in it give, ask for and counter with (128 and 129 were given to
/// other work);
/// 131 a spy who has been fingered escapes far less often, as the original
/// reads -1.5 in its table as -15, and a game begun from a save of the original
/// opens with its spy offices' edges;
/// 132 the governments' starting relations, the pull of a region on people who
/// move there and the chance of a mobilization center go by what the original
/// makes of its tables, not by what the files say;
/// 134 a leader who dies still helps its empire for the rest of that turn (133
/// was given to other work);
/// 135 task forces explore before people migrate and settle, so people a scout
/// finds are a colony the same turn;
/// 136 no empire researches the Antaran field;
/// 137 a viceroy wants the terraforming that suits the people with the most on
/// the planet, not its owner's, and the research of regions an empire's systems
/// list besides its planets counts for its budget's additional research;
/// 138 spaceports trade through wormholes too;
/// 139 in a space battle carriers and missile ships on cover orders aim at the
/// nearest enemy in sight, planets too, once it is known who is in sight;
/// 140 government areas and seats destroyed since a planet's last turn give
/// their share once more, and so do a region's destroyed buildings; a planet with
/// a government area works by the people it had before the battles; and the
/// regions keep the infrastructure the turn worked with;
/// 141 only the task forces in the battle, at most ten a side, bombard the planet
/// won and land their troops there;
/// 142 a player who comes back is told first who is away, and all count one just
/// back as playing when the host is lost;
/// 143 a new task force takes the fastest ships of the reserve first;
/// 144 the host tells where a player who comes back is;
/// 145 the version the game is played by, the original's or 1.3, in the
/// settings (no turn plays another way for it);
/// 146 a computer empire keeps all its troop transports or none, by the star of
/// the last group of free task forces;
/// 147 in a game of version 1.3 the senate's laws take effect;
/// 148 in a game of 1.3 a tribute is paid once a turn and received, whole;
/// 149 in a game of version 1.3 a battle called off bars nobody from a planet won
/// in another, and a star's later battle leaves out ships that are gone;
/// 150 a planet is worth nothing more for economy areas that hold every building
/// known;
/// 151 in a game of 1.3 a ground battle is fought at the intensity ordered
/// (`Command::GroundIntensity`), where the plan leaves it open;
/// 152 in a game of 1.3 a race's picks count in its ground units' combat rating;
/// 153 in a game of 1.3 an expedition sent from a black hole, or from the star
/// farthest from Orion, arrives the next turn;
/// 155 in a game of 1.3 an empire that breaks away has the effects of the
/// technologies it brings, and the New Orions' own five stay with them;
/// 156 in a game of 1.3 an empire that cannot pay for its forces scraps only what
/// covers the shortfall;
/// 157 in a game of the original's the troops of an empire that breaks away start
/// with the lowest equipment, and the New Orions' own five stay with them too;
/// 158 in a game of 1.3 an economy area that holds every building its owner
/// knows adds a point to what its planet is worth;
/// 159 in a game of 1.3 computer empires judge a trade by what it gives and takes,
/// a demand sours the relation by what it asks for and the tone of a message
/// counts;
/// 160 garrisons, the defence order, exchanges, capitals, grants, forced labour and
/// war losses go by the value a planet's last turn left, as in the original;
/// 161 in a game of 1.3 every spy mission has its effect, scandals cost what the
/// original's tables say and may name the spy's owner, and the spies' checks,
/// escapes, cover-up and refunds go by those tables;
/// 162 in a game of the original's a tribute costs its amount each turn, not all
/// that was paid before once more;
/// 163 in a game of 1.3 a planet in an exchange costs its full worth at least, also
/// between close friends;
/// 164 the host tells the others of a player who says nothing
/// ([`Message::PlayerQuiet`]), and of one who is gone in the battles too;
/// 166 in a game of 1.3 bombed, half-taken and orphaned planets recover: no ruins
/// count, no old claims are kept, and a dead empire holds no region;
/// 167 in a game of 1.3 nuclear, biological and chemical weapons used in a ground
/// battle turn every empire in contact against their user;
/// 168 in a game of 1.3 a computer empire that wants a counter-offer and finds nothing
/// to ask for refuses, where it gave no answer;
/// 169 in a game of 1.3 sanctions, an embargo and an open border change the trade of two
/// empires' spaceports too, each counted once, and the empire that has them promises
/// to end them;
/// 171 in a game of 1.3 each weapon in a space battle, a fighter's too, fires as soon as it
/// has recharged, and not every second and a half;
/// 172 in a game of 1.3 a gift is handed over once and only when it is accepted,
/// with what a counter-offer to it asks for, and computer empires accept every gift;
/// 174 in a game of 1.3 computers weigh a space battle rightly: missile racks and fighter
/// bays count, a task force whose weapons are gone counts for nothing, every ally's
/// relations decide a retreat, and strengths for a mission go by technology;
/// 175 in a game of 1.3 an empire's power counts each planet's people once and its own as
/// its own, and a special on a planet nobody owns counts once;
/// 176 in a game of 1.3 ships sent to settle count while they are on their way and no longer,
/// transports at the star that warships there pick are not sent twice, and beside a star it
/// has not explored an empire knows of the colonies of those it has met.
pub const PROTOCOL: u16 = 176;

/// The original game's port, so existing firewall rules keep working.
pub const DEFAULT_PORT: u16 = 25711;
