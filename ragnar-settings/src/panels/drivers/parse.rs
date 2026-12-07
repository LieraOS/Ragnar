// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — drivers panel: lspci parsing
// Copyright (C) 2026 LieraOS Project
//
// Hardware→driver truth from `lspci -k`: device description,
// bound kernel driver, available modules. Nothing is simulated —
// devices without a driver surface exactly as that, because a
// missing driver is precisely the information this panel exists for.

use std::process::Command;

/// One PCI device with its driver binding.
#[derive(Debug, Clone)]
pub struct Device {
    /// PCI slot id, e.g. "01:00.0".
    pub slot: String,
    /// Device class + name as lspci resolves it.
    pub description: String,
    /// Driver bound in the running kernel, if any.
    pub driver: Option<String>,
    /// Modules the kernel knows for the device.
    pub modules: Vec<String>,
}

/// Device classes that matter to a desktop user, matched against
/// the lspci class prefix — the rest (bridges, acpi slaves) is
/// plumbing nobody configures.
const INTERESTING: &[&str] = &[
    "VGA compatible controller",
    "3D controller",
    "Network controller",
    "Ethernet controller",
    "Audio device",
    "Multimedia controller",
    "USB controller",
    "Bluetooth",
    "Wireless",
];

/// All interesting PCI devices with their bindings.
pub fn devices() -> Vec<Device> {
    let Ok(out) = Command::new("lspci").arg("-k").arg("-nn").output() else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let mut devs = Vec::new();
    let mut cur: Option<Device> = None;
    for line in text.lines() {
        if line.starts_with('\t') {
            if let Some(d) = cur.as_mut() {
                let t = line.trim();
                if let Some(v) = t.strip_prefix("Kernel driver in use:") {
                    d.driver = Some(v.trim().to_string());
                } else if let Some(v) = t.strip_prefix("Kernel modules:") {
                    d.modules = v.split(',').map(|m| m.trim().to_string()).collect();
                }
            }
            continue;
        }
        if let Some(d) = cur.take() {
            devs.push(d);
        }
        let Some(sp) = line.find(' ') else {
            continue;
        };
        let slot = line[..sp].to_string();
        let rest = line[sp..].trim().to_string();
        if !INTERESTING.iter().any(|c| rest.starts_with(c)) {
            cur = None;
            continue;
        }
        cur = Some(Device {
            slot,
            description: rest,
            driver: None,
            modules: Vec::new(),
        });
    }
    if let Some(d) = cur {
        devs.push(d);
    }
    devs
}

/// Running nvidia driver version, when the module is loaded.
pub fn nvidia_version() -> Option<String> {
    std::fs::read_to_string("/sys/module/nvidia/version")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}
