# Calculator File Formats and Layouts

This document describes the file formats, image layouts, and identification markers for each calculator family supported by Super Calculator.

## HP Calculators (HP-35 through HP-48)

HP calculators use ROM images extracted from hardware or emulators. ROMs are identified by size and content hashes.

**Common sizes:**
- HP Classic series (11C, 15C, 16C, 25, 35, 45, 55, 67, 97): ~4 KB
- HP Spice series (11C, 12C, 15C): ~4–8 KB  
- HP Woodstock series (21, 22, 25): ~1 KB

**Sources:**
- Nonpareil emulator (open source): includes documented ROM extracts for HP-21, 22, 25, 27, 29C, 32E, 33C, 34C, 35, 37E, 38C, 45, 55, 80
- Museum of HP Calculators (David Hicks): permission-based access to hardware images

## Sinclair Calculators (SR-50 through SR-56)

Sinclair calculators use Z-80 CPU emulation with ROM-based firmware.

**ROM identification:**
- File size: typically 2–4 KB
- CPU: Z-80 (Zilog)
- Architecture: Sinclair Scientific (SR-50/51) → Sinclair 100-series (SR-52/56)

**Extraction sources:**
- Nonpareil emulator: contains Sinclair Scientific ROM dumps
- Hardware ROM extraction: via ROM programmer or emulator dumps

## TI Calculators (TI-57 through TI-Voyage 200)

TI calculators span multiple architectures and ROM formats.

### Z80 Models (TI-73, TI-83, TI-83 Plus, TI-84 Plus series)

**ROM structure:**
- TI OS + application firmware
- Size: 32 KB–512 KB depending on model
- Format: Intel HEX (.hex) or binary (.bin/.rom)
- File extension: `.83u`, `.84u`, `.89u` (for TiEmu/Wabbitemu)

**Identification markers:**
- TI-73: 32 KB ROM, specific boot signature
- TI-83: 32 KB ROM, calculator ID 0x73
- TI-83 Plus: 128 KB ROM, calculator ID 0x73+
- TI-84 Plus: 512 KB ROM, calculator ID 0x04
- TI-84 Plus SE: 2 MB ROM, calculator ID 0x04 + SE flag

**File locations:**
- Official TI site: `/softlib/` (for older models; now at education.ti.com)
- TiEmu emulator packages: bundled ROM downloads
- Wabbitemu: community ROM archive

### 68000 Models (TI-89, TI-92 Plus, TI-Voyage 200)

**ROM structure:**
- Motorola 68000 (68K) CPU firmware
- Size: 256 KB–2 MB
- Format: `.89k`, `.v2k`, `.v20` (for TiEmu)

**Identification:**
- TI-89: 256 KB ROM, calculator type 0x9C
- TI-89 Titanium: 256 KB ROM, calculator type 0x9C + Titanium variant
- TI-92 Plus: 256 KB ROM, specific boot header
- TI-Voyage 200: 256 KB ROM, variant of TI-92 Plus

### TI-84 Evo (ARM-based)

**ROM structure:**
- ARM Cortex-M4 CPU firmware (STM32L476)
- Size: ~2 MB
- Format: binary bootable image
- File extension: `.hex` or `.bin`

**Identification:**
- Distinct ARM boot signature (not Z80 or 68K)
- Support added 2026

## Casio Scientific and Graphing Models

Casio models use a variety of CPU cores and storage layouts.

### ClassWiz Series (FX-991EX, FX-570EX, etc.)

**CPU:** ARM Cortex-M4 (Renesas RL78 or modern ARM)
**ROM identification:**
- ELF binary or combined firmware package
- Embedded within manager application or update executable
- File format: PE executable (.exe) containing RCDATA sections
- Extraction: unpack from manager or OS update installer

**Sources:**
- Casio Education website: official manager applications
- Official OS update files: `fx-CG*_Series_OS_Ver.X.XX_Update.exe`

### FX-9860GII / GII / GIII (Graphing calculators)

**ROM structure:**
- SH-3 CPU (SuperH architecture)
- Size: typically 2–4 MB
- Format: system ROM + graphing library bundled
- File format: `.g1a` or `.g2a` applications; system ROM in emulator packages

**OS version detection:**
- OS version location: firmware header, offset varies by model
- Recognized versions: v1.x, v2.x, v3.x (for GII)

**Extraction sources:**
- Official Casio emulators: bundled system ROM
- Hardware extraction: via special tools (less common)

### FX-CG Series (Color Graphing)

**ROM structure:**
- SH-4 CPU (Hitachi SuperH-4A)
- Size: 4–32 MB depending on model
- RAM: 32 MB (CG-20) to 2 GB (CG-50)
- Storage: SD card (CG-50)

**OS and firmware:**
- Main OS: `main.bin` or combined ROM
- Application library: separate image
- Manager application: Windows/macOS `.exe` or `.app`

**Identification:**
- File size and board type determine model
- CG-20 system ROM: ~16 MB
- CG-50 system ROM: ~32 MB
- Hardware revision: board code in EEPROM

**OS update packages:**
- File format: `fx-CG_Manager_PLUS_Ver.X.XX.exe` or `.zip` archive
- Extractable via unzip
- Contains executable and resource files (RCDATA)

**Sources:**
- Casio Education (edu.casio.com): manager applications
- Official support pages: OS updates for each region
- Wayback Machine: archived versions

## Verification and Hashing

All ROM files are verified by SHA-256 hash before execution. Known good hashes are stored in the application and prevent accidental loading of corrupted or misidentified files.

**Hash verification process:**
1. Load ROM file
2. Compute SHA-256 of entire file
3. Compare against catalog of known models
4. Reject if hash does not match any registered model

**Sources of hashes:**
- Official ROM extracts: Casio/TI updaters, vendor packages
- Community archives: verified against hardware where possible
- Nonpareil/TiEmu: documented in source code or README

## Finding and Extracting ROMs

### Official Sources

- **TI**: education.ti.com (TI-73, TI-83+, TI-84 Plus)
- **Casio**: edu.casio.com (ClassWiz, graphing models)
- **HP**: hpcalc.org, Museum of HP Calculators

### Emulator Packages

- **TiEmu**: sourceforge.net/projects/tiemu/ (bundled TI ROMs)
- **Wabbitemu**: wabbitemu.org (community ROM archive + user-supplied)
- **Nonpareil**: sourceforge.net/projects/nonpareil/ (HP + Sinclair ROMs)
- **Emu48**: sourceforge.net/projects/emu48/ (HP-48 ROMs)

### Extraction from Hardware

- Use a ROM programmer (EEPROM reader)
- Dump system memory via debugger interface (varies by model)
- Verify extracted file against known hashes

## File Not Found? Check Your Search

1. **Verify the model name:** Some models have regional variants (e.g., FX-991EX vs FX-570EX)
2. **Check file size:** Different versions may be different sizes
3. **Search by hash:** If you have a file, compute its SHA-256 and check whether it matches a known model
4. **Look in emulator packages:** ROMs are often bundled as example files in emulator distributions

## Limitations and Notes

- Some older HP models (pre-1980) have ROMs not widely available outside hardware
- Casio graphing models released after 2020 may require more recent firmware packages
- TI OS updates are frequently released; check education.ti.com for the latest version
- Regional variants exist: ClassWiz models differ by country (Asia, Europe, Americas)
