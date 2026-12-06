//! Platform-independent parts of DoggeBOOT: the config format and menu state.
//! Kept free of UEFI types so they can be tested on the build host.

#![no_std]

extern crate alloc;

pub mod config;
pub mod menu;
