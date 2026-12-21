# BlackWidow V4 Tenkeyless HyperSpeed: protocol notes

These are facts gathered from public sources for a future Lazer driver. No code was copied: OpenRazer is GPL, so only the facts below were taken. Nothing here has been verified on hardware, and per Lazer's rules no write may be sent before the read-only probe passes.

Sources:
- OpenRazer driver ([razerkbd_driver.h](https://github.com/openrazer/openrazer/blob/master/driver/razerkbd_driver.h), [razerkbd_driver.c](https://github.com/openrazer/openrazer/blob/master/driver/razerkbd_driver.c), [razerchromacommon.c](https://github.com/openrazer/openrazer/blob/master/driver/razerchromacommon.c))
- OpenRazer daemon ([keyboards.py](https://github.com/openrazer/openrazer/blob/master/daemon/openrazer_daemon/hardware/keyboards.py))
- OpenRGB ([RazerDevices.cpp](https://gitlab.com/CalcProgrammer1/OpenRGB/-/blob/master/Controllers/RazerController/RazerDevices.cpp))

| Item | Fact |
|---|---|
| Product ID, wired | 1532:02D7 |
| Product ID, wireless dongle | 1532:02D5 |
| Other models | Low Profile TKL: 02D4 wired, 02D2 wireless |
| Control interface | MI_03 wired, MI_02 on the dongle. The Windows usage page is not documented, so pick the collection that accepts 91-byte feature reports. |
| Transaction ID | 0x1F wired, 0x9F wireless. OpenRazer uses 0xFF for the firmware and serial reads. |
| Matrix | 6 rows x 18 columns |
| Custom frame row | class 0x0F cmd 0x03, size 0x47. Args: 0, 0, row, first col, last col (inclusive), then RGB triplets. One report carries a full row. |
| Switch to custom effect | class 0x0F cmd 0x02, size 0x0C, args 00 00 08 |
| Static colour | class 0x0F cmd 0x02, size 0x09, args 01 05 01 00 00 01 R G B |
| Brightness | set: 0x0F/0x04, args 01 05 level. get: 0x0F/0x84, args 01 05; the level comes back in args[2]. |
| Layout | Generic TKL layout with OpenRGB's shifts at row0 col10 (F9), row1 col14 (Insert), row2 col14 (Delete), row4 col14 (Up arrow), row5 col5 (Right Alt) |

Uncertain or conflicting:
- OpenRazer's probe sets the device mode (0x00/0x04). That is a write, so leave it out of a read-only probe.
- There is no full per-key table yet.
- OpenRazer's poll-rate size and its argument position disagree.
- As of January 2026, some Linux tools did not recognise 02D7.

## Read-only probe (wired 02D7, MI_03)

Each report is a 91-byte buffer and every byte not listed is zero. Byte [89] is the XOR of bytes [3..89).

1. Firmware: [2]=FF [6]=02 [7]=00 [8]=81, CRC 0x83
2. Serial: [2]=FF [6]=16 [7]=00 [8]=82, CRC 0x94
3. Device mode get: [2]=FF [6]=02 [7]=00 [8]=84, CRC 0x86. The transaction ID is unconfirmed; 0x1F is the alternative.
4. Brightness get: [2]=1F [6]=03 [7]=0F [8]=84 [9]=01 [10]=05, CRC 0x8C

Accept a reply only if status [1]=0x02 and bytes [7]/[8] echo the request. Writes come only after this probe passes on Gabe's keyboard, with his OK.
