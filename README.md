# DoggeBOOT

A small UEFI boot manager written in Rust, made for [Woofix OS](https://woofix.xyz).

![DoggeBOOT menu](docs/menu.png)

**Status: 0.1, early.** Tested in QEMU with OVMF only, not on real hardware yet.

## What it does

- Reads `\doggeboot\doggeboot.conf` from the partition it was started from.
- Shows a text menu with a countdown. Up and Down choose an entry, Enter boots it.
- Starts Linux kernels through their EFI stub. The kernel loads `initrd=` files from the same partition.
- Starts any other EFI program. Windows Boot Manager is added automatically if `\EFI\Microsoft\Boot\bootmgfw.efi` exists.
- Can remember the last booted entry (`default @saved`, stored in an EFI variable).
- Has "UEFI firmware settings" (when the firmware supports it) and "Reboot" entries.
- Shows a broken config as a readable error in the menu and still offers Windows, firmware settings and reboot.

Kernels and initramfs files must be on the EFI system partition (FAT). DoggeBOOT does not read other file systems.

## Limits

- **Secure Boot must be off.** DoggeBOOT is not signed.
- **Titles should be ASCII.** The firmware text console usually has no Cyrillic or other non-Latin glyphs. A graphical menu is planned.
- UEFI on x86_64 only. Legacy BIOS is not supported.
- No scrolling yet: keep the menu to what fits on one screen.

## Config

See [examples/doggeboot.conf](examples/doggeboot.conf). The format is one `key value` per line. `#` starts a comment, so values cannot contain it:

| Key | Where | Meaning |
|---|---|---|
| `timeout` | top | seconds before the default entry boots, 0 to 600; 0 waits for a key |
| `default` | top | entry id, or `@saved` for the last booted entry; the first entry if missing |
| `entry` | top | starts a new entry with this id |
| `title` | entry | text shown in the menu |
| `linux` | entry | path of a Linux kernel |
| `initrd` | entry | initramfs path, may repeat; Linux only |
| `options` | entry | kernel command line; Linux only |
| `efi` | entry | path of another EFI program |

Paths are absolute on the EFI system partition. `/` and `\` both work.

## Build

You need Rust with the `x86_64-unknown-uefi` target:

```sh
rustup target add x86_64-unknown-uefi
cargo test                                                  # config and menu logic, runs on the host
cargo build -p doggeboot --target x86_64-unknown-uefi --release
```

The result is `target/x86_64-unknown-uefi/release/doggeboot.efi`.

## Try it in QEMU

Put the files into an `esp` folder next to `Cargo.toml`:

```
esp/EFI/BOOT/BOOTX64.EFI          <- doggeboot.efi
esp/doggeboot/doggeboot.conf
esp/<your kernel and initramfs>
```

Then run `OVMF_CODE=/path/to/OVMF_CODE.fd python vm/run.py vm "wait:Starting in" shot`. The script starts QEMU with OVMF, saves a screenshot to `vm/shot0.png` (needs ImageMagick) and writes the serial log to `vm/serial.log`. Set `QEMU` if `qemu-system-x86_64` is not on your PATH.

## Install on a real machine

Not recommended yet. If you try it, keep your current boot manager as a fallback:

```sh
mkdir -p /boot/efi/EFI/doggeboot /boot/efi/doggeboot
cp doggeboot.efi /boot/efi/EFI/doggeboot/
cp doggeboot.conf /boot/efi/doggeboot/
efibootmgr --create --disk /dev/sdX --part 1 --label DoggeBOOT --loader '\EFI\doggeboot\doggeboot.efi'
```

## Plans

A graphical menu with the Woofix look, Btrfs snapshot entries for rollbacks, and its own Secure Boot keys. See the [Woofix plan](https://github.com/Windowszalupa/woofix-plan).

## License

MIT or Apache-2.0, at your choice. DoggeBOOT is built on the [uefi](https://github.com/rust-osdev/uefi-rs) crate (MIT or Apache-2.0).
