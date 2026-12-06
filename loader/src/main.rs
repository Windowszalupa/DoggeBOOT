//! DoggeBOOT: reads `\doggeboot\doggeboot.conf` from its own partition,
//! shows a menu with a countdown and starts the chosen entry.

#![no_main]
#![no_std]

extern crate alloc;

mod screen;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::time::Duration;

use doggeboot_core::config::{self, Config, DefaultEntry, Entry, Target};
use doggeboot_core::menu::{Countdown, Menu};
use uefi::boot::{self, EventType, LoadImageSource, TimerTrigger, Tpl};
use uefi::fs::FileSystem;
use uefi::proto::BootPolicy;
use uefi::proto::console::text::{Input, Key, ScanCode};
use uefi::proto::device_path::build::{self, DevicePathBuilder};
use uefi::proto::device_path::{DevicePath, DeviceSubType, DeviceType, LoadedImageDevicePath};
use uefi::proto::loaded_image::LoadedImage;
use uefi::runtime::{self, ResetType, VariableAttributes, VariableVendor};
use uefi::{CStr16, CString16, Status, cstr16, guid, system};

const CONFIG_PATH: &CStr16 = cstr16!("\\doggeboot\\doggeboot.conf");
const WINDOWS_PATH: &str = "\\EFI\\Microsoft\\Boot\\bootmgfw.efi";

/// Namespace for DoggeBOOT's own EFI variables.
const VENDOR: VariableVendor = VariableVendor(guid!("d85ec463-f28a-49b6-9c51-ce0d41614103"));
const LAST_ENTRY_VAR: &CStr16 = cstr16!("DoggeBootLastEntry");

/// UEFI spec, "OsIndications": open the firmware setup on the next boot.
const BOOT_TO_FW_UI: u64 = 0x1;

const PERSISTENT: VariableAttributes = VariableAttributes::NON_VOLATILE
    .union(VariableAttributes::BOOTSERVICE_ACCESS)
    .union(VariableAttributes::RUNTIME_ACCESS);

enum Item {
    Boot(Entry),
    FirmwareSetup,
    Reboot,
}

impl Item {
    fn title(&self) -> &str {
        match self {
            Item::Boot(entry) => &entry.title,
            Item::FirmwareSetup => "UEFI firmware settings",
            Item::Reboot => "Reboot",
        }
    }
}

#[uefi::entry]
fn main() -> Status {
    // The firmware arms a 5-minute watchdog before starting a boot option;
    // it must not reboot the machine while someone reads the menu.
    let _ = boot::set_watchdog_timer(0, 0x10000, None);

    let (config, problem) = load_config();
    let saved = read_last_entry();
    let start = config.default_index(saved.as_deref());
    let remember = config.default == DefaultEntry::Saved;
    let items = menu_items(config.entries);

    let mut message = problem;
    let mut countdown = Countdown::new(config.timeout);
    let mut menu = Menu::new(items.len(), start);
    loop {
        let choice = run_menu(&items, &mut menu, &mut countdown, message.take().as_deref());
        message = Some(match &items[choice] {
            Item::Boot(entry) => {
                if remember {
                    let _ = runtime::set_variable(
                        LAST_ENTRY_VAR,
                        &VENDOR,
                        PERSISTENT,
                        entry.id.as_bytes(),
                    );
                }
                boot_entry(entry)
            }
            Item::FirmwareSetup => reboot_to_firmware(),
            Item::Reboot => runtime::reset(ResetType::COLD, Status::SUCCESS, None),
        });
        countdown.cancel();
    }
}

/// Reads the config. Problems are shown in the menu instead of stopping the
/// boot, so a broken config still leaves Windows and reboot reachable.
fn load_config() -> (Config, Option<String>) {
    let empty = Config {
        timeout: 0,
        default: DefaultEntry::First,
        entries: Vec::new(),
    };
    let Ok(proto) = boot::get_image_file_system(boot::image_handle()) else {
        return (empty, Some("Cannot open the boot partition.".into()));
    };
    let mut fs = FileSystem::new(proto);

    let (mut config, problem) = match fs.read_to_string(CONFIG_PATH) {
        Ok(text) => match config::parse(&text) {
            Ok(config) => (config, None),
            Err(e) => (empty, Some(format!("doggeboot.conf {e}"))),
        },
        Err(_) => (empty, Some("No \\doggeboot\\doggeboot.conf found.".into())),
    };

    let windows_listed = config.entries.iter().any(
        |e| matches!(&e.target, Target::Efi { path } if path.eq_ignore_ascii_case(WINDOWS_PATH)),
    );
    let windows_present = CString16::try_from(WINDOWS_PATH)
        .is_ok_and(|path| fs.try_exists(path.as_ref()).unwrap_or(false));
    if windows_present && !windows_listed {
        config.entries.push(Entry {
            id: "windows".into(),
            title: "Windows".into(),
            target: Target::Efi {
                path: WINDOWS_PATH.into(),
            },
        });
    }
    (config, problem)
}

fn menu_items(entries: Vec<Entry>) -> Vec<Item> {
    let mut items: Vec<Item> = entries.into_iter().map(Item::Boot).collect();
    if firmware_setup_supported() {
        items.push(Item::FirmwareSetup);
    }
    items.push(Item::Reboot);
    items
}

/// Draws the menu until an item is chosen and returns its index.
fn run_menu(
    items: &[Item],
    menu: &mut Menu,
    countdown: &mut Countdown,
    message: Option<&str>,
) -> usize {
    // SAFETY: a plain timer event without a notify function.
    let timer = unsafe { boot::create_event(EventType::TIMER, Tpl::APPLICATION, None, None) }
        .expect("create timer event");
    boot::set_timer(&timer, TimerTrigger::Periodic(Duration::from_secs(1))).expect("start timer");
    let key_event = system::with_stdin(|input| input.wait_for_key_event()).expect("key event");

    let chosen = loop {
        screen::draw(items, menu.selected(), countdown.remaining(), message);
        // SAFETY: both events stay valid until the timer is closed below;
        // the key event belongs to the console and is never closed by us.
        let events = unsafe { [key_event.unsafe_clone(), timer.unsafe_clone()] };
        let Ok(fired) = boot::wait_for_event(&events) else {
            continue;
        };

        if fired == 1 {
            if countdown.tick() {
                break menu.selected();
            }
            continue;
        }
        countdown.cancel();
        match system::with_stdin(Input::read_key) {
            Ok(Some(Key::Special(ScanCode::UP))) => menu.up(),
            Ok(Some(Key::Special(ScanCode::DOWN))) => menu.down(),
            Ok(Some(Key::Printable(c))) if char::from(c) == '\r' => break menu.selected(),
            _ => {}
        }
    };
    let _ = boot::close_event(timer);
    chosen
}

/// Starts the entry. Returns only if it could not be started or the started
/// program exited, with a message saying which.
fn boot_entry(entry: &Entry) -> String {
    let path = match &entry.target {
        Target::Linux { kernel, .. } => kernel,
        Target::Efi { path } => path,
    };
    screen::status(&format!("Starting {}...", entry.title));

    // Must outlive start_image: the started program reads its options from it.
    let Ok(options) = CString16::try_from(entry.load_options().as_str()) else {
        return "Kernel options contain unsupported characters.".into();
    };
    let Ok(options_size) = u32::try_from(options.num_bytes()) else {
        return "Kernel options are too long.".into();
    };
    let Ok(file) = CString16::try_from(path.as_str()) else {
        return format!("{path}: unsupported characters in the path.");
    };
    let mut buf = Vec::new();
    let Some(device_path) = sibling_path(&file, &mut buf) else {
        return "Cannot build the device path of the boot partition.".into();
    };
    let source = LoadImageSource::FromDevicePath {
        device_path,
        boot_policy: BootPolicy::ExactMatch,
    };
    let image = match boot::load_image(boot::image_handle(), source) {
        Ok(image) => image,
        Err(e) => return format!("Cannot load {path}: {:?}", e.status()),
    };

    if !options.is_empty() {
        let Ok(mut loaded) = boot::open_protocol_exclusive::<LoadedImage>(image) else {
            let _ = boot::unload_image(image);
            return "Cannot pass options to the loaded image.".into();
        };
        // SAFETY: `options` lives until this function returns, after start_image.
        unsafe { loaded.set_load_options(options.as_ptr().cast(), options_size) };
    }

    match boot::start_image(image) {
        Ok(()) => format!("{} exited.", entry.title),
        Err(e) => format!("{} failed to start: {:?}", entry.title, e.status()),
    }
}

/// Full device path of `file` on the partition DoggeBOOT was loaded from:
/// our own image path with its file node replaced. Loading by device path
/// (not from a buffer) lets the Linux EFI stub find `initrd=` files there.
fn sibling_path<'a>(file: &CStr16, buf: &'a mut Vec<u8>) -> Option<&'a DevicePath> {
    let own = boot::open_protocol_exclusive::<LoadedImageDevicePath>(boot::image_handle()).ok()?;
    let mut builder = DevicePathBuilder::with_vec(buf);
    for node in own.node_iter() {
        if node.full_type() == (DeviceType::MEDIA, DeviceSubType::MEDIA_FILE_PATH) {
            break;
        }
        builder = builder.push(&node).ok()?;
    }
    builder
        .push(&build::media::FilePath { path_name: file })
        .ok()?
        .finalize()
        .ok()
}

fn read_last_entry() -> Option<String> {
    let mut buf = [0u8; 128];
    let (data, _) = runtime::get_variable(LAST_ENTRY_VAR, &VENDOR, &mut buf).ok()?;
    core::str::from_utf8(data).ok().map(ToString::to_string)
}

fn read_global_u64(name: &CStr16) -> Option<u64> {
    let mut buf = [0u8; 8];
    let (data, _) = runtime::get_variable(name, &VariableVendor::GLOBAL_VARIABLE, &mut buf).ok()?;
    Some(u64::from_le_bytes(data.try_into().ok()?))
}

fn firmware_setup_supported() -> bool {
    read_global_u64(cstr16!("OsIndicationsSupported")).is_some_and(|bits| bits & BOOT_TO_FW_UI != 0)
}

fn reboot_to_firmware() -> String {
    let bits = read_global_u64(cstr16!("OsIndications")).unwrap_or(0) | BOOT_TO_FW_UI;
    let name = cstr16!("OsIndications");
    match runtime::set_variable(
        name,
        &VariableVendor::GLOBAL_VARIABLE,
        PERSISTENT,
        &bits.to_le_bytes(),
    ) {
        Ok(()) => runtime::reset(ResetType::COLD, Status::SUCCESS, None),
        Err(e) => format!(
            "The firmware refused to open its settings: {:?}",
            e.status()
        ),
    }
}
