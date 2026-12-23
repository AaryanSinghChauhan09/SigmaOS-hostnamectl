# SigmaOS-hostnamectl

System hostname and identity management for SigmaOS.

## Features

- **Static Hostname**: RFC 1123 validated kernel hostname
- **Pretty Hostname**: Human-friendly name (UTF-8, spaces allowed)
- **Transient Hostname**: DHCP-style override with priority resolution
- **Chassis Type**: Desktop/laptop/server/tablet/vm/container/embedded
- **OS Identity**: OS name, version, ID, kernel release
- **Lock**: Prevent DHCP override of hostname
- **JSON Persistence**: `$XDG_STATE_HOME/sigmaos/hostname.json`

## CLI

```
sigmaos-hostnamectl status
sigmaos-hostnamectl hostname
sigmaos-hostnamectl set-hostname <name>
sigmaos-hostnamectl set-pretty <name>
sigmaos-hostnamectl set-transient <name>
sigmaos-hostnamectl set-chassis <type>
sigmaos-hostnamectl set-os-version <ver>
sigmaos-hostnamectl set-kernel <release>
sigmaos-hostnamectl lock | unlock
sigmaos-hostnamectl path
```

## Build & Test

```sh
cargo build
cargo test
```

## What's next

- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also

- [SigmaOS-network-config](https://github.com/AaryanSinghChauhan09/SigmaOS-network-config) — SigmaOS network configuration for hosts, DNS, and network interfaces
- [SigmaOS-dhcp-client](https://github.com/AaryanSinghChauhan09/SigmaOS-dhcp-client) — SigmaOS DHCP client — lease management with JSON state persistence
