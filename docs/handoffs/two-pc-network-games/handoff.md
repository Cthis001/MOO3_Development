# Handoff: network games between real PCs (QA), 2026-12-27 and 28

QA only: no code was changed. Three PCs on one local network: Linux PC 1 and Linux PC 2 (the port under Linux) and a
Windows PC. Builds: 3c23ab27 for checks 1 to 3, then main 122077ed (protocol 71). Times are UTC.

## Result

Network games work between these PCs. Every game stayed in step, and every player who left could come back to
their own empire. One real fault was found: a host whose PC sleeps.

| Check | Result |
|---|---|
| 1. Find and join | Both PCs can host. Found in the LAN list and joined by typed address, in both directions, once both firewalls let the answers in |
| 2. Staying in step | 20 turns, then a long game (2 Arm Galaxy, Large, 8 computers) from turn 1 to 148: no message. Linux PC 1 took 1.4 s a turn in the small game, and 4 s in the long one (half of the turns under 4.0 s, nine in ten under 5 s) |
| 3. Save, load, rejoin | Turn 21 save and turn 148 save (2 MB): same figures, played on. The late one was made by 3c23ab27 and loaded by 122077ed |
| 4. Leaving (122077ed) | Host leaves: the other gets "Network connection lost." and the chat says what happens now, and becomes the host. Guest leaves: a chat line. Both rejoined |
| 5. Sleep, 90 s, Linux PC 1 | As a guest: told on waking, rejoined. **As the host: fault 1** |
| Three players, Windows hosting | In step from turn 1 to 16. The host closed on turn 11: Linux PC 2 was host within 2 s and Linux PC 1 connected to it. Windows then left twice more as a guest and got its empire back each time |
| 6. The original, both directions | Works. See the comparison below |

The turn 16 saves of Linux PC 1 and Windows differ in 5 of 321,196 bytes: the empire viewed from, and four that look like
connection numbers and a player's own option (read from the bytes, not proven).

## Faults, most important first

1. **The host's PC sleeps: the game splits in two.** *Fixed by PR 728 (plan row 4.17).* After 53 to 73 s Linux PC 2 took over and opened the next turn. On
   waking, Linux PC 1 went on hosting too, so the LAN list had a game from each of the two PCs. Linux PC 1 was told only
   "(Linux PC 2's player) has disconnected. Empire is reverting to AI control." `given_up()` in `crates/moo3-client/src/net.rs`
   answers for `Role::Guest` only. Limit of the test: an older "Network connection lost." box was still open on Linux PC 1
   while it slept, so a new box could have been missed; closing it showed none.
2. **After rejoining, the waiting screen shows others red who have ended their turn.** *Fixed by PR 729 (4.18).* The ended turn is kept (turn 12
   opened without a new press); only the display is wrong. `admit()` sends the `Resync` but not who has ended.
3. **The name decides which empire a returning player gets.** *Fixed by PR 729.* By the code (`admit()`), an unknown name gets the first
   free empire. With two players away, the join box's made-up name ("Name4156") can give one the other's empire.
   Not played. The box did not keep the name used before, on Windows or Linux PC 1.
4. **Nobody can see who is awaited during combat.** The others see only "Resolving Remaining Space Combats", for
   as long as one player has a Combat Scheduler open.
5. **"Join their game from MULTI-PLAYER" is hard to follow from the map.** GAME MENU has no such entry. The way is
   Escape, CONFIRM, then the main menu.
6. **Master's Notes return in a new network game** although DON'T SHOW was ticked before (3c23ab27). *Fixed by PR 729:
   a network game started on default options, and ticking the box saved those over the settings, the name included.* Linux PC 1's games
   were closed hard, but that was not the cause.

Already mended after 122077ed by PR 723: the LAN list renews itself, and typing over an address.

## The original beside the port

| | Original 1.2.5 | Port 122077ed |
|---|---|---|
| Host leaves | Back to the main menu, "Network connection lost." The game is over for the guests | The game goes on under a new host |
| Guest leaves | Chat: "EVON has disconnected. Empire is reverting to AI control." The host plays on | The same line, with the player's name |
| Coming back into a running game | Not possible: the game is still listed, but REQUEST JOIN does nothing | Works |
| Coming back through a save | RESUME GAME: works, and the save is sent at LAUNCH | Works |
| LAN list | The game blinks, 2 to 6 s shown and 3 to 8 s gone; it can be joined only while it shows | Steady |
| Starting too early | The host must tick a guest and wait for the guest's own green mark. LAUNCH before that starts the host alone and tells nobody | No such step |

A missing player's computer changes their plans, and that stays after they return, in both games. In the original,
Linux PC 2's empire (EVON) went from "Peace & Prosperity" to "HOLY WAR" between turns 4 and 7, military from 47 to 123 AU and
research from 27 to 12 AU. Its other policies and its taxes stayed. The port did the same to Windows, so it is no fault.

## Firewall

Both Linux PCs run ufw. A host needs TCP and UDP 25711 open. A PC that **searches** needs one more rule, because the
answer comes back from port 25711 to a random port:
`sudo ufw allow proto udp from <your local network> port 25711 comment 'MOO3 LAN search answers'`.
It is set on both PCs. An idea for the port: search from UDP port 25711 when it is free, so that one rule does for both.

## Linux PC 1

* It wakes by its own clock (`rtcwake -m mem -s 90`, needs the administrator password).
* Games run on invisible screens: the port on :102, the original on :101 (`tools/re/qa_copy.sh`). Don't drive games on :0,
  where the owner works.
* Notes, scripts, pictures and saves stay on that PC (`FINDINGS.md` has every observation, numbered).

## Not done

* PRs 728 (fault 1) and 729 (faults 2, 3 and 6) have to be tried on these PCs when a build has them.
* A second look at fault 1 with no older box open. It needs one more sleep, so ask the owner first.
