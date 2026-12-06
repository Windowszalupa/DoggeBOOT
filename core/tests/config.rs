use doggeboot_core::config::{DefaultEntry, ErrorKind, Target, parse};

const FULL: &str = r"
# DoggeBOOT config
timeout 3
default woofix

entry woofix
    title Woofix OS
    linux \woofix\6.12.10\vmlinuz
    initrd \woofix\6.12.10\initramfs.img
    options root=UUID=1234 rw quiet

entry windows
    title Windows
    efi \EFI\Microsoft\Boot\bootmgfw.efi
";

#[test]
fn parses_full_config() {
    let cfg = parse(FULL).unwrap();
    assert_eq!(cfg.timeout, 3);
    assert_eq!(cfg.default, DefaultEntry::Id("woofix".into()));
    assert_eq!(cfg.entries.len(), 2);

    let woofix = &cfg.entries[0];
    assert_eq!(woofix.id, "woofix");
    assert_eq!(woofix.title, "Woofix OS");
    assert_eq!(
        woofix.target,
        Target::Linux {
            kernel: r"\woofix\6.12.10\vmlinuz".into(),
            initrds: vec![r"\woofix\6.12.10\initramfs.img".into()],
            options: "root=UUID=1234 rw quiet".into(),
        }
    );

    assert_eq!(
        cfg.entries[1].target,
        Target::Efi {
            path: r"\EFI\Microsoft\Boot\bootmgfw.efi".into()
        }
    );
}

#[test]
fn defaults_when_keys_are_missing() {
    let cfg = parse("entry a\ntitle A\nefi \\a.efi\n").unwrap();
    assert_eq!(cfg.timeout, 5);
    assert_eq!(cfg.default, DefaultEntry::First);
}

#[test]
fn saved_default() {
    let cfg = parse("default @saved\nentry a\ntitle A\nefi \\a.efi\n").unwrap();
    assert_eq!(cfg.default, DefaultEntry::Saved);
}

#[test]
fn empty_config_is_valid() {
    let cfg = parse("").unwrap();
    assert_eq!(cfg.entries, []);
}

#[test]
fn accepts_crlf_and_forward_slashes() {
    let cfg =
        parse("entry a\r\ntitle A\r\nlinux /boot/vmlinuz\r\ninitrd /boot/initrd\r\n").unwrap();
    assert_eq!(
        cfg.entries[0].target,
        Target::Linux {
            kernel: r"\boot\vmlinuz".into(),
            initrds: vec![r"\boot\initrd".into()],
            options: String::new(),
        }
    );
}

#[test]
fn linux_load_options_put_initrds_first() {
    let cfg =
        parse("entry a\ntitle A\nlinux \\k\ninitrd \\i1\ninitrd \\i2\noptions quiet\n").unwrap();
    assert_eq!(
        cfg.entries[0].load_options(),
        r"initrd=\i1 initrd=\i2 quiet"
    );
}

#[test]
fn efi_entries_have_no_load_options() {
    let cfg = parse("entry a\ntitle A\nefi \\a.efi\n").unwrap();
    assert_eq!(cfg.entries[0].load_options(), "");
}

fn err(text: &str) -> (usize, ErrorKind) {
    let e = parse(text).unwrap_err();
    (e.line, e.kind)
}

#[test]
fn rejects_unknown_key() {
    assert_eq!(
        err("timeout 1\ncolour red\n"),
        (2, ErrorKind::UnknownKey("colour".into()))
    );
}

#[test]
fn rejects_key_without_value() {
    assert_eq!(err("timeout\n"), (1, ErrorKind::MissingValue));
}

#[test]
fn rejects_entry_key_before_any_entry() {
    assert_eq!(err("title Woofix\n"), (1, ErrorKind::OutsideEntry));
}

#[test]
fn rejects_bad_timeout() {
    assert_eq!(err("timeout soon\n"), (1, ErrorKind::BadTimeout));
    assert_eq!(err("timeout 601\n"), (1, ErrorKind::BadTimeout));
}

#[test]
fn rejects_relative_path() {
    assert_eq!(
        err("entry a\ntitle A\nlinux vmlinuz\n"),
        (3, ErrorKind::RelativePath)
    );
}

#[test]
fn rejects_duplicate_entry() {
    assert_eq!(
        err("entry a\ntitle A\nefi \\a.efi\nentry a\n"),
        (4, ErrorKind::DuplicateEntry("a".into()))
    );
}

#[test]
fn rejects_entry_without_title() {
    assert_eq!(
        err("entry a\nefi \\a.efi\n"),
        (1, ErrorKind::MissingTitle("a".into()))
    );
}

#[test]
fn rejects_entry_without_target() {
    assert_eq!(
        err("entry a\ntitle A\n"),
        (1, ErrorKind::MissingTarget("a".into()))
    );
}

#[test]
fn rejects_linux_and_efi_together() {
    assert_eq!(
        err("entry a\ntitle A\nlinux \\k\nefi \\a.efi\n"),
        (4, ErrorKind::ConflictingTarget)
    );
}

#[test]
fn rejects_initrd_in_efi_entry() {
    assert_eq!(
        err("entry a\ntitle A\nefi \\a.efi\ninitrd \\i\n"),
        (4, ErrorKind::LinuxOnly)
    );
}

#[test]
fn rejects_unknown_default() {
    assert_eq!(
        err("default b\nentry a\ntitle A\nefi \\a.efi\n"),
        (1, ErrorKind::UnknownDefault("b".into()))
    );
}

#[test]
fn default_index_follows_policy() {
    let cfg = parse(FULL).unwrap();
    assert_eq!(cfg.default_index(None), 0);

    let cfg = parse(&FULL.replace("default woofix", "default windows")).unwrap();
    assert_eq!(cfg.default_index(None), 1);

    let cfg = parse(&FULL.replace("default woofix", "default @saved")).unwrap();
    assert_eq!(cfg.default_index(Some("windows")), 1);
    assert_eq!(cfg.default_index(Some("gone")), 0);
    assert_eq!(cfg.default_index(None), 0);
}

#[test]
fn errors_read_as_plain_sentences() {
    let e = parse("timeout 1\ncolour red\n").unwrap_err();
    assert_eq!(e.to_string(), "line 2: unknown setting \"colour\"");
    let e = parse("entry a\nefi \\a.efi\n").unwrap_err();
    assert_eq!(e.to_string(), "line 1: entry \"a\" has no title");
}
