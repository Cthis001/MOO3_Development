# Plan: a lone colony's savings (row 7.4)

Question (QA, a network game of 1.3, build df588ca1): Celtsi III, its empire's only colony, sends nothing to the treasury for
over 70 turns while it saves up 45,099 AU. The turn after a second colony is founded it sends 30,475 AU at once. Does
the original do that? And why do the top bar and the LEDGER differ on those two turns?

1. Read the rule in our notes and code: when a planet sends a gift, and who gets the empire's grants.
2. Check both against the original's program (`0x6993b0`, `0x65d830`, `0x67cba0`, `0x675800`).
3. Set the original's own saves of one-colony empires beside that reading, turn by turn: grant, balance, income, gift.
   Then play one turn from each in the port and compare the same figures.
4. Check whether an Original and a 1.3 game differ.
5. The LEDGER's beginning balance: read it in the original's saves beside the treasury.
6. If ours differs, fix it (protocol 169). If not, change no rule and write the fault down in `original-bugs.md`.
