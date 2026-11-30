// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) Jörg Schröder
// ragnar-settings — D-Bus client for the Odin settings channel
// Copyright (C) 2026 LieraOS Project
//
// Calls org.liera.Odin.Settings at /org/liera/Odin — the neutral
// channel Odin exposes for external settings components. Reads
// come from the compositor's published snapshot; writes enqueue
// server-side and apply on its frame tick, so calls return
// immediately and never block the UI thread on a busy compositor.

use std::collections::BTreeMap;
use zbus::proxy;

/// D-Bus proxy for Odin's settings interface.
#[proxy(
    interface = "org.liera.Odin.Settings",
    default_service = "org.liera.Odin",
    default_path = "/org/liera/Odin"
)]
trait OdinSettings {
    /// Every valid layout-policy wire name.
    fn layout_policies(&self) -> zbus::Result<Vec<String>>;
    /// All live outputs and their policies (connector → wire name).
    fn outputs(&self) -> zbus::Result<BTreeMap<String, String>>;
    /// Set one output's policy — "" as output selects the primary.
    fn set_policy(&self, output: &str, policy: &str) -> zbus::Result<()>;
    /// Baseline policy for outputs without an override.
    #[zbus(property)]
    fn default_policy(&self) -> zbus::Result<String>;
    #[zbus(property)]
    fn set_default_policy(&self, policy: &str) -> zbus::Result<()>;
}

/// Connect to Odin's settings service (blocking).
fn connect() -> Result<OdinSettingsProxyBlocking<'static>, zbus::Error> {
    let connection = zbus::blocking::Connection::session()?;
    OdinSettingsProxyBlocking::new(&connection)
}

/// All valid policy wire names — empty when Odin is unreachable.
pub fn fetch_policies() -> Vec<String> {
    match connect() {
        Ok(proxy) => proxy.layout_policies().unwrap_or_else(|e| {
            tracing::warn!("ragnar-settings: LayoutPolicies failed: {}", e);
            Vec::new()
        }),
        Err(e) => {
            tracing::warn!("ragnar-settings: Odin settings channel unreachable: {}", e);
            Vec::new()
        }
    }
}

/// Live outputs and their current policies, connector-sorted —
/// empty when Odin is unreachable.
pub fn fetch_outputs() -> Vec<(String, String)> {
    match connect() {
        Ok(proxy) => match proxy.outputs() {
            Ok(map) => map.into_iter().collect(),
            Err(e) => {
                tracing::warn!("ragnar-settings: Outputs failed: {}", e);
                Vec::new()
            }
        },
        Err(e) => {
            tracing::warn!("ragnar-settings: Odin settings channel unreachable: {}", e);
            Vec::new()
        }
    }
}

/// The baseline policy for outputs without an override — empty
/// string when Odin is unreachable.
pub fn fetch_default() -> String {
    match connect() {
        Ok(proxy) => proxy.default_policy().unwrap_or_else(|e| {
            tracing::warn!("ragnar-settings: DefaultPolicy failed: {}", e);
            String::new()
        }),
        Err(e) => {
            tracing::warn!("ragnar-settings: Odin settings channel unreachable: {}", e);
            String::new()
        }
    }
}

/// Set one output's layout policy ("" = primary output).
/// Returns false when the call never reached the compositor.
pub fn send_policy(output: &str, policy: &str) -> bool {
    match connect() {
        Ok(proxy) => match proxy.set_policy(output, policy) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("ragnar-settings: SetPolicy failed: {}", e);
                false
            }
        },
        Err(e) => {
            tracing::warn!("ragnar-settings: Odin settings channel unreachable: {}", e);
            false
        }
    }
}

/// Set the baseline layout policy.
/// Returns false when the call never reached the compositor.
pub fn send_default(policy: &str) -> bool {
    match connect() {
        Ok(proxy) => match proxy.set_default_policy(policy) {
            Ok(()) => true,
            Err(e) => {
                tracing::warn!("ragnar-settings: SetDefaultPolicy failed: {}", e);
                false
            }
        },
        Err(e) => {
            tracing::warn!("ragnar-settings: Odin settings channel unreachable: {}", e);
            false
        }
    }
}
