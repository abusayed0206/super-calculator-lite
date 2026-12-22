# Memory use

Memory that one open calculator adds to the app, measured in the calculator tests on Linux. It counts what the emulator allocates, including its copy of the ROM. It does not include the window, the skins or the ROMs built into the program file. The whole app used about 198 MB on Windows when that was last checked.

"Emulated memory" is what the emulator provides to the original software. It is not a statement about the retail hardware.

## Summary

| Calculators | Count | App memory |
|---|---|---|
| ClassWiz, TI-30X and fx-5800P | 68 | 0.7 to 1.6 MB |
| ES PLUS series | 43 | 1.1 to 1.1 MB |
| Casio graphing | 83 | 42.3 to 42.8 MB |
| ClassPad | 9 | 88.0 to 88.3 MB |
| HP and TI graphing | 86 | 0.3 to 8.7 MB, TI-84 Evo 19.7 MB |
| HP, TI and Sinclair, 1972 to 1983 | 44 | 0.2 to 0.3 MB |

## Checks

Every calculator test also checks memory:

- 25 repeated calculations may add at most 64 KB.
- After closing the calculator, at most 64 KB may remain.

Every calculator passed both checks. The tables list one version of each HP 48, TI and newer graphing model, because its other versions use the same amount.

## Why some models use more

- **Casio graphing, about 42 MB.** The emulated flash chip reports 32 MB to the calculator, and the software expects that much. The monochrome models share this board, so they use the same amount.
- **ClassPad, about 88 MB.** These have 64 MB of emulated flash and 16 MB of RAM.
- **TI graphing.** The app keeps a second, clean copy of the flash so that Reset can restore it.

## ClassWiz, TI-30X and fx-5800P

| Model | ID | Emulated memory | App memory (MB) |
|---|---|---|---|
| fx-991EX | `fx-991ex` | 576 KB address space | 0.9 |
| fx-570EX | `fx-570ex` | 576 KB address space | 0.9 |
| fx-82EX | `fx-82ex` | 576 KB address space | 0.9 |
| fx-85EX | `fx-85ex` | 576 KB address space | 0.9 |
| fx-350EX | `fx-350ex` | 576 KB address space | 0.9 |
| fx-82CN X | `fx-82cnx` | 576 KB address space | 0.9 |
| fx-350CN X | `fx-350cnx` | 576 KB address space | 0.9 |
| fx-991CN X | `fx-991cnx` | 576 KB address space | 0.9 |
| fx-991CN X | `fx-991cnx-c` | 576 KB address space | 0.9 |
| fx-991CN X | `fx-991cnx-f` | 576 KB address space | 0.9 |
| fx-580VN X | `fx-580vnx` | 576 KB address space | 0.9 |
| fx-92+ Spéciale Collège | `fx-92-plus-speciale-college` | 576 KB address space | 0.9 |
| fx-991LA X | `fx-991lax` | 576 KB address space | 0.9 |
| fx-82LA X | `fx-82lax` | 576 KB address space | 0.9 |
| fx-350LA X | `fx-350lax` | 576 KB address space | 0.9 |
| fx-570LA X | `fx-570lax` | 576 KB address space | 0.9 |
| fx-82DE X | `fx-82dex` | 576 KB address space | 0.9 |
| fx-85DE X | `fx-85dex` | 576 KB address space | 0.9 |
| fx-87DE X | `fx-87dex` | 576 KB address space | 0.9 |
| fx-92 Spéciale Collège | `fx-92-speciale-college` | 576 KB address space | 0.9 |
| fx-92B Spéciale Collège | `fx-92b-speciale-college` | 576 KB address space | 0.9 |
| fx-95AR X | `fx-95arx` | 576 KB address space | 0.9 |
| fx-570AR X | `fx-570arx` | 576 KB address space | 0.9 |
| fx-991AR X | `fx-991arx` | 576 KB address space | 0.9 |
| fx-85CE X | `fx-85cex` | 576 KB address space | 0.9 |
| fx-350CE X | `fx-350cex` | 576 KB address space | 0.9 |
| fx-991RS X | `fx-991rsx` | 576 KB address space | 0.9 |
| fx-82SP X | `fx-82spx` | 576 KB address space | 0.9 |
| fx-82SP X II | `fx-82spx-2` | 576 KB address space | 0.9 |
| fx-85SP X II | `fx-85spx-2` | 576 KB address space | 0.9 |
| fx-350SP X | `fx-350spx` | 576 KB address space | 0.9 |
| fx-350SP X II | `fx-350spx-2` | 576 KB address space | 0.9 |
| fx-570SP X | `fx-570spx` | 576 KB address space | 0.9 |
| fx-570SP X II | `fx-570spx-2` | 576 KB address space | 0.9 |
| fx-991SP X | `fx-991spx` | 576 KB address space | 0.9 |
| fx-991SP X II | `fx-991spx-2` | 576 KB address space | 0.9 |
| fx-991CW | `fx-991cw` | 576 KB address space | 1.1 |
| fx-991CW | `fx-991cw-ey005a` | 576 KB address space | 1.1 |
| fx-991CN CW | `fx-991cncw` | 576 KB address space | 1.6 |
| fx-82DE CW | `fx-82decw` | 576 KB address space | 1.1 |
| fx-8200 AU | `fx-8200au` | 576 KB address space | 1.1 |
| fx-9910CW | `fx-9910cw` | 576 KB address space | 1.1 |
| fx-JP700CW | `fx-jp700cw` | 576 KB address space | 1.1 |
| fx-880BTG | `fx-880btg` | 576 KB address space | 1.6 |
| fx-92B Secondaire | `fx-92b-secondaire` | 576 KB address space | 1.6 |
| fx-999CN CW | `fx-999cncw` | 576 KB address space | 1.6 |
| fx-810DE CW | `fx-810de-cw` | 576 KB address space | 1.1 |
| Graph Light | `graph-light` | 576 KB address space | 1.1 |
| fx-82AR X | `fx-82arx` | 576 KB address space | 0.9 |
| fx-82CE X | `fx-82cex` | 576 KB address space | 0.9 |
| fx-83GT X | `fx-83gtx` | 576 KB address space | 0.9 |
| fx-85GT X | `fx-85gtx` | 576 KB address space | 0.9 |
| fx-97SG X | `fx-97sgx` | 576 KB address space | 0.9 |
| fx-991CE X | `fx-991cex` | 576 KB address space | 0.9 |
| fx-991DE X | `fx-991dex` | 576 KB address space | 0.9 |
| fx-82EX | `fx-82ex-cy230e` | 576 KB address space | 0.9 |
| fx-991DE X | `fx-991dex-cy251f` | 576 KB address space | 0.9 |
| fx-991EX | `fx-991ex-hardware` | 576 KB address space | 0.9 |
| fx-JP700 | `fx-jp700` | 576 KB address space | 0.9 |
| fx-JP900 | `fx-jp900` | 576 KB address space | 0.9 |
| fx-530AZ | `fx-530az` | 576 KB address space | 0.9 |
| fx-5800P | `fx-5800p` | 576 KB address space | 1.2 |
| fx-570ES PLUS | `fx-570esplus` | 576 KB address space | 0.7 |
| fx-82ES PLUS A | `fx-82esplusa` | 576 KB address space | 0.7 |
| fx-580VN X | `fx-580vnx-desktop` | 576 KB address space | 0.9 |
| TI-30X Plus MathPrint | `ti-30x-plus-mathprint` | 576 KB address space | 0.9 |
| TI-30X Prio MathPrint | `ti-30x-prio-mathprint` | 576 KB address space | 0.9 |
| TI-30X Pro MathPrint | `ti-30x-pro-mathprint` | 576 KB address space | 0.9 |

## ES PLUS series

| Model | ID | Emulated memory | App memory (MB) |
|---|---|---|---|
| fx-570VN PLUS | `fx-570vnplus` | 1 MB address space | 1.1 |
| fx-82LA PLUS, fx-350LA PLUS | `fx-82la-350la-plus-2` | 1 MB address space | 1.1 |
| fx-570LA PLUS, fx-991LA PLUS | `fx-570la-991la-plus-2` | 1 MB address space | 1.1 |
| fx-87DE PLUS | `fx-87deplus-2` | 1 MB address space | 1.1 |
| fx-991ID PLUS | `fx-991idplus-2` | 1 MB address space | 1.1 |
| fx-82ZA PLUS II | `fx-82zaplus-2` | 1 MB address space | 1.1 |
| fx-991ZA PLUS II | `fx-991zaplus-2` | 1 MB address space | 1.1 |
| fx-991ES PLUS C | `fx-991esplusc` | 1 MB address space | 1.1 |
| fx-55 PLUS | `fx-55plus` | 1 MB address space | 1.1 |
| fx-82ES PLUS | `fx-82esplus` | 1 MB address space | 1.1 |
| fx-82ES PLUS, fx-85ES PLUS, fx-350ES PLUS | `fx-82es-85es-350esplus-2` | 1 MB address space | 1.1 |
| fx-570ES PLUS, fx-991ES PLUS | `fx-570es-991esplus-2` | 1 MB address space | 1.1 |
| fx-300ES PLUS | `fx-300esplus-2` | 1 MB address space | 1.1 |
| fx-115ES PLUS | `fx-115esplus-2` | 1 MB address space | 1.1 |
| fx-991ES PLUS C | `fx-991esplusc-2` | 1 MB address space | 1.1 |
| fx-82AU PLUS II | `fx-82auplusii` | 1 MB address space | 1.1 |
| fx-100AU PLUS | `fx-100auplus` | 1 MB address space | 1.1 |
| fx-82AU PLUS II | `fx-82auplusii-2` | 1 MB address space | 1.1 |
| fx-100AU PLUS | `fx-100auplus-2` | 1 MB address space | 1.1 |
| fx-82/85/350ES PLUS | `fx-82esplus-black-330` | 1 MB address space | 1.1 |
| fx-82/85/350ES PLUS | `fx-82esplus-white-330` | 1 MB address space | 1.1 |
| fx-95SG PLUS | `fx-95sgplus-330` | 1 MB address space | 1.1 |
| fx-82AU PLUS | `fx-82auplus-330` | 1 MB address space | 1.1 |
| fx-500VN PLUS | `fx-500vnplus-330` | 1 MB address space | 1.1 |
| fx-86DE PLUS | `fx-86deplus-330` | 1 MB address space | 1.1 |
| fx-92 Collège 2D+ | `fx-92-2dplus-330` | 1 MB address space | 1.1 |
| fx-570ES | `fx-570es` | 1 MB address space | 1.1 |
| fx-82ES | `fx-82es` | 1 MB address space | 1.1 |
| fx-570VN PLUS | `fx-570vnplus-2` | 1 MB address space | 1.1 |
| fx-82DE PLUS | `fx-82deplus` | 1 MB address space | 1.1 |
| fx-82ZA PLUS | `fx-82zaplus` | 1 MB address space | 1.1 |
| fx-83GT PLUS | `fx-83gtplus` | 1 MB address space | 1.1 |
| fx-86DE PLUS | `fx-86deplus` | 1 MB address space | 1.1 |
| fx-92 Collège 2D+ | `fx-92-2dplus` | 1 MB address space | 1.1 |
| fx-991ES PLUS | `fx-991esplus` | 1 MB address space | 1.1 |
| fx-82/85/350ES PLUS | `fx-82esplus-black-30d` | 1 MB address space | 1.1 |
| fx-82/85/350ES PLUS | `fx-82esplus-white-30d` | 1 MB address space | 1.1 |
| fx-95SG PLUS | `fx-95sgplus-30d` | 1 MB address space | 1.1 |
| fx-82AU PLUS | `fx-82auplus-30d` | 1 MB address space | 1.1 |
| fx-500VN PLUS | `fx-500vnplus-30d` | 1 MB address space | 1.1 |
| fx-92B Collège 2D+ | `fx-92b-2dplus-30d` | 1 MB address space | 1.1 |
| fx-86DE PLUS | `fx-86deplus-30d` | 1 MB address space | 1.1 |
| fx-92 Collège 2D+ | `fx-92-2dplus-30d` | 1 MB address space | 1.1 |

## Saved between runs

Closing a calculator, or the app, writes its memory to `memory/<id>.state` in the app's folder (`%LOCALAPPDATA%\super-calculator` on Windows, `~/.config/super-calculator` on Linux). Opening it again continues from there. Only the 4 KB pages that differ from a new calculator are stored. A file that is damaged or from an incompatible version is renamed to `.old`, and the calculator starts as new. Reset, Erase memory deletes the file.

A crash or a forced shutdown loses what happened since the calculator was opened.

## Casio graphing

| Model | ID | Emulated memory | App memory (MB) |
|---|---|---|---|
| fx-CG100 | `fx-cg100-220` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG100 | `fx-cg100-210` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG100 | `fx-cg100-200` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| GRAPH MATH+ | `graph-math-plus-220` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| GRAPH MATH+ | `graph-math-plus-210` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| GRAPH MATH+ | `graph-math-plus-200` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-1AU GRAPH | `fx-1au-graph-220` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-1AU GRAPH | `fx-1au-graph-210` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-1AU GRAPH | `fx-1au-graph-200` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 | `fx-cg50` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| GRAPH 90+E | `graph90e` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 series | `cg-810f-380` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 | `fx-cg50-370` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| GRAPH 90+E | `graph90e-370` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 series | `cg-810f-370` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 | `fx-cg50-360` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| GRAPH 90+E | `graph90e-360` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 series | `cg-810f-360` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 | `fx-cg50-350` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| GRAPH 90+E | `graph90e-350` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG50 series | `cg-810f-350` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG10/20 | `cg-755a-312` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG10/20 | `cg-755f-312` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG10/20 | `cg-755d-200` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG10/20 | `cg-755d-104` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG10/20 | `cg-755d-103` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-CG10/20 | `cg-755a-102` | 8 MB RAM, 2 MB video, 32 MB flash | 42.8 |
| fx-9860GII SD | `fx-9860gii-sd` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GII SD | `fx-9860gii-sd-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GII SD | `fx-9860gii-sd-493a` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GII SD | `fx-9860gii-sd-493a-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GII | `fx-9860gii` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GII | `fx-9860gii-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GII | `fx-9860gii-495a` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GII | `fx-9860gii-495a-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIIs | `fx-9860giis` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIIs | `fx-9860giis-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860G AU+ | `fx-9860gau-plus` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860G AU+ | `fx-9860gau-plus-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860G AU | `fx-9860gau` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860G AU | `fx-9860gau-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860G | `fx-9860g` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 85 SD | `graph85-sd` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 75+E | `graph75-plus-e` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 75+ | `graph75-plus` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 75+ | `graph75-plus-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 75 | `graph75` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 75 | `graph75-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 95 | `graph95` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 95 | `graph95-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 95 | `graph95-493b` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 95 | `graph95-493b-204` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-837a-371` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-838a-371` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-835a-370` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-837a-370` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-838a-370` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-835a-360` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-837a-360` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-838a-360` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-835a-350` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-837a-350` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-838a-350` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-835a-340` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-837a-340` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9860GIII | `fx-9860giii-838a-340` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| fx-9750GIII | `fx-9750giii` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |
| GRAPH 35+E II | `graph35e2` | 8 MB RAM, 2 MB video, 32 MB flash | 42.3 |

## ClassPad

| Model | ID | Emulated memory | App memory (MB) |
|---|---|---|---|
| fx-CP400 | `classpad-02.01.7003.0000` | 16 MB RAM, 64 MB flash | 88.3 |
| ClassPad II | `classpad-02.01.7001.0000` | 16 MB RAM, 64 MB flash | 88.3 |
| ClassPad II | `classpad-02.01.7002.0000` | 16 MB RAM, 64 MB flash | 88.3 |
| ClassPad 330 PLUS | `classpad-3102` | 16 MB RAM, 64 MB flash | 88.0 |
| ClassPad 330 PLUS | `classpad-3103` | 16 MB RAM, 64 MB flash | 88.0 |

## HP and TI graphing

| Model | ID | Emulated memory | App memory (MB) |
|---|---|---|---|
| HP 48S | `hp-48s` | 32 KB RAM | 0.9 |
| HP 48SX | `hp-48sx` | 32 KB RAM | 0.9 |
| HP 48G | `hp-48g` | 32 KB RAM | 1.4 |
| HP 48G+ | `hp-48g-plus` | 128 KB RAM | 1.6 |
| HP 48GX | `hp-48gx` | 128 KB RAM | 1.6 |
| HP 38G | `hp-38g` | 32 KB RAM | 1.4 |
| HP 39G | `hp-39g` | 128 KB RAM | 2.9 |
| HP 40G | `hp-40g` | 128 KB RAM | 2.9 |
| HP 49G | `hp-49g` | 256 KB RAM | 5.3 |
| TI-73 | `ti-73` | 32 KB RAM | 1.1 |
| TI-83 Plus | `ti-83-plus` | 32 KB RAM | 1.1 |
| TI-83 Plus Silver Edition | `ti-83-plus-se` | 128 KB RAM | 4.2 |
| TI-85 | `ti-85` | 32 KB RAM | 0.3 |
| TI-86 | `ti-86` | 128 KB RAM | 0.7 |
| TI-84 Evo | `ti-84-evo` | 1.5 MB RAM | 19.7 |
| TI-84 Plus | `ti-84-plus` | 128 KB RAM | 2.2 |
| TI-84 Plus Silver Edition | `ti-84-plus-se` | 128 KB RAM | 4.2 |
| TI-89 | `ti-89` | 256 KB RAM | 4.5 |
| TI-89 Titanium | `ti-89-titanium` | 256 KB RAM | 8.6 |
| TI-92 Plus | `ti-92-plus` | 256 KB RAM | 4.7 |
| Voyage 200 | `ti-voyage-200` | 256 KB RAM | 8.7 |

## HP, TI and Sinclair, 1972 to 1983

| Model | ID | Emulated memory | App memory (MB) |
|---|---|---|---|
| HP-35 | `hp-35` | Processor registers only | 0.2 |
| HP-35 | `hp-35-early` | Processor registers only | 0.2 |
| HP-45 | `hp-45` | 0+a registers | 0.2 |
| HP-45 | `hp-45-early` | 0+a registers | 0.2 |
| HP-55 | `hp-55` | 0+a 10+a 20+a registers | 0.2 |
| HP-70 | `hp-70` | 0+a registers | 0.2 |
| HP-80 | `hp-80` | Processor registers only | 0.2 |
| HP-21 | `hp-21` | Processor registers only | 0.2 |
| HP-22 | `hp-22` | 0+8 8+8 registers | 0.2 |
| HP-25 | `hp-25` | 0+8 8+8 registers | 0.2 |
| HP-27 | `hp-27` | 0+10 registers | 0.2 |
| HP-29C | `hp-29c` | 0+10 10+10 20+10 registers | 0.2 |
| HP-31E | `hp-31e` | 0+20 registers | 0.2 |
| HP-32E | `hp-32e` | 0+20 registers | 0.2 |
| HP-33E | `hp-33e` | 0+20 registers | 0.2 |
| HP-33C | `hp-33c` | 0+20 registers | 0.2 |
| HP-34C | `hp-34c` | 0+40 registers | 0.2 |
| HP-37E | `hp-37e` | 0+30 registers | 0.2 |
| HP-38E | `hp-38e` | 0+30 registers | 0.2 |
| HP-38C | `hp-38c` | 0+30 registers | 0.2 |
| HP-10C | `hp-10c` | 0+8 e0+20 registers | 0.3 |
| HP-11C | `hp-11c` | 0+8 e0+20 registers | 0.3 |
| HP-12C | `hp-12c` | 0+8 e0+20 registers | 0.3 |
| HP-15C | `hp-15c` | 0+8 10+8 c0+20 e0+20 registers | 0.3 |
| HP-16C | `hp-16c` | 0+8 e0+20 registers | 0.3 |
| HP-41C | `hp-41c` | 0+10 c0+10 d0+10 e0+10 f0+10 registers | 0.2 |
| HP-41CV | `hp-41cv` | 0+10 c0+40 100+40 140+40 180+40 1c0+40 registers | 0.2 |
| HP-41CX | `hp-41cx` | 0+10 40+40 80+40 c0+40 100+40 140+40 180+40 1c0+40 registers | 0.3 |
| SR-50 | `sr-50` | Processor registers only | 0.2 |
| SR-50 | `sr-50-early` | Processor registers only | 0.2 |
| SR-50A | `sr-50a` | Processor registers only | 0.2 |
| SR-51 | `sr-51` | Processor registers only | 0.2 |
| SR-51A | `sr-51a` | Processor registers only | 0.2 |
| SR-51-II | `sr-51-ii` | Processor registers only | 0.2 |
| SR-52 | `sr-52` | 0+3c registers | 0.2 |
| SR-56 | `sr-56` | 0+1e registers | 0.2 |
| TI-42 MBA | `ti-42` | Processor registers only | 0.2 |
| TI-55 | `ti-55` | Processor registers only | 0.2 |
| TI-57 | `ti-57` | Processor registers only | 0.2 |
| TI-58 | `ti-58` | 0+3c registers | 0.2 |
| TI-58C | `ti-58c` | 0+40 registers | 0.2 |
| TI-59 | `ti-59` | 0+78 registers | 0.2 |
| TI Datamath | `ti-datamath` | Processor registers only | 0.2 |
| Sinclair Scientific | `sinclair-scientific` | Processor registers only | 0.3 |
