# Plan: ambassadors speak properly in version 1.3 (row 10.19, wordings)

Bugs 103, 115, 116, 117 and 177 of [original-bugs.md](../original-bugs.md). Bug 178 (a gift handed over whatever the
answer) is a turn rule and comes in a second PR; row 10.19 stays open until then. A game of the original version keeps
every text byte for byte, gaps included. Which version is asked of the game shown, never of the player's setting.

## What the sheets mean

* **Speaking, Target**: a people, 1 to 15, in the order of the sheets' own table `Species Values` (1 Humanoid, 2 Etherean,
  4 Cybernetik, 5 Ichthytosian, 7 Insectoid, 8 Saurian, 14 Avian ...). The words agree: 14 squawks, 5 swishes its tail.
  Certain; used.
* **Leader 1 to 6**: the speaker's ruler's priority, as the game numbers it (`PERSP`, `PersPriority`): 1 Diverse Society,
  2 Homogenist, 3 Diplomatic, 4 Terraforming, 5 Economist, 6 Expansionist. All six fit their words (4 speaks of the
  ecosystem, 5 of profit, 6 of lands kept from it). The sheets' own small table of leader numbers does not fit them
  (its 4 is Utopia), so this rests on the words and on the game's list. Used.
* **Leader 11, 13, 14**: past the end of that list. 13 and 14 read like the Paranoid and the Xenophobe of a list of quirks
  (`PERSQ`), but neither the number nor the quirk is in the game's data. Not certain; left out.
* **Religion**: always 0 or 1, with `%relig%` in nearly every line. No empire has a religion in the game's data. Left out.
* **Nature** (which excuse is given): an ambassador has none, but the ruler sent them and has one (`PERSN`, part of the
  game's state). The ruler's is used; its names are the rows of `Excuse selection`. A ruler unknown is Garden Variety.
* **`%loaded:N%`**: words with a meaning to one people. The lines name the wrong ones (the sea people speak of "Kode"), so
  those lines are ours now.

## Steps

1. This plan and the words file, `crates/moo3-client/src/ambassador_words.txt`. The table below is made from it.
2. Tests first: made-up sheets for each bug in both versions; a sweep over the real install.
3. Code, in `ambassador.rs` and `diplomacy_screen.rs` only:
   * **103**: the heading takes the half of the string that fits: RESPOND WITH THE FOLLOWING: or OFFER THE FOLLOWING:.
   * **115**: a request and a lead-in of its own for each of the 34 kinds. Ending an embargo or sanctions and paying
     tribute get friendly reasons; a warning and a threat get the sheets' own `Threat` reasons, which nothing used.
   * **116**: every row that fits speaker, listener and priority can be drawn; so can `Choice2` to `Choice4`; the answers'
     greetings are found under `Greeting`.
   * **117**: each kind of piece gets the spacing that the sheets' own notes ask for, and the joins in a format are mended
     before it is filled (a stop and `. We`, a space and `. "`, a comma before "ponders", the missing last stop).
     A cease-fire, armistice, accord or surrender says how many cycles of peace it brings, which the message carries.
     If it carries none, no terms are named. An offered surrender has no tribute figure yet (it is drawn when accepted).
   * **177**: a gift, a demand and an exchange have words of their own and name what is given or asked.
4. 40 sample speeches read through; what reads badly is changed here.
5. Bug rows, plan row, `diplomacy.md`, handoff, PR.

The dice stay seeded from the message, outside the turn. Words depend only on the message and the game's state, so both
players of a network game read the same. No rule, save, protocol or state hash changes.

## For cthis to look at

* A peace offer now tells how many cycles of peace it brings. The original knows the number and never shows it.
* The priority reading of Leader 1 to 6 (above) is a conclusion, not traced in the program.

## The gift rule (172)

Bug 178, the second pull request of the row: a rule of the turn, in a game of 1.3 only. Protocol 172.

1. A gift is handed over once, and only when it is accepted. Refused or left without an answer it moves nothing. Put off, it
   comes back and can be answered again.
2. Who gets it may ask for something more. If the giver agrees, the gift and what was asked for both move, as in an exchange, and
   it earns no goodwill: it has become a bargain. If the giver refuses or says nothing, nothing moves.
3. A computer empire accepts every gift, politely (emphasis 2) and without a roll, the New Orions and a senator asked by an
   isolated empire too. In the original it never answers one, so none would arrive.
4. A gift warms the relation once, when it is first read: not when it comes back after a stall, nor when the giver reads the answer.
5. A computer goes on refusing a counter-offer to its own gift, as in the original. A gift's `AcceptMods` stay unused.
6. What can no longer be given when the yes comes is left out, without goodwill: a planet the giver lost or gave away, a technology
   the taker knows by then, a war, embargo or sanctions against a third empire that are on already or an empire that is gone.

`GameState::gifts_need_a_yes` asks the edition and `PastRules::gifts_moved_unasked`, by which older 1.3 games load. It reaches the
diplomacy as `DiplomacyRules::gifts_need_a_yes`. A game of the original's keeps its dice, hashes and saves.

What follows from it:

* A gift arrives in the turn after it was read, as before: a computer's yes and the handing over are one step.
* The giver now hears from a computer that its gift was accepted.
* A person who never answers a gift loses it.
* A tribute promised in a gift starts once the gift is accepted. Promises between the two are not checked again at the yes.
* What a counter-offer asks for is not checked again either, as in an exchange.
* An older 1.3 save made while a gift lies unanswered: the gift waits for a yes. One that was put off was had already, so a
  technology or a planet is not given twice, but a promise between the two (a tribute) can be.

Tests: `crates/moo3-sim/tests/gifts.rs`, `diplomacy::tests::a_gift_of_1_3_takes_a_yes`, and in `crates/moo3-net/tests/saves.rs`
`a_game_of_1_3_with_gifts_moved_unasked_loads`.

## Every new or replaced wording

An id in capitals is a line of the original that ours replaces, for a fault in it; the others are new. `warm` is said with
the three gentlest manners, `plain` with the middle one, `cold` with the three hardest. The same id twice is a choice.

| When | Id | Our words |
|---|---|---|
| Lead-in: a call to an ally to fight an enemy | `lead.24` | We are at war with the %enemy%, and you are our ally. |
|  | `lead.24` | An alliance is worth only as much as the help it brings. |
|  | `lead.24` | Our alliance was made for times like these. |
| Lead-in: a better economic agreement | `lead.26` | Our trade has served us both well. |
|  | `lead.26` | Our economic agreement has proved its worth. |
| Lead-in: a better research agreement | `lead.30` | Our scientists have learned much from one another. |
|  | `lead.30` | Our joint research has proved its worth. |
| Lead-in: a gift | `lead.31` | We have brought something for you. |
|  | `lead.31` | Good neighbors share what they have. |
|  | `lead.31` | We would like you to think well of us. |
| Lead-in: a demand | `lead.32` | You have something that we want. |
|  | `lead.32` | We have come for what is due to us. |
|  | `lead.32` | There is something of yours that we need. |
| Lead-in: an exchange | `lead.33` | We have a bargain to propose. |
|  | `lead.33` | Each of us has something that the other could use. |
|  | `lead.33` | A fair trade enriches both sides. |
| Request: release the other from tribute | `ask.4` | release you from all tribute to us |
|  | `ask.4` | end the tribute that you pay us |
|  | `ask.4` | ask no more tribute of you |
| Request: end our embargo | `ask.11` | end our embargo against you |
|  | `ask.11` | lift the embargo on all trade with your civilization |
|  | `ask.11` | open our markets to you once more |
| Request: ease our embargo to sanctions | `ask.12` | ease our embargo against you to trade sanctions |
|  | `ask.12` | replace our embargo against you with milder sanctions |
|  | `ask.12` | allow some trade with you again, though our sanctions remain |
| Request: end our sanctions | `ask.13` | end our trade sanctions against you |
|  | `ask.13` | withdraw all sanctions against your civilization |
|  | `ask.13` | free our trade with you from all sanctions |
| Request: pay tribute | `ask.15` | pledge you a tribute of %tribute% AU each cycle |
|  | `ask.15` | grant you %tribute% AU each cycle in tribute |
|  | `ask.15` | pledge you regular tribute |
|  | `ask.15` | agree to pay you tribute |
| Request: a cease-fire | `ask.16` | agree to a cease-fire of %turns% cycles |
|  | `ask.16` | hold your fire for %turns% cycles, as we shall hold ours |
|  | `ask.16` | agree to a cease-fire between us |
|  | `ask.16` | hold your fire, as we shall hold ours |
| Request: an armistice | `ask.17` | agree to an armistice of %turns% cycles |
|  | `ask.17` | join us in an armistice that lasts %turns% cycles |
|  | `ask.17` | agree to an armistice with our civilization |
|  | `ask.17` | join us in an armistice |
| Request: a peace accord | `ask.18` | sign a peace accord with us that binds us both for %turns% cycles |
|  | `ask.18` | end this war with a peace accord of %turns% cycles |
|  | `ask.18` | sign a peace accord with our civilization |
|  | `ask.18` | end this war and make peace with us |
| Request: a conditional surrender | `ask.19` | accept our surrender, and with it our tribute, on condition of %turns% cycles of peace |
|  | `ask.19` | grant us %turns% cycles of peace in return for our surrender and our tribute |
|  | `ask.19` | accept our conditional surrender and our tribute |
|  | `ask.19` | grant us peace in return for our surrender and our tribute |
| Request: a call to an ally | `ask.24` | declare war on the %enemy% |
|  | `ask.24` | join us in our war against the %enemy% |
|  | `ask.24` | honor our alliance and go to war with the %enemy% |
|  | `ask.24` | honor our alliance and join us in our war |
| Request: an economic agreement | `ask.25` | sign an economic trade agreement with us |
|  | `ask.25` | enrich us both with an economic trade agreement |
|  | `ask.25` | begin a lasting economic partnership with us |
|  | `ask.25` | join us in an economic trade treaty |
| Request: a better economic agreement | `ask.26` | improve our economic trade agreement |
|  | `ask.26` | widen the trade that we already share |
|  | `ask.26` | build further upon our economic agreement |
| Request: an intelligence agreement | `ask.27` | exchange military intelligence with us |
|  | `ask.27` | agree to a regular trade in military intelligence |
|  | `ask.27` | share what your agents learn, as we shall share what ours do |
|  | `ask.27` | join us in a military intelligence treaty |
| Request: a research agreement | `ask.29` | sign a research agreement with us |
|  | `ask.29` | join us in a program of scientific exchange |
|  | `ask.29` | exchange scientific knowledge with us regularly |
|  | `ask.29` | open your laboratories to our scientists, as we shall open ours to yours |
| Request: a better research agreement | `ask.30` | improve our research agreement |
|  | `ask.30` | widen the research that we already share |
|  | `ask.30` | build further upon our scientific exchange |
| Request: a gift | `ask.31` | accept our gift of %given% |
|  | `ask.31` | accept %given% as a gift from us |
|  | `ask.31` | take %given% as a token of our friendship |
|  | `ask.31` | accept our gift |
| Request: a demand | `ask.32` | give us %asked% |
|  | `ask.32` | hand over to us %asked% |
|  | `ask.32` | yield to us %asked% |
|  | `ask.32` | give us what we ask |
| Request: an exchange | `ask.33` | give us %asked% in exchange for %given% |
|  | `ask.33` | trade us %asked% for %given% |
|  | `ask.33` | take %given% in return for %asked% |
|  | `ask.33` | accept %given% from us |
|  | `ask.33` | let us have %asked% |
|  | `ask.33` | make an exchange with us |
| Reason: releasing the other from tribute | `why.4` | You have paid us enough |
|  | `why.4` | We have no wish to grow rich at your expense |
|  | `why.4` | We would sooner have your friendship than your money |
| Reason: ending or easing an embargo, ending sanctions | `why.11` | This quarrel over trade has cost us both enough |
|  | `why.11` | We see that you have mended your ways |
|  | `why.11` | Our peoples gain more from trade than from quarrels |
|  | `why.12` | You have taken some steps in the right direction |
|  | `why.12` | We see that matters between us are improving |
|  | `why.12` | We were perhaps harder on you than we had to be |
|  | `why.13` | Your recent conduct gives us no more cause for complaint |
|  | `why.13` | We would rather trade with you than punish you |
|  | `why.13` | The time for penalties is past |
| Reason: paying tribute | `why.15` | We gave you our word, and we keep it |
|  | `why.15` | We know who is the stronger of us |
|  | `why.15` | Your good will is worth more to us than money |
| After a gift, put gently (Beg to Reason) | `gift.follow.warm` | , and we hope that it pleases you! |
|  | `gift.follow.warm` | . May it serve you well! |
|  | `gift.follow.warm` | . We ask for nothing in return! |
| After a gift, stated | `gift.follow.plain` | . We ask for nothing in return! |
|  | `gift.follow.plain` | . Use it well! |
| After a gift, put hard (Argue to Demand) | `gift.follow.cold` | . Do not forget who gave it! |
|  | `gift.follow.cold` | , and remember that we can afford to be generous! |
| Answer to a gift, warm (Humble to Polite) | `gift.style.warm` | thank you with all our hearts for your gift, |
|  | `gift.style.warm` | are deeply moved by your generous gift, |
|  | `gift.0.warm` | but we cannot in good conscience take it |
|  | `gift.0.warm` | but we must ask you to keep it for yourselves |
|  | `gift.1.warm` | but we are sorry to say that we cannot speak of it now |
|  | `gift.2.warm` | and we ask only for a little time before we take it |
|  | `gift.3.warm` | but what would help us most is %for1% |
|  | `gift.4.warm` | and we accept it with joy |
|  | `gift.4.warm` | and we take it most gladly |
|  | `gift.end.warm` | . Your kindness will be remembered! |
|  | `gift.end.warm` | , and we wish your people well! |
| Answer to a gift, Formal | `gift.style.plain` | have been told of your gift, |
|  | `gift.style.plain` | acknowledge the gift that you offer, |
|  | `gift.0.plain` | but we must decline it |
|  | `gift.0.plain` | but we cannot accept it |
|  | `gift.1.plain` | but we can give you no answer now |
|  | `gift.2.plain` | and we shall let you know whether we take it |
|  | `gift.3.plain` | and we would ask for %for1% besides |
|  | `gift.4.plain` | and we accept it |
|  | `gift.4.plain` | and we shall put it to good use |
|  | `gift.end.plain` | . We have nothing to add! |
|  | `gift.end.plain` | . That concludes the matter! |
| Answer to a gift, cold (Cool to Insulting) | `gift.style.cold` | have looked over your so-called gift, |
|  | `gift.style.cold` | have heard of the trifle that you call a gift, |
|  | `gift.0.cold` | and you may keep it |
|  | `gift.0.cold` | but we want nothing of yours |
|  | `gift.1.cold` | but it hardly deserves an answer |
|  | `gift.2.cold` | but we are in no hurry to take it |
|  | `gift.3.cold` | but it is not enough without %for1% |
|  | `gift.4.cold` | and we suppose that we may as well take it |
|  | `gift.4.cold` | and we shall take it, for what little it is worth |
|  | `gift.end.cold` | . Do not expect any thanks! |
|  | `gift.end.cold` | . Do not think that it buys our friendship! |
| Answer to a demand, warm (Humble to Polite) | `demand.style.warm` | have heard your demand with great concern, |
|  | `demand.style.warm` | have listened with care to what you ask of us, |
|  | `demand.0.warm` | but we beg you to understand that we cannot give it up |
|  | `demand.0.warm` | but we are truly unable to part with it |
|  | `demand.4.warm` | and we yield it to you without delay |
|  | `demand.4.warm` | and we shall gladly let you have it |
|  | `demand.end.warm` | . We hope that there will be peace between us! |
|  | `demand.end.warm` | , and we hope that you will think no worse of us! |
| Answer to a demand, Formal | `demand.style.plain` | have heard your demand, |
|  | `demand.style.plain` | have considered what you ask of us, |
|  | `demand.0.plain` | but we will not hand it over |
|  | `demand.0.plain` | but our answer is no |
|  | `demand.4.plain` | and you shall have what you ask |
|  | `demand.4.plain` | and we agree to hand it over |
|  | `demand.end.plain` | . We consider the matter closed! |
|  | `demand.end.plain` | , and there is no more to be said! |
| Answer to a demand, cold (Cool to Insulting) | `demand.style.cold` | have heard your insolent demand, |
|  | `demand.style.cold` | have listened to your threats long enough, |
|  | `demand.0.cold` | and you shall have nothing from us |
|  | `demand.0.cold` | but you will have to do better than that |
|  | `demand.4.cold` | and you may take it and leave us in peace |
|  | `demand.4.cold` | and we shall throw it to you, as one throws a bone to a beast |
|  | `demand.end.cold` | . Do not try our patience again! |
|  | `demand.end.cold` | . Now leave us! |
| Goods in a message: what the speaker's side gives | `ours.tech` | %name% technology |
|  | `ours.planet` | the planet %name% |
|  | `ours.4` | our promise to end the tribute that you pay us |
|  | `ours.11` | our promise to end the embargo against you |
|  | `ours.12` | our promise to ease the embargo against you |
|  | `ours.13` | our promise to end the sanctions against you |
|  | `ours.15` | a tribute from us of %tribute% AU each cycle |
|  | `ours.15` | regular tribute from us |
|  | `ours.against.6` | our promise of trade sanctions against the %enemy% |
|  | `ours.against.7` | our promise of a full embargo, in place of sanctions, against the %enemy% |
|  | `ours.against.8` | our promise of an embargo against the %enemy% |
|  | `ours.against.9` | our promise to end all trade with the %enemy% |
|  | `ours.against.11` | our promise to end the embargo against the %enemy% |
|  | `ours.against.12` | our promise to ease the embargo against the %enemy% |
|  | `ours.against.13` | our promise to end the sanctions against the %enemy% |
|  | `ours.against.14` | our promise of war on the %enemy% |
|  | `ours.other` | our word on a certain matter |
| Goods in a message: what the side spoken to gives | `yours.tech` | %name% technology |
|  | `yours.planet` | the planet %name% |
|  | `yours.4` | your promise to end the tribute that we pay you |
|  | `yours.11` | your promise to end the embargo against us |
|  | `yours.12` | your promise to ease the embargo against us |
|  | `yours.13` | your promise to end the sanctions against us |
|  | `yours.15` | a tribute from you of %tribute% AU each cycle |
|  | `yours.15` | regular tribute from you |
|  | `yours.against.6` | your promise of trade sanctions against the %enemy% |
|  | `yours.against.7` | your promise of a full embargo, in place of sanctions, against the %enemy% |
|  | `yours.against.8` | your promise of an embargo against the %enemy% |
|  | `yours.against.9` | your promise to end all trade with the %enemy% |
|  | `yours.against.11` | your promise to end the embargo against the %enemy% |
|  | `yours.against.12` | your promise to ease the embargo against the %enemy% |
|  | `yours.against.13` | your promise to end the sanctions against the %enemy% |
|  | `yours.against.14` | your promise of war on the %enemy% |
|  | `yours.other` | your word on a certain matter |
| Their answer to our counter-offer, warm (Humble to Polite) | `counter.style.warm` | are glad to have your counter-offer, |
|  | `counter.style.warm` | are grateful that you have named your terms, |
|  | `counter.0.warm` | but it pains us that we cannot give you %for1% |
|  | `counter.0.warm` | but we are sorry to say that we cannot agree |
|  | `counter.1.warm` | but we are sorry to say that we cannot answer you now |
|  | `counter.2.warm` | and we ask only for a little time to think |
|  | `counter.3.warm` | and we hope to talk with you some more |
|  | `counter.4.warm` | and we shall gladly add %for1% |
|  | `counter.4.warm` | and we gladly agree |
| Their answer to our counter-offer, Formal | `counter.style.plain` | have considered your counter-offer, |
|  | `counter.style.plain` | have studied the terms that you named, |
|  | `counter.0.plain` | but we will not add %for1% |
|  | `counter.0.plain` | but we do not agree |
|  | `counter.1.plain` | but we can give you no answer now |
|  | `counter.2.plain` | and we shall let you know what we decide |
|  | `counter.3.plain` | but there is more to discuss |
|  | `counter.4.plain` | and we agree to add %for1% |
|  | `counter.4.plain` | and we agree |
| Their answer to our counter-offer, cold (Cool to Insulting) | `counter.style.cold` | have looked over your so-called counter-offer, |
|  | `counter.style.cold` | have heard what you dare to want besides, |
|  | `counter.0.cold` | but you will never have %for1% |
|  | `counter.0.cold` | and our answer is no |
|  | `counter.1.cold` | and we see no need to answer |
|  | `counter.2.cold` | but you will have to wait until we have time for you |
|  | `counter.3.cold` | but we are not done with you yet |
|  | `counter.4.cold` | and you may have %for1%, if it will keep you quiet |
|  | `counter.4.cold` | and we suppose that we may as well agree |
| Their answer to our counter-offer to a gift of theirs: refused, the gift does not come either | `counter.gift.0.warm` | but it pains us that we cannot give you %for1%, and so we must take back our gift |
|  | `counter.gift.0.warm` | but we are sorry to say that we cannot agree, and so we must take back our gift |
|  | `counter.gift.0.plain` | but we will not add %for1%, and we take back our gift |
|  | `counter.gift.0.plain` | but we do not agree, and we take back our gift |
|  | `counter.gift.0.cold` | but you will never have %for1%, and you have lost our gift as well |
|  | `counter.gift.0.cold` | and our answer is no, and you have lost our gift as well |
| Counter-offer that names nothing | `counter.none` | something more |
| Greeting, Beg or Humble | `GRTG106` | We swim in your shadow, oh mighty %race%. |
|  | `GRTG109` | %race%, I come to you for the sake of harmony between us. |
| Greeting, Plead or Appreciative | `GRTG202` | Thank you for hearing us, %race%. |
| Greeting, Declare or Cold | `GRTG602` | You had better pay attention, %race%. |
|  | `GRTG606` | %race%, the deep is patient, but we are not. |
| Greeting, Demand or Insulting | `GRTG709` | Ah, here is the one from the dry lands. |
|  | `GRTG710` | Here comes the destroyer of worlds and winds. |
|  | `GRTG713` | You may be of use to us yet, little %race%. |
| Lead-in: a non-aggression pact | `LEAD012` | Wise neighbors keep their weapons pointed elsewhere. |
| Lead-in: open borders | `LEAD062` | The time has come to open our borders to trade. |
| Lead-in: a full alliance | `LEAD081` | We would stand beside you, in attack as in defense. |
| Request: an embassy | `EMB103` | open embassies on one another's home worlds |
| Request: a non-aggression pact | `OFFR101` | sign a Non-Aggression Pact with us |
|  | `OFFR103` | pledge yourselves to a Non-Aggression Pact with us |
| Request: a defensive alliance | `OFFR161` | enter into a defensive military alliance with us |
| Request: a full alliance | `OFFR171` | enter into a full military alliance with us |
| Declaration: ending tribute | `OFFR712` | end all tribute to your civilization |
|  | `OFFR713` | terminate all tribute to you |
| Declaration: ending treaties | `OFFR743` | withdraw from all treaties with you |
|  | `OFFR744` | abrogate all treaties between our civilizations |
| Declaration: an embargo | `OFFR761` | declare an embargo against your civilization |
| Declaration: war | `OFFR773` | declare an immediate state of war with you |
| Declaration: ending trade agreements | `OFFR1293` | cancel all trade agreements with you |
|  | `OFFR1294` | abrogate all trade agreements between our civilizations |
| Declaration: sanctions | `OFFR1303` | impose trade sanctions on you |
| Declaration: sanctions raised to an embargo | `OFFR1311` | raise our trade sanctions against you to an embargo |
|  | `OFFR1312` | turn our previous trade sanctions against you into an embargo |
|  | `OFFR1313` | replace our trade sanctions against you with an embargo |
|  | `OFFR1314` | step up our trade sanctions against you to a full embargo |
| How it is put, Beg | `PSTY103` | trust in your kindness and ask you to |
| How it is put, Reason | `PSTY302` | think it reasonable for you to |
|  | `PSTY303` | believe that it would benefit us both for you to |
|  | `PSTY304` | suggest that you |
|  | `PSTY305` | ask you to consider whether you might |
|  | `PSTY306` | wish to discuss whether you might |
|  | `PSTY307` | ask for an audience, in the hope that you will |
|  | `PSTY308` | would like you to think it over and |
|  | `PSTY309` | ask that you |
|  | `PSTY310` | request a parley, in the hope that you will |
|  | `PSTY312` | calculate that it would be wise for you to |
| How it is put, State | `PSTY401` | would like you to |
|  | `PSTY402` | wish you to |
|  | `PSTY403` | want you to |
|  | `PSTY404` | propose that you |
|  | `PSTY405` | hereby invite you to |
|  | `PSTY406` | formally ask you to |
| How it is put, Argue | `PSTY502` | feel that you could not possibly refuse to |
|  | `PSTY503` | would think you wrong not to |
|  | `PSTY504` | would consider it unfriendly of you not to |
|  | `PSTY505` | would take it amiss if you did not |
|  | `PSTY506` | are certain that you must |
| How it is put, Declare | `PSTY602` | say that you shall |
|  | `PSTY603` | see no alternative but for you to |
|  | `PSTY605` | say that you will do well to |
| After a proposal, State | `PFOL402` | . What do you say? |
| After a proposal, Argue | `PFOL505` | , for surely we can come to an agreement, whatever our misunderstandings! |
| After a proposal, Declare | `PFOL604` | , if you ever want to see calm waters again! |
| After a proposal, Demand | `PFOL710` | . Be warned, %race%, we hold little regard for dwellers on dry land! |
|  | `PFOL711` | , lest we come and feed on you! |
|  | `PFOL713` | , so that we need not send you to the crushing depths! |
|  | `PFOL714` | . Dishonorable reptiles, no ocean will ever welcome you! |
|  | `PFOL717` | . By all logic, you do not want to anger us! |
| How an answer is put, Cool | `RSTY506` | have received your message, |
| How an answer is put, Cold | `RSTY604` | have reluctantly listened to your suggestion, |
| After an answer, Cool | `RFOL501` | , and that is all we have to say about it! |
| Reason: praise | `TEMP002` | We trust that you value our praise more than mere money |
| Reason: war | `TEMP316` | You ask why? Because we can |
|  | `TEMP318` | I am in a very destructive mood. Thank you for volunteering as a target |
|  | `TEMP331` | In the past few years we have grown quite close. Our citizens all wish to meet you, and they are on their way right now |
| How it is declared, Argue: before good news too | `PDST503` | tell you bluntly that we |
| How it is declared, Declare: some declarations say "declare" themselves | `PDST603` | have this to say to you: we |
