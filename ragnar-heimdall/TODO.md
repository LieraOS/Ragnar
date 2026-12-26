# Heimdall (Rust/GTK4) — TODO

## Philosophy

Full independence: no NetworkManager, no GNOME/KDE stack. Everything
uses standard Linux mechanisms — `ip`/sysfs, iwd
(`net.connman.iwd`), systemd-networkd, UFW, wg-quick/OpenVPN —
driven entirely from the GUI with the mouse, no terminal typing.
System-wide changes are confirmed via polkit (`pkexec`).

## Open

- [ ] Verify scan guarantee + live list on real hardware (laptop):
      the first scan must find networks without any adapter
      power-cycling, re-scans must discover additional networks,
      signal values must move in both directions; connect must stay
      independent of typing speed (1.2.3 architecture)
- [ ] gettext catalogs es/fr (de done; en is the msgid source)
- [ ] Automatic refresh / live status: netlink event watch instead
      of the 3 s poll — rtnetlink pushes link up/down in real time
- [ ] Per-network band/frequency recognition: production iwd builds
      expose no frequency on scan results (the `Station.Diagnostic`
      interface does not exist there), so this needs kernel
      scan-cache access via nl80211 — the band label is omitted
      rather than guessed until then
- [ ] VPN kill-switch (block traffic outside the tunnel)
- [ ] Diagnostics: traceroute, MTU probing, history/trend storage
