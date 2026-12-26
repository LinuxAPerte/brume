# Speed and memory

**Measured with version 0.2, on Windows. Version 0.3 was not measured again.**

Measured on 24 December 2026 against the Edge of the same PC, both with version 159.0.4402.78 of the engine.
Each figure is the median of twelve sessions, with the lowest and the highest one.

| | Brume | Edge |
| --- | --- | --- |
| Start until the page is drawn | 867 ms (823 to 907) | 1236 ms (1233 to 1239) |
| New tab until the page is drawn | 72 ms (66 to 78) | 28 ms (25 to 89) |
| Memory, 1 tab | 274 MB (269 to 277) | 281 MB (274 to 284) |
| Memory, 10 tabs | 572 MB (564 to 583) | 580 MB (564 to 589) |

Brume starts sooner, uses about the same memory, and opens a tab more slowly. These figures are those of one
PC (a recent desktop computer with 32 GB, Windows 11), with a small local page, a new profile used once before, and Edge
without its sign-in and its synchronisation. Windows was set to detect a proxy automatically: Brume does not
look for one through the name "wpad", which saves time at the start on such a PC. You can
[measure it on yours](development.md#speed).

Real sites use much more memory. With ten well-known ones, and the ordinary settings of each browser:

| Median, lowest and highest | Rounds | Brume | Edge | Brave | Firefox |
| --- | --- | --- | --- | --- | --- |
| Empty | 3 | 244 MB (236 to 248) | 508 MB (505 to 546) | 305 MB (301 to 309) | 725 MB (658 to 869) |
| Ten sites, after 1 minute | 9 | 1162 MB (1142 to 1424) | 1432 MB (1210 to 1597) | 1207 MB (1117 to 1490) | 1729 MB (1727 to 2301) |
| Ten sites, after 7 minutes | 9 | 1159 MB (1146 to 1305) | 1316 MB (1205 to 1365) | 1170 MB (1066 to 1215) | 1680 MB (1674 to 1730) |
| Ten sites, after 32 minutes | 7 | 666 MB (584 to 681) | 1298 MB (1153 to 1387) | 1091 MB (1025 to 1160) | not measured |

With ten sites, these are all the rounds made with the last versions of Brume, three of them, on the same evening. Firefox
has three rounds. The PC was not idle: a game, then other programs, ran during
a part of the rounds.

During the first minutes, Brume used as much as Brave, and our aim was higher. These versions closed the hidden tabs
after half an hour. They are now closed after a minute or two, which is not in these figures yet, and open again where
they were. Nobody touched the pages here: a tab where you wrote is not closed, and gives back less. These figures count
the memory that belongs to each browser alone, even when Windows has set it aside. What was really in the memory of the
PC, with the shared parts counted several times, gives another picture: Brume 855 MB, Edge 876 and Brave 1840 after 7
minutes, then 814, 908 and 1828 after 32 minutes. [How it is measured](development.md#memory).
