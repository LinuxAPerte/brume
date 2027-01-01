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

## What made version 0.5 lighter

Measured on 30 December 2026 on the same PC, on a hidden desktop, while other programs ran. "Before" is the version just
before these changes; the two programs ran in turn. Each figure is the median, with the lowest and the highest one. The
table above was not measured again.

**The interface is only told what changed.** Each part of the state used to be a message and a drawing of its own, with
every tab in it. What changed at once is now one message, where a tab that did not change is only named. The language of the
page was also written again at each drawing, which made the engine look at the style of every element.

| 70 tabs, 3 rounds | Before | After |
| --- | --- | --- |
| Title that changes for 10 seconds, sent to the interface | 2312 KB (2179 to 2312) | 111 KB (111 to 111) |
| The same, work of the interface | 1585 ms (1555 to 1774) | 267 ms (262 to 281) |
| The same, work of Brume itself | 250 ms (188 to 281) | 78 ms (47 to 94) |
| 20 changes of tab, sent to the interface | 467 KB (467 to 467) | 13 KB (13 to 13) |
| The same, work of the interface | 345 ms (338 to 381) | 65 ms (64 to 70) |
| One drawing where nothing changed, 5 series | 7.0 ms (6.2 to 7.4) | 0.5 ms (0.4 to 0.7) |

**On Windows, the engine draws with Ganesh, not with Graphite.** Both are parts of the engine. Graphite prepares its drawings
the first time that each one is needed, and nothing of the engine is kept from one session to the next. The version before
ran twice, to show the noise:

| Simple style | Rounds | Before | Before, again | Ganesh |
| --- | --- | --- | --- | --- |
| Start until the first drawing | 8 | 1048 ms (848 to 1461) | 873 ms (847 to 1107) | 682 ms (667 to 744) |
| Longest stop at the first settings | 4 | 243 ms (235 to 386) | 176 ms (117 to 224) | 47 ms (42 to 51) |
| Longest stop at the first menu | 4 | 58 ms (53 to 60) | 59 ms (58 to 60) | 16 ms (14 to 18) |
| Memory after every screen was opened | 4 | 179 MB (177 to 180) | 180 MB (180 to 181) | 194 MB (193 to 198) |

Measured again on 31 December with nothing else to test at the same time, 18 rounds, the program of the release: the first drawing came
after 745 ms instead of 916 (half of the rounds between 735 and 769, instead of 887 and 1404), and the first settings stood still for
58 ms instead of 125. The time until a page arrives did not change beyond the noise.

It has a price: 14 MB more in this last case, counted as the memory that belongs to each process alone. With ten heavy pages
the totals were the same (379 to 408 MB before, 379 to 393 after, 3 rounds). With the memory that the processes reserved, which
is what Windows counts against the computer, the two styles differ. The settings were gone through twice, 4 rounds:

| Memory reserved by all the processes | Before | Ganesh |
| --- | --- | --- |
| Simple style, in the settings | 534 MB (530 to 536) | 412 MB (409 to 416) |
| The same, 25 seconds later | 442 MB (360 to 448) | 327 MB (325 to 336) |
| Pixel style, in the settings | 450 MB (446 to 455) | 627 MB (592 to 649) |
| The same, 25 seconds later | 369 MB (365 to 371) | 341 MB (340 to 343) |

A picture that a page draws in a canvas, then reads, is not the same to the last bit as with Graphite: a page could tell the
two apart. Every page can already read that
the engine is WebView2, and the name of the graphics card. In the Pixel style, the figures varied too much to show a gain.

**What gave nothing, and was not kept or not touched:**

- At rest, Brume sends nothing to its interface, and its own process works for less than a thousandth of the time.
- Ganesh changed neither the work at rest nor the one of a page that scrolls beyond the noise.
- The hidden view of the blocker, asked to use less memory: no difference that could be measured.
- From the view of the interface to its first request, 160 to 270 ms go by inside the engine, which creates its files.
