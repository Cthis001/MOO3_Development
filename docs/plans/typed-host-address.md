# Typing a host's address on MULTI-PLAYER SETUP (row 4.16)

QA, joining from one Linux PC to another on build 3c23ab27, found that an address typed over one
already there came out wrong, with digits in the name box; that Enter went back to LAN; that REFRESH
SERVERS always searches the LAN; and that AVAILABLE GAMES fills only after a search.

## Plan

1. Read the original's code for the screen, and do each step in a running copy of it. The copy is
   patched to search 127.0.0.2 only, where a script answers as a host would.
2. Do the same steps in the port.
3. Make the port do what the original does, faults included.
4. Tell players about the firewall in `tools/package/README.txt`.

## Outcome

| Step | Original | Port before | Port now |
|---|---|---|---|
| Type "192.168.86.180" in a full first box | nothing changes | digits spread over the other boxes | as the original |
| A point, or a third digit | cursor stays | goes to the next box | as the original |
| Tab in the address | round the four boxes | on to the name and the chat | as the original |
| Enter in a box other than the chat | nothing | joined, or created a game | as the original |
| Click in an address box, or on a game | the radio stays | chose IP Address, or LAN | as the original |
| REFRESH SERVERS | nothing | chose LAN and searched | as the original |
| AVAILABLE GAMES | by itself, every 2.5 seconds | only after LAN or REFRESH SERVERS | as the original |
| IP Address chosen | CREATE GAME and RESUME GAME grey until CANCEL or LAN; the list stays | both lit; the list emptied | as the original |
| CANCEL in SELECTED GAME INFO | empties the panel | the panel stayed | as the original |

Enter going back to LAN did not happen here with the port as it was before. Enter now does nothing there.
How it works in the original: [ui-layouts.md](../reverse-engineering/ui-layouts.md), "Multi-player
setup". The network protocol did not change.
